//! Run budget, GPU pacing, CPU thread cap and admission estimates.
//!
//! This module is the library surface that keeps AK-Vortex polite on a shared
//! machine. It does not change the physics: pacing only inserts idle time
//! between GPU submissions, and thread capping only limits the rayon pool the
//! CPU solvers run on.
//!
//! Precedence of settings is defaults, then `vortex.toml` in the working
//! directory, then `VORTEX_*` environment variables, then explicit fields set
//! by the caller (the CLI flags).

use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use vortex_ir::grid::{estimate_resources, EstimateBackend, ResourceEstimate};
use vortex_ir::{CaseDocument, Dimension, SolverBackend};

/// Default share of wall time the GPU may be busy on a laptop.
pub const DEFAULT_GPU_DUTY: f32 = 0.6;
/// Default target wall time for one submitted GPU batch.
pub const DEFAULT_BATCH_TARGET_MS: u32 = 30;
/// Default memory cap as a fraction of currently available RAM.
pub const DEFAULT_MAX_MEMORY_FRACTION: f32 = 0.6;
/// Hard ceiling on passes encoded into a single submit, to bound watchdog risk.
pub const MAX_PASSES_PER_BATCH: u32 = 4096;
/// Pacing sleeps shorter than this accumulate as debt instead of sleeping.
pub const MIN_SLEEP: Duration = Duration::from_millis(1);
/// Long pacing sleeps are cut into slices of this size so cancel stays responsive.
pub const SLEEP_SLICE: Duration = Duration::from_millis(10);

/// Progress callback invoked once per completed batch with the absolute step.
pub type ProgressCallback = Arc<dyn Fn(u64) + Send + Sync>;

/// Backend selection policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RunBackend {
    Auto,
    Cpu,
    Gpu,
    LowPower,
}

impl RunBackend {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(RunBackend::Auto),
            "cpu" => Some(RunBackend::Cpu),
            "gpu" => Some(RunBackend::Gpu),
            "low-power" | "low_power" | "lowpower" => Some(RunBackend::LowPower),
            _ => None,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            RunBackend::Auto => "auto",
            RunBackend::Cpu => "cpu",
            RunBackend::Gpu => "gpu",
            RunBackend::LowPower => "low-power",
        }
    }

    pub fn prefers_gpu(&self) -> bool {
        matches!(self, RunBackend::Gpu | RunBackend::LowPower)
    }
}

/// Budget for one solver instance.
#[derive(Debug, Clone)]
pub struct RunBudget {
    /// Fraction of wall time the GPU may be busy, in (0, 1]. Ignored when
    /// `unthrottled` is true.
    pub gpu_duty: f32,
    /// Target wall time of one GPU submission batch.
    pub batch_target_ms: u32,
    /// CPU solver threads. Zero selects automatic (physical cores minus one).
    pub max_threads: usize,
    /// Memory cap as a fraction of available RAM when no byte cap is set.
    pub max_memory_fraction: f32,
    /// Explicit memory cap in bytes. Overrides `max_memory_fraction`.
    pub max_memory_bytes: Option<u64>,
    /// Backend selection policy.
    pub backend: RunBackend,
    /// Run at full speed: duty 1.0.
    pub unthrottled: bool,
    /// Cancellation flag shared with the caller (signal handler, timeout).
    pub cancel: Arc<AtomicBool>,
}

impl Default for RunBudget {
    fn default() -> Self {
        Self {
            gpu_duty: DEFAULT_GPU_DUTY,
            batch_target_ms: DEFAULT_BATCH_TARGET_MS,
            max_threads: 0,
            max_memory_fraction: DEFAULT_MAX_MEMORY_FRACTION,
            max_memory_bytes: None,
            backend: RunBackend::Auto,
            unthrottled: false,
            cancel: Arc::new(AtomicBool::new(false)),
        }
    }
}

impl RunBudget {
    pub fn new() -> Self {
        Self::default()
    }

    /// Full-speed budget: duty 1.0, no pacing sleeps.
    pub fn unthrottled() -> Self {
        Self {
            unthrottled: true,
            ..Self::default()
        }
    }

    /// Effective GPU duty, clamped to a range that still makes forward progress.
    pub fn duty(&self) -> f32 {
        if self.unthrottled {
            1.0
        } else {
            self.gpu_duty.clamp(0.05, 1.0)
        }
    }

    /// Use the low-power adapter when the budget is polite or requested.
    pub fn wants_low_power_adapter(&self) -> bool {
        self.backend == RunBackend::LowPower || self.duty() < 1.0
    }

    /// Resolve the memory cap against currently available RAM.
    pub fn memory_cap(&self, available_bytes: u64) -> u64 {
        if let Some(cap) = self.max_memory_bytes {
            return cap;
        }
        if available_bytes == 0 {
            return u64::MAX;
        }
        (available_bytes as f64 * self.max_memory_fraction.clamp(0.05, 1.0) as f64) as u64
    }

    /// CPU threads to run on: explicit value, else physical cores minus one.
    pub fn effective_threads(&self, physical_cores: Option<usize>) -> usize {
        effective_threads(self.max_threads, physical_cores)
    }

    /// Load defaults, then `vortex.toml` (if present), then environment
    /// variables. Malformed values are reported as errors.
    pub fn from_env() -> Result<Self, String> {
        let mut budget = Self::default();
        let path = Path::new("vortex.toml");
        if path.exists() {
            let text = fs::read_to_string(path)
                .map_err(|e| format!("failed to read {}: {e}", path.display()))?;
            budget.apply_toml(&text)?;
        }
        budget.apply_env(|key| std::env::var(key).ok())?;
        Ok(budget)
    }

    /// Apply flat `key = value` TOML settings (no sections).
    pub fn apply_toml(&mut self, text: &str) -> Result<(), String> {
        for (lineno, raw) in text.lines().enumerate() {
            let line = raw.split('#').next().unwrap_or("").trim();
            if line.is_empty() || line.starts_with('[') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                return Err(format!(
                    "vortex.toml line {}: expected key = value",
                    lineno + 1
                ));
            };
            let key = key.trim();
            let value = value.trim().trim_matches('"');
            match key {
                "gpu_duty" => {
                    self.gpu_duty = value.parse::<f32>().map_err(|_| {
                        format!(
                            "vortex.toml line {}: invalid gpu_duty '{value}'",
                            lineno + 1
                        )
                    })?;
                }
                "batch_target_ms" => {
                    self.batch_target_ms = value.parse::<u32>().map_err(|_| {
                        format!(
                            "vortex.toml line {}: invalid batch_target_ms '{value}'",
                            lineno + 1
                        )
                    })?;
                }
                "max_threads" => {
                    self.max_threads = value.parse::<usize>().map_err(|_| {
                        format!(
                            "vortex.toml line {}: invalid max_threads '{value}'",
                            lineno + 1
                        )
                    })?;
                }
                "max_memory_fraction" => {
                    self.max_memory_fraction = value.parse::<f32>().map_err(|_| {
                        format!(
                            "vortex.toml line {}: invalid max_memory_fraction '{value}'",
                            lineno + 1
                        )
                    })?;
                }
                "max_memory_bytes" => {
                    self.max_memory_bytes = Some(value.parse::<u64>().map_err(|_| {
                        format!(
                            "vortex.toml line {}: invalid max_memory_bytes '{value}'",
                            lineno + 1
                        )
                    })?);
                }
                "backend" => {
                    self.backend = RunBackend::parse(value).ok_or_else(|| {
                        format!("vortex.toml line {}: invalid backend '{value}'", lineno + 1)
                    })?;
                }
                other => {
                    return Err(format!(
                        "vortex.toml line {}: unknown key '{other}'",
                        lineno + 1
                    ));
                }
            }
        }
        Ok(())
    }

    /// Apply `VORTEX_*` environment variables through the supplied getter.
    pub fn apply_env<F>(&mut self, get: F) -> Result<(), String>
    where
        F: Fn(&str) -> Option<String>,
    {
        if let Some(v) = get("VORTEX_GPU_DUTY") {
            self.gpu_duty = parse_duty(&v).map_err(|e| format!("VORTEX_GPU_DUTY: {e}"))?;
        }
        if let Some(v) = get("VORTEX_BATCH_MS") {
            self.batch_target_ms = v
                .trim()
                .parse::<u32>()
                .map_err(|_| format!("VORTEX_BATCH_MS: invalid value '{v}'"))?;
        }
        if let Some(v) = get("VORTEX_THREADS") {
            let n = v
                .trim()
                .parse::<usize>()
                .map_err(|_| format!("VORTEX_THREADS: invalid value '{v}'"))?;
            if n == 0 {
                return Err("VORTEX_THREADS: must be at least 1".to_string());
            }
            self.max_threads = n;
        }
        if let Some(v) = get("VORTEX_MAX_MEM") {
            let trimmed = v.trim();
            if let Some(percent) = trimmed.strip_suffix('%') {
                let p = percent
                    .trim()
                    .parse::<f32>()
                    .map_err(|_| format!("VORTEX_MAX_MEM: invalid percentage '{v}'"))?;
                if !(1.0..=100.0).contains(&p) {
                    return Err("VORTEX_MAX_MEM: percentage must be between 1 and 100".to_string());
                }
                self.max_memory_fraction = p / 100.0;
                self.max_memory_bytes = None;
            } else {
                self.max_memory_bytes = Some(trimmed.parse::<u64>().map_err(|_| {
                    format!("VORTEX_MAX_MEM: expected bytes or a percentage, got '{v}'")
                })?);
            }
        }
        if let Some(v) = get("VORTEX_MAX_MEM_FRACTION") {
            self.max_memory_fraction = v
                .trim()
                .parse::<f32>()
                .map_err(|_| format!("VORTEX_MAX_MEM_FRACTION: invalid value '{v}'"))?;
            self.max_memory_bytes = None;
        }
        if let Some(v) = get("VORTEX_BACKEND") {
            self.backend = RunBackend::parse(&v).ok_or_else(|| {
                format!("VORTEX_BACKEND: expected auto, cpu, gpu or low-power, got '{v}'")
            })?;
        }
        Ok(())
    }

    /// Summary form written to manifests and JSON results.
    pub fn summary(&self, physical_cores: Option<usize>, available_bytes: u64) -> BudgetSummary {
        BudgetSummary {
            gpu_duty: self.duty(),
            batch_target_ms: self.batch_target_ms,
            max_threads: self.max_threads,
            effective_threads: self.effective_threads(physical_cores),
            max_memory_fraction: self.max_memory_fraction,
            max_memory_bytes: self.memory_cap(available_bytes),
            backend: self.backend,
            unthrottled: self.unthrottled,
        }
    }
}

fn parse_duty(value: &str) -> Result<f32, String> {
    let duty = value
        .trim()
        .parse::<f32>()
        .map_err(|_| format!("invalid duty '{value}'"))?;
    if !(0.05..=1.0).contains(&duty) {
        return Err(format!("duty {duty} out of range [0.05, 1.0]"));
    }
    Ok(duty)
}

/// Serializable snapshot of the active budget.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BudgetSummary {
    pub gpu_duty: f32,
    pub batch_target_ms: u32,
    pub max_threads: usize,
    pub effective_threads: usize,
    pub max_memory_fraction: f32,
    pub max_memory_bytes: u64,
    pub backend: RunBackend,
    pub unthrottled: bool,
}

/// Result contract for one run, used by `--json` and `manifest.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunSummary {
    pub job_id: String,
    pub case_id: String,
    pub status: String,
    pub exit_code: i32,
    pub backend: String,
    pub dimension: u8,
    pub grid: [u32; 3],
    pub steps_requested: u32,
    pub steps_completed: u64,
    pub elapsed_ms: u64,
    pub steps_per_sec: f64,
    pub max_speed: f32,
    pub residual: f32,
    pub cd: f32,
    pub cl: f32,
    pub diverged: bool,
    pub cancelled: bool,
    pub output_dir: String,
    pub budget: BudgetSummary,
}

impl RunSummary {
    /// Stable exit code for this result.
    pub fn exit_code(&self) -> i32 {
        self.exit_code
    }
}

/// GPU pacing state: time-based batch sizing plus duty-cycle sleep.
#[derive(Debug, Clone)]
pub struct PacingState {
    duty: f32,
    batch_target: Duration,
    per_pass_secs: f64,
    pending_sleep: Duration,
    batches: u64,
}

impl PacingState {
    pub fn new(duty: f32, batch_target_ms: u32) -> Self {
        Self {
            duty: duty.clamp(0.05, 1.0),
            batch_target: Duration::from_millis(u64::from(batch_target_ms.max(1))),
            per_pass_secs: 0.0,
            pending_sleep: Duration::ZERO,
            batches: 0,
        }
    }

    pub fn duty(&self) -> f32 {
        self.duty
    }

    pub fn per_pass_secs(&self) -> f64 {
        self.per_pass_secs
    }

    pub fn batches(&self) -> u64 {
        self.batches
    }

    /// Passes to encode into the next batch. The first batch is a single pass
    /// so the per-pass time can be measured before committing to a batch size.
    pub fn passes_for_next_batch(&self, remaining: u32) -> u32 {
        if remaining == 0 {
            return 0;
        }
        if self.per_pass_secs <= 0.0 {
            return 1;
        }
        let passes = self.batch_target.as_secs_f64() / self.per_pass_secs;
        let passes = passes.floor().max(1.0) as u32;
        passes.min(remaining).min(MAX_PASSES_PER_BATCH)
    }

    /// Record a completed batch and accumulate duty-cycle sleep debt.
    pub fn observe(&mut self, elapsed: Duration, passes: u32) {
        if passes == 0 {
            return;
        }
        let measured = elapsed.as_secs_f64() / f64::from(passes);
        if self.per_pass_secs <= 0.0 {
            self.per_pass_secs = measured;
        } else {
            self.per_pass_secs = 0.5 * self.per_pass_secs + 0.5 * measured;
        }
        self.batches += 1;
        self.pending_sleep += duty_sleep(elapsed, self.duty);
    }

    /// Sleep the accumulated duty gap in cancel-checked slices. Gaps under
    /// `MIN_SLEEP` stay as debt for the next batch so sleep granularity does
    /// not dominate very small grids.
    pub fn sleep_pending(&mut self, cancel: &AtomicBool) {
        if self.pending_sleep < MIN_SLEEP {
            return;
        }
        let dur = std::mem::take(&mut self.pending_sleep);
        sleep_with_cancel(dur, cancel);
    }

    /// Total time still owed as duty-cycle sleep.
    pub fn pending_sleep(&self) -> Duration {
        self.pending_sleep
    }
}

/// Idle time owed after the GPU was busy for `elapsed` at the given duty.
pub fn duty_sleep(elapsed: Duration, duty: f32) -> Duration {
    let duty = duty.clamp(0.01, 1.0);
    if duty >= 1.0 {
        return Duration::ZERO;
    }
    let secs = elapsed.as_secs_f64() * (1.0 / f64::from(duty) - 1.0);
    if secs.is_finite() && secs > 0.0 {
        Duration::from_secs_f64(secs)
    } else {
        Duration::ZERO
    }
}

/// Sleep for `dur` in at most `SLEEP_SLICE` steps, returning early on cancel.
pub fn sleep_with_cancel(dur: Duration, cancel: &AtomicBool) {
    let start = Instant::now();
    loop {
        if cancel.load(Ordering::Relaxed) {
            return;
        }
        let elapsed = start.elapsed();
        if elapsed >= dur {
            return;
        }
        let left = dur - elapsed;
        std::thread::sleep(left.min(SLEEP_SLICE));
    }
}

/// Default CPU thread cap when the caller does not request a count.
///
/// A quarter of the logical cores, clamped to 1..=4, leaving most of the
/// machine free so laptops stay cool and responsive.
pub fn safe_default_threads(cores: Option<usize>) -> usize {
    let cores = cores
        .filter(|&c| c > 0)
        .or_else(|| std::thread::available_parallelism().ok().map(|n| n.get()))
        .unwrap_or(1);
    (cores / 4).clamp(1, 4)
}

/// Resolve CPU threads: explicit request, else a safe default (a quarter of the
/// cores, 1 to 4) so a laptop is never saturated. Always at least one.
pub fn effective_threads(requested: usize, physical_cores: Option<usize>) -> usize {
    if requested > 0 {
        return requested;
    }
    safe_default_threads(physical_cores)
}

/// Cap the process-wide rayon pool when the embedding application has not
/// configured one. Explicit `VORTEX_THREADS` or `RAYON_NUM_THREADS` wins, and
/// an already initialized global pool is left untouched.
pub fn ensure_safe_global_thread_pool() {
    use std::sync::Once;
    static INIT: Once = Once::new();
    INIT.call_once(|| {
        if std::env::var_os("VORTEX_THREADS").is_some()
            || std::env::var_os("RAYON_NUM_THREADS").is_some()
        {
            return;
        }
        let threads = safe_default_threads(None);
        let _ = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .thread_name(|i| format!("vortex-worker-{i}"))
            .build_global();
    });
}

/// Build a named rayon pool with the resolved thread count.
pub fn build_cpu_pool(threads: usize) -> Result<rayon::ThreadPool, String> {
    rayon::ThreadPoolBuilder::new()
        .num_threads(threads.max(1))
        .thread_name(|i| format!("vortex-worker-{i}"))
        .build()
        .map_err(|e| format!("failed to build CPU pool: {e}"))
}

/// Resolve the estimator backend category for a case and budget policy.
pub fn resolve_estimate_backend(case: &CaseDocument, backend: RunBackend) -> EstimateBackend {
    if case.backend == SolverBackend::CompressibleFvm {
        return EstimateBackend::CompressibleFvm;
    }
    match case.dimension {
        Dimension::D2 => match backend {
            // 2D GPU is gated off until CPU parity is restored, so auto runs
            // the CPU solver and only applies the memory estimate it uses.
            RunBackend::Auto | RunBackend::Cpu => EstimateBackend::CpuLbm,
            RunBackend::Gpu | RunBackend::LowPower => EstimateBackend::GpuLbm,
        },
        Dimension::D3 => match backend {
            RunBackend::Auto | RunBackend::Gpu | RunBackend::LowPower => EstimateBackend::GpuLbm,
            RunBackend::Cpu => EstimateBackend::CpuLbm,
        },
    }
}

/// Estimate peak memory for the LBM solver that `case` and `backend` select.
pub fn estimate_case_resources(case: &CaseDocument, backend: RunBackend) -> ResourceEstimate {
    let estimate_backend = resolve_estimate_backend(case, backend);
    let nx = case.grid.nx;
    let ny = case.grid.ny;
    let nz = if case.dimension == Dimension::D2 {
        1
    } else {
        case.grid.nz.max(1)
    };
    estimate_resources(
        nx,
        ny,
        nz,
        case.dimension,
        case.thermal.is_some(),
        estimate_backend,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn duty_sleep_math() {
        let elapsed = Duration::from_millis(60);
        let s = duty_sleep(elapsed, 0.6);
        assert!((s.as_secs_f64() - 0.040).abs() < 1e-6, "got {s:?}");
        assert_eq!(duty_sleep(elapsed, 1.0), Duration::ZERO);
        let half = duty_sleep(elapsed, 0.5);
        assert!((half.as_secs_f64() - 0.060).abs() < 1e-6);
    }

    #[test]
    fn batch_sizing_converges_to_target() {
        let mut pacing = PacingState::new(1.0, 30);
        // First batch is one pass to measure.
        assert_eq!(pacing.passes_for_next_batch(1000), 1);
        pacing.observe(Duration::from_millis(2), 1);
        let passes = pacing.passes_for_next_batch(1000);
        assert_eq!(passes, 15);
        assert_eq!(pacing.passes_for_next_batch(4), 4);
        // Hard ceiling even for very fast passes.
        pacing.observe(Duration::from_micros(1), 15);
        assert!(pacing.passes_for_next_batch(1_000_000) <= MAX_PASSES_PER_BATCH);
    }

    #[test]
    fn pacing_accumulates_small_sleep_debt_and_sleeps_big_gaps() {
        let cancel = AtomicBool::new(false);
        let mut pacing = PacingState::new(0.5, 30);
        pacing.observe(Duration::from_micros(400), 1);
        // 0.4 ms busy at 50 percent owes 0.4 ms, under MIN_SLEEP: kept as debt.
        assert!(pacing.pending_sleep() > Duration::ZERO);
        assert!(pacing.pending_sleep() < MIN_SLEEP);
        for _ in 0..5 {
            pacing.observe(Duration::from_micros(400), 1);
        }
        assert!(pacing.pending_sleep() >= MIN_SLEEP);
        let t0 = Instant::now();
        pacing.sleep_pending(&cancel);
        assert!(t0.elapsed() >= MIN_SLEEP);
        assert!(pacing.pending_sleep() < Duration::from_micros(1));

        // Cancelled flag skips the sleep.
        let cancel = AtomicBool::new(true);
        let mut pacing = PacingState::new(0.2, 30);
        pacing.observe(Duration::from_millis(100), 1);
        let t0 = Instant::now();
        pacing.sleep_pending(&cancel);
        assert!(t0.elapsed() < Duration::from_millis(5));
    }

    #[test]
    fn env_and_toml_precedence() {
        let mut budget = RunBudget::default();
        budget
            .apply_toml("gpu_duty = 0.5\nmax_threads = 6\nbackend = \"cpu\"\n")
            .unwrap();
        assert!((budget.gpu_duty - 0.5).abs() < 1e-6);
        assert_eq!(budget.max_threads, 6);
        assert_eq!(budget.backend, RunBackend::Cpu);

        let env: HashMap<&str, &str> = [
            ("VORTEX_GPU_DUTY", "0.75"),
            ("VORTEX_THREADS", "3"),
            ("VORTEX_BACKEND", "low-power"),
        ]
        .into_iter()
        .collect();
        budget
            .apply_env(|k| env.get(k).map(|v| v.to_string()))
            .unwrap();
        assert!((budget.gpu_duty - 0.75).abs() < 1e-6);
        assert_eq!(budget.max_threads, 3);
        assert_eq!(budget.backend, RunBackend::LowPower);

        let mut bad = RunBudget::default();
        assert!(bad
            .apply_env(|k| (k == "VORTEX_GPU_DUTY").then(|| "2.0".to_string()))
            .is_err());
        assert!(bad.apply_toml("unknown_key = 1\n").is_err());
    }

    #[test]
    fn memory_cap_uses_fraction_or_explicit_bytes() {
        let mut budget = RunBudget::default();
        assert_eq!(budget.memory_cap(1000), 600);
        budget.max_memory_bytes = Some(100);
        assert_eq!(budget.memory_cap(1000), 100);
        budget
            .apply_env(|k| (k == "VORTEX_MAX_MEM").then(|| "40%".to_string()))
            .unwrap();
        assert_eq!(budget.memory_cap(1000), 400);
        budget
            .apply_env(|k| (k == "VORTEX_MAX_MEM").then(|| "12345".to_string()))
            .unwrap();
        assert_eq!(budget.memory_cap(1000), 12345);
    }

    #[test]
    fn threads_default_to_a_safe_quarter_of_cores() {
        assert_eq!(effective_threads(0, Some(10)), 2);
        assert_eq!(effective_threads(0, Some(16)), 4);
        assert_eq!(effective_threads(0, Some(1)), 1);
        assert_eq!(effective_threads(4, Some(10)), 4);
        assert_eq!(RunBudget::unthrottled().duty(), 1.0);
        assert!(!RunBudget::unthrottled().wants_low_power_adapter());
        assert!(RunBudget::default().wants_low_power_adapter());
    }

    #[test]
    fn estimator_covers_3d_gpu_buffers() {
        // 635x560x140 refined case: two 19-direction buffers alone are 7.6 GB.
        let est = estimate_resources(635, 560, 140, Dimension::D3, false, EstimateBackend::GpuLbm);
        assert_eq!(est.cells, 635 * 560 * 140);
        assert!(
            est.estimated_bytes > 14_000_000_000,
            "got {}",
            est.estimated_bytes
        );
        // Thermal adds its D3Q7 buffers.
        let est_t = estimate_resources(635, 560, 140, Dimension::D3, true, EstimateBackend::GpuLbm);
        assert!(est_t.estimated_bytes > est.estimated_bytes + est.cells * 90);
        // CPU 3D is smaller than GPU 3D.
        let cpu = estimate_resources(635, 560, 140, Dimension::D3, false, EstimateBackend::CpuLbm);
        assert!(cpu.estimated_bytes < est.estimated_bytes);
    }
}
