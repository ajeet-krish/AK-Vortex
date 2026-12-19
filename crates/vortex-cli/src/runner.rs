//! Run execution: admission checks, GPU lock, pacing-aware solver loop,
//! clean stop, artifact writing and the result document.

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use vortex_compressible::{CompressibleConfig3D, CompressibleSolver3D};
use vortex_ir::grid::{
    estimate_resources, fit_grid_to_budget, format_bytes, max_nx_with_shape, EstimateBackend,
    ResourceEstimate,
};
use vortex_ir::{
    safe_case_token, CaseDocument, Dimension, FieldSnapshot3D, SolverBackend, SolverTelemetry,
};
use vortex_lbm::thermal::{
    CpuThermalSolver2D, GpuThermalSolver2D, ThermalConfig2D, ThermalSnapshot2D,
};
use vortex_lbm::{
    build_cpu_pool, estimate_case_resources, extract_surface_3d, GpuLock, LbmEngine, LbmEngine3D,
    LockError, ProgressCallback, RunBackend, RunBudget, RunSummary,
};

use crate::checks::{
    build_plan_spec, case_hash, evaluate_deliverables, evaluate_verification, history_to_jsonl,
    plan_hash, resolve_envelope, write_history_plots, VerificationInputs,
};
use crate::contract::{
    atomic_write, compact_json, is_safe_run_id, new_run_id, now_unix, ApprovalRecord, CliError,
    Conventions, DeliverableStatus, Diagnostic, EnvelopeReport, HistoryRow, Manifest, PlotArtifact,
    Provenance, ResultDocument, VerificationReport, EXIT_CANCELLED, EXIT_DIVERGED, EXIT_OK,
};
use crate::job::{apply_job_budget, load_input, resolved_job, validate_input, Input};
use crate::resources::{current_rss_bytes, probe_system, process_alive, SystemResources};
use crate::{
    format_surface_vtk_3d, format_vtk_structured_points, format_vtk_structured_points_3d,
    write_f32_bin, write_snapshot_3d_bin, write_temperature_3d_bin, write_thermal_2d_bin, RunArgs,
    RunMeta,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SolverKind {
    Lbm,
    Thermal,
    Compressible,
}

pub fn solver_kind(input: &Input) -> SolverKind {
    if input.analysis == "thermal" {
        SolverKind::Thermal
    } else if input.case.backend == SolverBackend::CompressibleFvm {
        SolverKind::Compressible
    } else {
        SolverKind::Lbm
    }
}

pub fn prefers_gpu_for(kind: SolverKind, case: &CaseDocument, backend: RunBackend) -> bool {
    match kind {
        SolverKind::Thermal => backend != RunBackend::Cpu,
        SolverKind::Compressible => false,
        SolverKind::Lbm => match backend {
            RunBackend::Cpu => false,
            RunBackend::Gpu | RunBackend::LowPower => true,
            RunBackend::Auto => case.dimension == Dimension::D3,
        },
    }
}

pub fn gpu_lock_needed(kind: SolverKind, case: &CaseDocument, backend: RunBackend) -> bool {
    match kind {
        SolverKind::Thermal => backend != RunBackend::Cpu,
        SolverKind::Compressible => false,
        SolverKind::Lbm => case.dimension == Dimension::D3 && backend != RunBackend::Cpu,
    }
}

/// Resolve the budget: defaults, vortex.toml, env, job file, CLI flags.
pub fn resolve_budget(input: &Input, flags: &crate::BudgetFlags) -> Result<RunBudget, CliError> {
    let mut budget = RunBudget::from_env().map_err(|e| {
        CliError::invalid_with(
            "invalid_budget",
            e,
            None,
            Some("check vortex.toml and VORTEX_* environment variables".to_string()),
        )
    })?;
    if let Some(jb) = &input.job_budget {
        apply_job_budget(&mut budget, jb)?;
    }
    if let Some(backend) = flags.backend {
        budget.backend = backend;
    }
    if let Some(duty) = flags.gpu_duty {
        budget.gpu_duty = duty;
    }
    if let Some(ms) = flags.batch_target_ms {
        budget.batch_target_ms = ms;
    }
    if let Some(threads) = flags.threads {
        budget.max_threads = threads;
    }
    if flags.unthrottled {
        budget.unthrottled = true;
    }
    if let Some(bytes) = flags.max_mem_bytes {
        budget.max_memory_bytes = Some(bytes);
    }
    if let Some(fraction) = flags.max_mem_fraction {
        budget.max_memory_fraction = fraction;
        budget.max_memory_bytes = None;
    }
    Ok(budget)
}

/// Estimate peak memory for the solver this input and policy select.
pub fn estimate_for_input(input: &Input, kind: SolverKind, budget: &RunBudget) -> ResourceEstimate {
    let g = &input.case.grid;
    match kind {
        SolverKind::Lbm => estimate_case_resources(&input.case, budget.backend),
        SolverKind::Compressible => estimate_resources(
            g.nx,
            g.ny,
            g.nz.max(1),
            Dimension::D3,
            input.case.thermal.is_some(),
            EstimateBackend::CompressibleFvm,
        ),
        SolverKind::Thermal => {
            let backend = if budget.backend == RunBackend::Cpu {
                EstimateBackend::CpuThermal
            } else {
                EstimateBackend::GpuThermal
            };
            estimate_resources(g.nx, g.ny, 1, Dimension::D2, true, backend)
        }
    }
}

/// Refuse a run whose estimated peak exceeds the memory cap, with a hint that
/// names the largest grid that fits.
pub fn memory_check(
    est: &ResourceEstimate,
    budget: &RunBudget,
    system: &SystemResources,
) -> Result<u64, CliError> {
    let cap = budget.memory_cap(system.available_ram_bytes);
    if est.estimated_bytes <= cap {
        return Ok(cap);
    }
    let mut hints: Vec<String> = Vec::new();
    if let Some((nx, ny, nz)) = fit_grid_to_budget(est, cap) {
        let cells = u64::from(nx) * u64::from(ny) * u64::from(nz);
        let fits = est
            .bytes_per_node
            .saturating_mul(cells)
            .saturating_add(est.fixed_overhead_bytes);
        hints.push(format!(
            "reduce grid to {nx}x{ny}x{nz} (estimate {})",
            format_bytes(fits)
        ));
    }
    if let Some(nx) = max_nx_with_shape(est, cap) {
        if nx >= 16 {
            hints.push(format!("or keep {}x{} and set nx <= {nx}", est.ny, est.nz));
        }
    }
    hints.push("or raise --max-mem".to_string());
    let hint = hints.join("; ");
    Err(CliError::resource(
        "over_budget",
        format!(
            "estimated peak {} exceeds memory cap {} (available {}, cap {:.0}% of available)",
            format_bytes(est.estimated_bytes),
            format_bytes(cap),
            format_bytes(system.available_ram_bytes),
            budget.max_memory_fraction * 100.0
        ),
        Some(hint),
    ))
}

/// Refuse to reuse an output directory owned by a live job, or a completed
/// run unless --force was passed.
pub fn prepare_output_dir(target: &Path, force: bool) -> Result<(), CliError> {
    if !target.exists() {
        return Ok(());
    }
    let manifest_path = target.join("manifest.json");
    if let Ok(text) = fs::read_to_string(&manifest_path) {
        if let Ok(m) = serde_json::from_str::<Manifest>(&text) {
            if m.status == "running" && m.pid != process::id() && process_alive(m.pid) {
                return Err(CliError::resource(
                    "output_busy",
                    format!(
                        "output directory {} is owned by live job {} (PID {})",
                        target.display(),
                        m.job_id,
                        m.pid
                    ),
                    Some("choose a new --out or wait for that PID to finish".to_string()),
                ));
            }
        }
    }
    let prior = target.join("result.json").exists()
        || manifest_path.exists()
        || target.join("meta.json").exists();
    if prior && !force {
        return Err(CliError::invalid_with(
            "output_exists",
            format!(
                "output directory {} already contains a previous run",
                target.display()
            ),
            Some("out"),
            Some("pass --force to overwrite or choose a new --out".to_string()),
        ));
    }
    Ok(())
}

/// Thread-safe logger writing `logs/solver.log`, optionally echoing to stderr.
pub struct Logger {
    file: Arc<std::sync::Mutex<fs::File>>,
    echo: bool,
}

impl Logger {
    pub fn new(path: &Path, echo: bool) -> Result<Self, CliError> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| {
                CliError::Other(format!("failed to create {}: {e}", parent.display()))
            })?;
        }
        let file = fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(path)
            .map_err(|e| CliError::Other(format!("failed to open {}: {e}", path.display())))?;
        Ok(Self {
            file: Arc::new(std::sync::Mutex::new(file)),
            echo,
        })
    }

    pub fn log(&self, line: impl AsRef<str>) {
        let text = line.as_ref();
        if let Ok(mut f) = self.file.lock() {
            let _ = writeln!(f, "{text}");
            let _ = f.flush();
        }
        if self.echo {
            eprintln!("{text}");
        }
    }

    /// File only, used for per-batch progress.
    pub fn log_quiet(&self, line: impl AsRef<str>) {
        let text = line.as_ref();
        if let Ok(mut f) = self.file.lock() {
            let _ = writeln!(f, "{text}");
            let _ = f.flush();
        }
    }

    pub fn progress_callback(&self) -> ProgressCallback {
        let file = self.file.clone();
        Arc::new(move |step: u64| {
            if let Ok(mut f) = file.lock() {
                let _ = writeln!(f, "progress step={step}");
                let _ = f.flush();
            }
        })
    }
}

struct ExecOutcome {
    backend: String,
    steps_completed: u64,
    max_speed: f32,
    residual: f32,
    cd: f32,
    cl: f32,
    diverged: bool,
    cancelled: bool,
    outputs: Vec<String>,
    flux_history: Vec<serde_json::Value>,
    force_history: Vec<serde_json::Value>,
    history: Vec<HistoryRow>,
    conventions: Conventions,
}

fn grid_for_summary(case: &CaseDocument) -> [u32; 3] {
    let nz = if case.dimension == Dimension::D3 {
        case.grid.nz.max(1)
    } else {
        1
    };
    [case.grid.nx, case.grid.ny, nz]
}

fn write_run_meta(
    target_dir: &Path,
    case: &CaseDocument,
    outcome: &ExecOutcome,
    steps: u32,
    elapsed_ms: u128,
    outputs: &mut Vec<String>,
) -> Result<(), CliError> {
    let meta = RunMeta {
        case_id: case.id.clone(),
        case_name: case.name.clone(),
        backend: outcome.backend.clone(),
        nx: case.grid.nx,
        ny: case.grid.ny,
        nz: case.grid.nz,
        reynolds: case.fluid.reynolds,
        steps_requested: steps,
        steps_completed: outcome.steps_completed,
        max_speed: outcome.max_speed,
        residual: outcome.residual,
        cd: outcome.cd,
        cl: outcome.cl,
        diverged: outcome.diverged,
        elapsed_ms,
        flux_history: outcome.flux_history.clone(),
        force_history: outcome.force_history.clone(),
    };
    let json = serde_json::to_string_pretty(&meta)
        .map_err(|e| CliError::Other(format!("failed to serialize meta.json: {e}")))?;
    atomic_write(
        &target_dir.join("meta.json"),
        format!("{json}\n").as_bytes(),
    )?;
    outputs.push("meta.json".to_string());
    Ok(())
}

fn exec_lbm_2d(
    case: &CaseDocument,
    steps: u32,
    prefer_gpu: bool,
    budget: &RunBudget,
    pool: &rayon::ThreadPool,
    logger: &Logger,
    target_dir: &Path,
) -> Result<ExecOutcome, CliError> {
    let mut engine = LbmEngine::from_case_with_budget(case, prefer_gpu, budget.clone());
    engine.set_progress(logger.progress_callback());
    let backend = engine.backend_label().to_string();
    let mut conventions = crate::checks::base_conventions(case, "lbm");
    {
        let cfg = engine.config();
        conventions.model = format!("LBM D2Q9 MRT (tau={:.4}, les={})", cfg.tau, cfg.use_les);
        conventions.tau = Some(cfg.tau);
        conventions.les = cfg.use_les;
        conventions.les_cs = Some(cfg.cs_smagorinsky);
        conventions.char_length_lattice = Some(cfg.char_length as f64);
        conventions.u_ref_lattice = cfg.u_inflow as f64;
    }
    let mut history = vec![HistoryRow {
        step: 0,
        residual: 0.0,
        max_speed: 0.0,
        mass: engine.total_mass(),
        cd: 0.0,
        cl: 0.0,
    }];
    logger.log(format!(
        "backend={backend} grid={}x{}",
        case.grid.nx, case.grid.ny
    ));
    let mut remaining = steps;
    let mut last_tel = SolverTelemetry::default();
    while remaining > 0 {
        if budget.cancel.load(Ordering::Relaxed) {
            break;
        }
        let batch = remaining.min(250);
        last_tel = pool.install(|| engine.step(batch));
        remaining -= batch;
        history.push(HistoryRow {
            step: last_tel.step,
            residual: last_tel.residual,
            max_speed: last_tel.max_speed,
            mass: engine.total_mass(),
            cd: last_tel.cd,
            cl: last_tel.cl,
        });
        logger.log_quiet(format!(
            "progress step={} max_speed={:.5}",
            last_tel.step, last_tel.max_speed
        ));
        if last_tel.diverged {
            logger.log(format!(
                "diverged at step {} (max_speed={:.4e})",
                last_tel.step, last_tel.max_speed
            ));
            break;
        }
    }
    let snap = engine.snapshot();
    let snap_json = serde_json::to_string(&snap)
        .map_err(|e| CliError::Other(format!("failed to serialize snapshot.json: {e}")))?;
    atomic_write(&target_dir.join("snapshot.json"), snap_json.as_bytes())?;
    let vtk = format_vtk_structured_points(&snap);
    atomic_write(&target_dir.join("field.vtk"), vtk.as_bytes())?;
    let cancelled = budget.cancel.load(Ordering::Relaxed)
        && last_tel.step < u64::from(steps)
        && !last_tel.diverged;
    Ok(ExecOutcome {
        backend,
        steps_completed: last_tel.step,
        max_speed: last_tel.max_speed,
        residual: last_tel.residual,
        cd: last_tel.cd,
        cl: last_tel.cl,
        diverged: last_tel.diverged,
        cancelled,
        outputs: vec!["snapshot.json".to_string(), "field.vtk".to_string()],
        flux_history: Vec::new(),
        force_history: Vec::new(),
        history,
        conventions,
    })
}

fn exec_compressible_3d(
    case: &CaseDocument,
    steps: u32,
    budget: &RunBudget,
    pool: &rayon::ThreadPool,
    logger: &Logger,
    target_dir: &Path,
) -> Result<ExecOutcome, CliError> {
    let cfg = CompressibleConfig3D::from_case(case);
    let mut solver = CompressibleSolver3D::new(cfg);
    let backend = "Compressible-FVM-3D (HLLC/MUSCL)".to_string();
    let mut conventions = crate::checks::base_conventions(case, "compressible");
    conventions.model = format!(
        "Compressible FVM Euler HLLC/MUSCL (Mach={:.2}, gamma={:.3})",
        case.fluid.mach, case.fluid.gamma
    );
    conventions.notes.push("mass is integrated conservative density".to_string());
    let mut history = vec![HistoryRow {
        step: 0,
        residual: 0.0,
        max_speed: 0.0,
        mass: solver.total_mass(),
        cd: 0.0,
        cl: 0.0,
    }];
    logger.log(format!(
        "backend={backend} grid={}x{}x{}",
        case.grid.nx, case.grid.ny, case.grid.nz
    ));
    let mut remaining = steps;
    let mut last_tel = SolverTelemetry::default();
    while remaining > 0 {
        if budget.cancel.load(Ordering::Relaxed) {
            break;
        }
        let batch = remaining.min(250);
        last_tel = pool.install(|| solver.step(batch));
        remaining -= batch;
        history.push(HistoryRow {
            step: last_tel.step,
            residual: last_tel.residual,
            max_speed: last_tel.max_speed,
            mass: solver.total_mass(),
            cd: last_tel.cd,
            cl: last_tel.cl,
        });
        logger.log_quiet(format!(
            "progress step={} max_speed={:.5}",
            last_tel.step, last_tel.max_speed
        ));
        if last_tel.diverged {
            logger.log(format!(
                "diverged at step {} (max_speed={:.4e})",
                last_tel.step, last_tel.max_speed
            ));
            break;
        }
    }
    let mut outputs = Vec::new();
    let snap = solver.snapshot_3d();
    let mach_arr = solver.mach_field();
    let n_cells = (snap.nx as usize) * (snap.ny as usize) * (snap.nz as usize);
    write_snapshot_3d_bin(&target_dir.join("snapshot_3d.bin"), &snap)?;
    write_f32_bin(&target_dir.join("mach_3d.bin"), &mach_arr)?;
    outputs.push("snapshot_3d.bin".to_string());
    outputs.push("mach_3d.bin".to_string());
    if n_cells <= 150_000 {
        let snap_json = serde_json::to_string(&snap)
            .map_err(|e| CliError::Other(format!("failed to serialize snapshot_3d.json: {e}")))?;
        atomic_write(&target_dir.join("snapshot_3d.json"), snap_json.as_bytes())?;
        let mach_json = serde_json::to_string(&mach_arr)
            .map_err(|e| CliError::Other(format!("failed to serialize mach_3d.json: {e}")))?;
        atomic_write(&target_dir.join("mach_3d.json"), mach_json.as_bytes())?;
        let mut vtk_text = format_vtk_structured_points_3d(&snap);
        crate::write_vtk_scalar(&mut vtk_text, "mach", &mach_arr, mach_arr.len());
        atomic_write(&target_dir.join("field.vtk"), vtk_text.as_bytes())?;
        outputs.push("snapshot_3d.json".to_string());
        outputs.push("mach_3d.json".to_string());
        outputs.push("field.vtk".to_string());
    }
    if snap.solid.iter().any(|&s| s != 0) {
        let surf = solver.surface_cp();
        last_tel.cd = surf.cd;
        last_tel.cl = surf.cl;
        let surf_json = serde_json::to_string(&surf)
            .map_err(|e| CliError::Other(format!("failed to serialize surface_cp.json: {e}")))?;
        atomic_write(&target_dir.join("surface_cp.json"), surf_json.as_bytes())?;
        let surf_vtk = format_surface_vtk_3d(&surf);
        atomic_write(&target_dir.join("surface_cp.vtk"), surf_vtk.as_bytes())?;
        outputs.push("surface_cp.json".to_string());
        outputs.push("surface_cp.vtk".to_string());
        if let Some(last) = history.last_mut() {
            last.cd = last_tel.cd;
            last.cl = last_tel.cl;
        }
    }
    let cancelled = budget.cancel.load(Ordering::Relaxed)
        && last_tel.step < u64::from(steps)
        && !last_tel.diverged;
    Ok(ExecOutcome {
        backend,
        steps_completed: last_tel.step,
        max_speed: last_tel.max_speed,
        residual: last_tel.residual,
        cd: last_tel.cd,
        cl: last_tel.cl,
        diverged: last_tel.diverged,
        cancelled,
        outputs,
        flux_history: Vec::new(),
        force_history: Vec::new(),
        history,
        conventions,
    })
}

fn exec_lbm_3d(
    case: &CaseDocument,
    steps: u32,
    avg_from: u32,
    prefer_gpu: bool,
    budget: &RunBudget,
    pool: &rayon::ThreadPool,
    logger: &Logger,
    target_dir: &Path,
) -> Result<ExecOutcome, CliError> {
    let mut engine = LbmEngine3D::from_case_with_budget(case, prefer_gpu, budget.clone());
    engine.set_progress(logger.progress_callback());
    let backend = engine.backend_label().to_string();
    let mut conventions = crate::checks::base_conventions(case, "lbm");
    {
        let cfg = engine.config();
        conventions.model = format!(
            "LBM D3Q19 regularized (tau={:.4}, les={}, trt={})",
            cfg.tau, cfg.use_les, cfg.trt
        );
        conventions.tau = Some(cfg.tau);
        conventions.les = cfg.use_les;
        conventions.les_cs = Some(cfg.cs_smagorinsky);
        conventions.char_length_lattice = Some(cfg.char_length as f64);
        conventions.ref_area_lattice = Some(cfg.ref_area as f64);
        conventions.u_ref_lattice = cfg.u_inflow as f64;
    }
    let mut history = vec![HistoryRow {
        step: 0,
        residual: 0.0,
        max_speed: 0.0,
        mass: engine.total_mass(),
        cd: 0.0,
        cl: 0.0,
    }];
    logger.log(format!(
        "backend={backend} grid={}x{}x{}",
        case.grid.nx, case.grid.ny, case.grid.nz
    ));
    let mut remaining = steps;
    let mut last_tel = SolverTelemetry::default();
    let mut flux_history: Vec<serde_json::Value> = Vec::new();
    let mut force_history: Vec<serde_json::Value> = Vec::new();
    let mut flux_q_prev: Option<f64> = None;
    let mut acc: Option<(Vec<f32>, Vec<f32>, Vec<f32>, Vec<f32>, Vec<f32>, Vec<f32>)> = None;
    let mut samples: u64 = 0;
    let mut outputs = Vec::new();

    while remaining > 0 {
        if budget.cancel.load(Ordering::Relaxed) {
            break;
        }
        let batch = remaining.min(250);
        last_tel = pool.install(|| engine.step(batch));
        remaining -= batch;
        history.push(HistoryRow {
            step: last_tel.step,
            residual: last_tel.residual,
            max_speed: last_tel.max_speed,
            mass: engine.total_mass(),
            cd: last_tel.cd,
            cl: last_tel.cl,
        });
        logger.log_quiet(format!(
            "progress step={} max_speed={:.5}",
            last_tel.step, last_tel.max_speed
        ));
        if case.thermal.is_some() && !last_tel.diverged {
            let tpar = case.thermal.as_ref().unwrap();
            let d_t_ref = (tpar.wall_temp - tpar.ambient_temp).abs();
            let theta_wall = ((tpar.wall_temp - tpar.ambient_temp) / d_t_ref) as f32;
            let dx_m = {
                let cfg = engine.config();
                case.grid.lx / cfg.nx as f64
            };
            if let Some(th) = engine.snapshot_temperature() {
                let cfg = engine.config();
                let solid = &cfg.solid_mask;
                let nx = cfg.nx as usize;
                let ny = cfg.ny as usize;
                let nz = cfg.nz as usize;
                let mut qsum = 0.0f64;
                for z in 1..nz.saturating_sub(1) {
                    for y in 1..ny.saturating_sub(1) {
                        let row = (z * ny + y) * nx;
                        for x in 1..nx.saturating_sub(1) {
                            let idx = row + x;
                            if solid[idx] != 0 {
                                continue;
                            }
                            let cell = th[idx];
                            if !cell.is_finite() {
                                continue;
                            }
                            let mut nb = 0i32;
                            if solid[idx - 1] != 0 {
                                nb += 1;
                            }
                            if solid[idx + 1] != 0 {
                                nb += 1;
                            }
                            if solid[idx - nx] != 0 {
                                nb += 1;
                            }
                            if solid[idx + nx] != 0 {
                                nb += 1;
                            }
                            if solid[idx - nx * ny] != 0 {
                                nb += 1;
                            }
                            if solid[idx + nx * ny] != 0 {
                                nb += 1;
                            }
                            if nb > 0 {
                                qsum += (theta_wall - cell) as f64 * nb as f64 / (0.5 * dx_m)
                                    * dx_m
                                    * dx_m;
                            }
                        }
                    }
                }
                let q_w = qsum * 0.0261 * d_t_ref;
                flux_history.push(serde_json::json!({
                    "step": last_tel.step,
                    "q_surface_proxy_w": q_w,
                    "drift_pct_vs_prev": flux_q_prev.map(|p| 100.0 * (q_w - p) / p.abs().max(1e-9)).unwrap_or(0.0)
                }));
                flux_q_prev = Some(q_w);
            }
        }
        if avg_from > 0 && last_tel.step >= avg_from as u64 && !last_tel.diverged {
            let s3 = engine.snapshot_3d();
            let ncur = s3.u.len();
            if acc.is_none() {
                acc = Some((
                    vec![0.0f32; ncur],
                    vec![0.0f32; ncur],
                    vec![0.0f32; ncur],
                    vec![0.0f32; ncur],
                    vec![0.0f32; ncur],
                    vec![0.0f32; ncur],
                ));
            }
            let (acc_u, acc_v, acc_w, acc_speed, acc_rho, acc_p) = acc.as_mut().unwrap();
            for i in 0..ncur {
                acc_u[i] += s3.u[i];
                acc_v[i] += s3.v[i];
                acc_w[i] += s3.w[i];
                acc_speed[i] += s3.speed[i];
                acc_rho[i] += s3.rho[i];
                acc_p[i] += s3.pressure[i];
            }
            samples += 1;
            let cfg3d = engine.config();
            let cell_area_phys =
                (case.grid.ly / case.grid.ny as f64) * (case.grid.lz / case.grid.nz as f64);
            let ref_area_phys = (cfg3d.ref_area as f64 * cell_area_phys) as f32;
            let surf_s = extract_surface_3d(
                &s3,
                case.grid.lx,
                case.grid.ly,
                case.grid.lz,
                cfg3d.u_inflow,
                ref_area_phys,
            );
            force_history.push(serde_json::json!({
                "step": last_tel.step,
                "cd": surf_s.cd,
                "cl": surf_s.cl,
                "cz": surf_s.cz
            }));
        }
        if last_tel.diverged {
            logger.log(format!(
                "diverged at step {} (max_speed={:.4e})",
                last_tel.step, last_tel.max_speed
            ));
            break;
        }
    }

    let snap = engine.snapshot_3d();
    let n_cells = (snap.nx as usize) * (snap.ny as usize) * (snap.nz as usize);
    write_snapshot_3d_bin(&target_dir.join("snapshot_3d.bin"), &snap)?;
    outputs.push("snapshot_3d.bin".to_string());
    if avg_from > 0 && samples > 0 && acc.is_some() {
        let (acc_u, acc_v, acc_w, acc_speed, acc_rho, acc_p) = acc.unwrap();
        let inv = 1.0 / samples as f32;
        let avg = FieldSnapshot3D {
            nx: snap.nx,
            ny: snap.ny,
            nz: snap.nz,
            step: snap.step,
            u: acc_u.iter().map(|&x| x * inv).collect(),
            v: acc_v.iter().map(|&x| x * inv).collect(),
            w: acc_w.iter().map(|&x| x * inv).collect(),
            speed: acc_speed.iter().map(|&x| x * inv).collect(),
            rho: acc_rho.iter().map(|&x| x * inv).collect(),
            pressure: acc_p.iter().map(|&x| x * inv).collect(),
            solid: snap.solid.clone(),
        };
        write_snapshot_3d_bin(&target_dir.join("snapshot_avg_3d.bin"), &avg)?;
        outputs.push("snapshot_avg_3d.bin".to_string());
        let cfg3d = engine.config();
        let cell_area_phys =
            (case.grid.ly / case.grid.ny as f64) * (case.grid.lz / case.grid.nz as f64);
        let ref_area_phys = (cfg3d.ref_area as f64 * cell_area_phys) as f32;
        let surf_avg = extract_surface_3d(
            &avg,
            case.grid.lx,
            case.grid.ly,
            case.grid.lz,
            cfg3d.u_inflow,
            ref_area_phys,
        );
        let surf_json = serde_json::to_string(&surf_avg).map_err(|e| {
            CliError::Other(format!("failed to serialize surface_cp_avg.json: {e}"))
        })?;
        atomic_write(
            &target_dir.join("surface_cp_avg.json"),
            surf_json.as_bytes(),
        )?;
        atomic_write(
            &target_dir.join("surface_cp_avg.vtk"),
            format_surface_vtk_3d(&surf_avg).as_bytes(),
        )?;
        outputs.push("surface_cp_avg.json".to_string());
        outputs.push("surface_cp_avg.vtk".to_string());
        logger.log(format!(
            "Averaged snapshot written from {samples} samples (avg_from={avg_from}); cd={:.5} cl={:.5} cz={:.5}",
            surf_avg.cd, surf_avg.cl, surf_avg.cz
        ));
    }
    if case.thermal.is_some() {
        let theta = engine.snapshot_temperature().ok_or_else(|| {
            CliError::invalid("thermal 3D requires GPU LBM backend; temperature unavailable")
        })?;
        write_temperature_3d_bin(
            &target_dir.join("theta_3d.bin"),
            snap.nx,
            snap.ny,
            snap.nz,
            &theta,
        )?;
        outputs.push("theta_3d.bin".to_string());
    }
    if n_cells <= 150_000 {
        let snap_json = serde_json::to_string(&snap)
            .map_err(|e| CliError::Other(format!("failed to serialize snapshot_3d.json: {e}")))?;
        atomic_write(&target_dir.join("snapshot_3d.json"), snap_json.as_bytes())?;
        let vtk = format_vtk_structured_points_3d(&snap);
        atomic_write(&target_dir.join("field.vtk"), vtk.as_bytes())?;
        outputs.push("snapshot_3d.json".to_string());
        outputs.push("field.vtk".to_string());
    }
    if snap.solid.iter().any(|&s| s != 0) {
        let cfg3d = engine.config();
        let cell_area_phys =
            (case.grid.ly / case.grid.ny as f64) * (case.grid.lz / case.grid.nz as f64);
        let ref_area_phys = (cfg3d.ref_area as f64 * cell_area_phys) as f32;
        let surf = extract_surface_3d(
            &snap,
            case.grid.lx,
            case.grid.ly,
            case.grid.lz,
            cfg3d.u_inflow,
            ref_area_phys,
        );
        last_tel.cd = surf.cd;
        last_tel.cl = surf.cl;
        let surf_json = serde_json::to_string(&surf)
            .map_err(|e| CliError::Other(format!("failed to serialize surface_cp.json: {e}")))?;
        atomic_write(&target_dir.join("surface_cp.json"), surf_json.as_bytes())?;
        let surf_vtk = format_surface_vtk_3d(&surf);
        atomic_write(&target_dir.join("surface_cp.vtk"), surf_vtk.as_bytes())?;
        outputs.push("surface_cp.json".to_string());
        outputs.push("surface_cp.vtk".to_string());
        if let Some(last) = history.last_mut() {
            last.cd = last_tel.cd;
            last.cl = last_tel.cl;
        }
    }
    let cancelled = budget.cancel.load(Ordering::Relaxed)
        && last_tel.step < u64::from(steps)
        && !last_tel.diverged;
    Ok(ExecOutcome {
        backend,
        steps_completed: last_tel.step,
        max_speed: last_tel.max_speed,
        residual: last_tel.residual,
        cd: last_tel.cd,
        cl: last_tel.cl,
        diverged: last_tel.diverged,
        cancelled,
        outputs,
        flux_history,
        force_history,
        history,
        conventions,
    })
}

fn exec_thermal_2d(
    case: &CaseDocument,
    steps: u32,
    prefer_gpu: bool,
    budget: &RunBudget,
    pool: &rayon::ThreadPool,
    logger: &Logger,
    target_dir: &Path,
) -> Result<ExecOutcome, CliError> {
    let cfg = ThermalConfig2D::from_case(case)
        .map_err(|e| CliError::invalid_with("invalid_thermal_config", e, Some("case"), None))?;
    let start = Instant::now();
    let mut conventions = crate::checks::base_conventions(case, "thermal");
    conventions.model = format!(
        "Thermal 2D DDF (tau={:.3}, tau_t={:.3}, Pr={:.2})",
        cfg.tau, cfg.tau_t, cfg.prandtl
    );
    conventions.tau = Some(cfg.tau);
    conventions.dx_m = Some(cfg.dx_m);
    conventions.time_step = Some(cfg.dt_s);
    conventions.u_ref_lattice = cfg.u_inflow as f64;
    conventions.notes.push("theta = (T - T_ambient) / delta_t_ref".to_string());
    let mut outputs = Vec::new();
    let initial_mass = {
        let c = cfg.clone();
        if prefer_gpu {
            GpuThermalSolver2D::try_new_with_budget(c, budget.clone())
                .map(|s| s.total_mass())
                .unwrap_or(0.0)
        } else {
            CpuThermalSolver2D::new_with_cancel(c, budget.cancel.clone()).total_mass()
        }
    };
    let (snap, backend, cancelled, diverged, completed): (
        ThermalSnapshot2D,
        String,
        bool,
        bool,
        u64,
    ) = if prefer_gpu {
        if let Some(mut gpu) = GpuThermalSolver2D::try_new_with_budget(cfg.clone(), budget.clone())
        {
            gpu.set_progress(logger.progress_callback());
            let backend = gpu.backend_label().to_string();
            logger.log(format!(
                "backend={backend} grid={}x{}",
                case.grid.nx, case.grid.ny
            ));
            let mut remaining = steps;
            let mut last = gpu.snapshot();
            while remaining > 0 {
                if budget.cancel.load(Ordering::Relaxed) {
                    break;
                }
                let batch = remaining.min(250);
                last = gpu.step(batch);
                remaining -= batch;
                logger.log_quiet(format!("progress step={}", last.step));
                if gpu.diverged {
                    break;
                }
            }
            let completed = last.step;
            let cancelled = budget.cancel.load(Ordering::Relaxed)
                && completed < u64::from(steps)
                && !gpu.diverged;
            (last, backend, cancelled, gpu.diverged, completed)
        } else {
            let mut cpu = CpuThermalSolver2D::new_with_cancel(cfg.clone(), budget.cancel.clone());
            let backend = "CPU-THERMAL-2D (rayon, GPU declined)".to_string();
            run_cpu_thermal(&mut cpu, steps, budget, pool, logger).map(
                |(snap, cancelled, diverged)| (snap, backend.clone(), cancelled, diverged, 0),
            )?
        }
    } else {
        let mut cpu = CpuThermalSolver2D::new_with_cancel(cfg.clone(), budget.cancel.clone());
        let backend = "CPU-THERMAL-2D (rayon)".to_string();
        run_cpu_thermal(&mut cpu, steps, budget, pool, logger)
            .map(|(snap, cancelled, diverged)| (snap, backend.clone(), cancelled, diverged, 0))?
    };
    let completed = if completed == 0 { snap.step } else { completed };
    write_thermal_2d_bin(&target_dir.join("thermal_2d.bin"), &snap)?;
    outputs.push("thermal_2d.bin".to_string());
    let meta = serde_json::json!({
        "case_id": case.id,
        "case_name": case.name,
        "backend": backend.clone(),
        "nx": snap.nx,
        "ny": snap.ny,
        "dx_m": cfg.dx_m,
        "dt_s": cfg.dt_s,
        "tau": cfg.tau,
        "tau_t": cfg.tau_t,
        "buoyancy_y_lat": cfg.buoyancy_y,
        "u_inflow_lat": cfg.u_inflow,
        "u_phys": cfg.u_phys,
        "ambient_temp": cfg.ambient_temp,
        "wall_temp": cfg.wall_temp,
        "delta_t_ref": cfg.delta_t_ref,
        "axisymmetric": cfg.axisymmetric,
        "steps": snap.step,
        "max_speed": snap.max_speed,
        "max_theta": snap.max_theta,
        "residual": snap.residual,
        "diverged": diverged,
        "elapsed_ms": start.elapsed().as_millis() as u64
    });
    let meta_text = serde_json::to_string_pretty(&meta)
        .map_err(|e| CliError::Other(format!("failed to serialize meta.json: {e}")))?;
    atomic_write(&target_dir.join("meta.json"), meta_text.as_bytes())?;
    outputs.push("meta.json".to_string());
    let history = vec![
        HistoryRow {
            step: 0,
            residual: 0.0,
            max_speed: 0.0,
            mass: initial_mass,
            cd: 0.0,
            cl: 0.0,
        },
        HistoryRow {
            step: completed,
            residual: snap.residual,
            max_speed: snap.max_speed,
            mass: initial_mass,
            cd: 0.0,
            cl: 0.0,
        },
    ];
    Ok(ExecOutcome {
        backend,
        steps_completed: completed,
        max_speed: snap.max_speed,
        residual: snap.residual,
        cd: 0.0,
        cl: 0.0,
        diverged,
        cancelled,
        outputs,
        flux_history: Vec::new(),
        force_history: Vec::new(),
        history,
        conventions,
    })
}

fn run_cpu_thermal(
    cpu: &mut CpuThermalSolver2D,
    steps: u32,
    budget: &RunBudget,
    pool: &rayon::ThreadPool,
    logger: &Logger,
) -> Result<(ThermalSnapshot2D, bool, bool), CliError> {
    let mut remaining = steps;
    let mut last = cpu.snapshot();
    while remaining > 0 {
        if budget.cancel.load(Ordering::Relaxed) {
            break;
        }
        let batch = remaining.min(250);
        last = pool.install(|| cpu.step(batch));
        remaining -= batch;
        logger.log_quiet(format!("progress step={}", last.step));
        if cpu.diverged {
            break;
        }
    }
    let cancelled =
        budget.cancel.load(Ordering::Relaxed) && last.step < u64::from(steps) && !cpu.diverged;
    Ok((last, cancelled, cpu.diverged))
}

fn write_manifest(
    target_dir: &Path,
    run_id: &str,
    case_id: &str,
    status: &str,
    started_unix: u64,
    budget_summary: &vortex_lbm::BudgetSummary,
) -> Result<(), CliError> {
    let manifest = Manifest {
        schema_version: "1".to_string(),
        job_id: run_id.to_string(),
        case_id: case_id.to_string(),
        pid: process::id(),
        status: status.to_string(),
        started_unix,
        updated_unix: now_unix(),
        output_dir: target_dir.display().to_string(),
        log_file: "logs/solver.log".to_string(),
        result_file: "result.json".to_string(),
        budget: budget_summary.clone(),
    };
    let text = serde_json::to_string_pretty(&manifest)
        .map_err(|e| CliError::Other(format!("failed to serialize manifest.json: {e}")))?;
    atomic_write(
        &target_dir.join("manifest.json"),
        format!("{text}\n").as_bytes(),
    )
}

/// Spawn this binary detached, forwarding the run flags, and print the start
/// record. The child owns the output directory and writes result.json.
fn spawn_detached(args: &RunArgs, run_id: &str, target_dir: &Path) -> Result<i32, CliError> {
    let logs = target_dir.join("logs");
    fs::create_dir_all(&logs)
        .map_err(|e| CliError::Other(format!("failed to create {}: {e}", logs.display())))?;
    let exe = std::env::current_exe()
        .map_err(|e| CliError::Other(format!("failed to locate vortex binary: {e}")))?;
    let mut cmd = process::Command::new(exe);
    cmd.arg("run").arg(&args.input);
    if let Some(steps) = args.steps {
        cmd.args(["--steps", &steps.to_string()]);
    }
    if let Some(avg_from) = args.avg_from {
        cmd.args(["--avg-from", &avg_from.to_string()]);
    }
    cmd.args(["--out", &target_dir.to_string_lossy()]);
    cmd.args(["--run-id", run_id, "--json"]);
    if args.force {
        cmd.arg("--force");
    }
    if args.wait_lock {
        cmd.arg("--wait");
    }
    if let Some(approve) = &args.approve {
        cmd.args(["--approve", approve]);
    }
    if args.allow_outside_envelope {
        cmd.arg("--allow-outside-envelope");
    }
    if let Some(secs) = args.timeout_secs {
        cmd.args(["--timeout-secs", &secs.to_string()]);
    }
    if let Some(backend) = args.budget.backend {
        cmd.args(["--backend", backend.label()]);
    }
    if let Some(duty) = args.budget.gpu_duty {
        cmd.args(["--gpu-duty", &duty.to_string()]);
    }
    if let Some(ms) = args.budget.batch_target_ms {
        cmd.args(["--batch-target-ms", &ms.to_string()]);
    }
    if let Some(threads) = args.budget.threads {
        cmd.args(["--threads", &threads.to_string()]);
    }
    if args.budget.unthrottled {
        cmd.arg("--unthrottled");
    }
    if let Some(bytes) = args.budget.max_mem_bytes {
        cmd.args(["--max-mem", &bytes.to_string()]);
    }
    if let Some(fraction) = args.budget.max_mem_fraction {
        cmd.args(["--max-mem", &format!("{}%", (fraction * 100.0).round())]);
    }
    let stdout = fs::File::create(logs.join("stdout.log"))
        .map_err(|e| CliError::Other(format!("failed to create logs/stdout.log: {e}")))?;
    let stderr = fs::File::create(logs.join("stderr.log"))
        .map_err(|e| CliError::Other(format!("failed to create logs/stderr.log: {e}")))?;
    cmd.stdin(process::Stdio::null())
        .stdout(process::Stdio::from(stdout))
        .stderr(process::Stdio::from(stderr));
    let child = cmd
        .spawn()
        .map_err(|e| CliError::Other(format!("failed to spawn detached run: {e}")))?;
    let payload = serde_json::json!({
        "run_id": run_id,
        "job_id": run_id,
        "pid": child.id(),
        "status": "started",
        "output_dir": target_dir.display().to_string(),
        "result": target_dir.join("result.json").display().to_string(),
        "log": target_dir.join("logs/solver.log").display().to_string(),
    });
    println!("{}", compact_json(&payload)?);
    Ok(EXIT_OK)
}

/// Entry point for `vortex run`.
pub fn run(args: &RunArgs) -> Result<i32, CliError> {
    let mut input = load_input(&args.input)?;
    if let Some(analysis) = &args.analysis_override {
        input.analysis = analysis.to_ascii_lowercase();
    }
    let report = validate_input(&input);
    if !report.valid {
        let first = &report.errors[0];
        return Err(CliError::invalid_with(
            &first.code,
            first.message.clone(),
            first.field.as_deref(),
            first.hint.clone(),
        ));
    }
    let warnings: Vec<String> = report
        .warnings
        .iter()
        .map(|w| format!("{}: {}", w.code, w.message))
        .collect();
    let case = input.case.clone();
    let steps = args.steps.or(input.steps).unwrap_or(1000);
    if steps == 0 || steps > 1_000_000 {
        return Err(CliError::invalid_with(
            "steps_out_of_range",
            format!("steps {steps} out of range [1, 1000000]"),
            Some("steps"),
            None,
        ));
    }
    let avg_from = args.avg_from.or(input.avg_from).unwrap_or(0);
    let timeout_secs = args.timeout_secs.or(input.timeout_secs);
    let kind = solver_kind(&input);
    let budget = resolve_budget(&input, &args.budget)?;
    let system = probe_system();
    let budget_summary = budget.summary(system.physical_cpus, system.available_ram_bytes);
    let est = estimate_for_input(&input, kind, &budget);
    memory_check(&est, &budget, &system)?;
    let allow_outside = input.allow_outside_envelope || args.allow_outside_envelope;
    let mut envelope = resolve_envelope(&input.analysis, &case);
    envelope.override_used = allow_outside && envelope.status == "outside_validated_envelope";
    if envelope.status == "outside_validated_envelope" && !allow_outside {
        return Err(CliError::resource(
            "outside_validated_envelope",
            envelope.reason.clone(),
            Some(format!(
                "the declared envelope is {}; set allow_outside_envelope true in the job or pass --allow-outside-envelope, then re-run plan and approve the new hash",
                envelope.limits
            )),
        ));
    }
    let plan_spec = build_plan_spec(
        &case,
        &input.analysis,
        steps,
        avg_from,
        timeout_secs,
        args.out_dir.as_deref(),
        &budget,
        allow_outside,
    );
    let expected_hash = plan_hash(&plan_spec)?;
    match args.approve.as_deref() {
        None => {
            return Err(CliError::resource(
                "approval_required",
                "run requires explicit engineer approval tied to the exact resolved plan",
                Some(format!(
                    "run `vortex plan {} --json`, review the plan, then pass --approve <plan_hash>",
                    args.input.display()
                )),
            ));
        }
        Some(given) if given != expected_hash => {
            return Err(CliError::resource(
                "approval_mismatch",
                format!("approval '{given}' does not match the resolved plan hash {expected_hash}"),
                Some("the case, steps, budget, backend, analysis, output path or envelope override changed; run `vortex plan` again and approve the new hash".to_string()),
            ));
        }
        Some(_) => {}
    }
    let approval = Some(ApprovalRecord {
        plan_hash: expected_hash.clone(),
        case_hash: case_hash(&case),
        approved_at_unix: now_unix(),
        approval_method: "--approve".to_string(),
    });
    let prefer_gpu = prefers_gpu_for(kind, &case, budget.backend);

    let run_id = match &args.run_id {
        Some(id) => {
            if !is_safe_run_id(id) {
                return Err(CliError::invalid_with(
                    "invalid_run_id",
                    format!("invalid run id '{id}'"),
                    Some("run_id"),
                    Some("use ASCII letters, digits, '-' and '_'".to_string()),
                ));
            }
            id.clone()
        }
        None => new_run_id(&safe_case_token(&case.id)),
    };
    let target_dir = args
        .out_dir
        .clone()
        .unwrap_or_else(|| PathBuf::from("runs").join(&run_id));

    prepare_output_dir(&target_dir, args.force)?;

    if args.detach {
        if gpu_lock_needed(kind, &case, budget.backend) && !args.wait_lock {
            let lock_path = GpuLock::default_path();
            match GpuLock::try_acquire(&lock_path) {
                Ok(lock) => lock.release(),
                Err(err @ LockError::Busy { .. }) => {
                    return Err(CliError::resource(
                        "gpu_busy",
                        err.to_string(),
                        Some("rerun with --wait, or wait for the holder to finish".to_string()),
                    ));
                }
                Err(err) => return Err(CliError::Other(err.to_string())),
            }
        }
        return spawn_detached(args, &run_id, &target_dir);
    }

    fs::create_dir_all(target_dir.join("logs")).map_err(|e| {
        CliError::Other(format!(
            "failed to create {}: {e}",
            target_dir.join("logs").display()
        ))
    })?;
    let log_path = target_dir.join("logs/solver.log");
    let logger = Logger::new(&log_path, !args.json)?;
    logger.log(format!(
        "vortex run id={run_id} case={} analysis={} steps={steps}",
        case.id, input.analysis
    ));
    logger.log(format!(
        "budget: backend={} gpu_duty={:.2} batch_target_ms={} threads={} max_mem={} unthrottled={}",
        budget.backend.label(),
        budget.duty(),
        budget.batch_target_ms,
        budget_summary.effective_threads,
        format_bytes(budget_summary.max_memory_bytes),
        budget.unthrottled
    ));
    logger.log(format!(
        "estimate: {} ({} bytes/node, fixed {}) cap {}; verdict fits",
        format_bytes(est.estimated_bytes),
        est.bytes_per_node,
        format_bytes(est.fixed_overhead_bytes),
        format_bytes(budget_summary.max_memory_bytes)
    ));

    let _gpu_lock: Option<GpuLock> = if gpu_lock_needed(kind, &case, budget.backend) {
        let lock_path = GpuLock::default_path();
        let lock = if args.wait_lock {
            logger.log(format!("waiting for GPU lock {}", lock_path.display()));
            GpuLock::acquire_wait(&lock_path)
        } else {
            GpuLock::try_acquire(&lock_path)
        };
        match lock {
            Ok(lock) => {
                logger.log(format!("gpu lock acquired {}", lock_path.display()));
                Some(lock)
            }
            Err(err @ LockError::Busy { .. }) => {
                return Err(CliError::resource(
                    "gpu_busy",
                    err.to_string(),
                    Some("rerun with --wait, or wait for the holder to finish".to_string()),
                ));
            }
            Err(e) => return Err(CliError::Other(e.to_string())),
        }
    } else {
        None
    };

    let started_unix = now_unix();
    write_manifest(
        &target_dir,
        &run_id,
        &case.id,
        "running",
        started_unix,
        &budget_summary,
    )?;
    let resolved = resolved_job(&run_id, &input, steps, timeout_secs, &budget, avg_from);
    let resolved_text = serde_json::to_string_pretty(&resolved)
        .map_err(|e| CliError::Other(format!("failed to serialize job.json: {e}")))?;
    let job_file = target_dir.join("job.json");
    atomic_write(&job_file, format!("{resolved_text}\n").as_bytes())?;

    // Signal handlers: SIGINT and SIGTERM set the shared cancel flag.
    #[cfg(unix)]
    {
        for signal in [libc::SIGINT, libc::SIGTERM] {
            let flag = budget.cancel.clone();
            // The handler only stores to an atomic flag, which is
            // async-signal-safe; no allocation or locks run in signal context.
            let _ = unsafe {
                signal_hook_registry::register(signal, move || {
                    flag.store(true, Ordering::Relaxed);
                })
            };
        }
    }
    #[cfg(not(unix))]
    {
        // Portable fallback: no OS signal registration in this build.
    }
    let done = Arc::new(AtomicBool::new(false));
    let timed_out = Arc::new(AtomicBool::new(false));
    if let Some(secs) = timeout_secs {
        let cancel = budget.cancel.clone();
        let done = done.clone();
        let timed_out = timed_out.clone();
        thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(secs);
            while Instant::now() < deadline {
                if done.load(Ordering::Relaxed) || cancel.load(Ordering::Relaxed) {
                    return;
                }
                thread::sleep(Duration::from_millis(50));
            }
            if !done.load(Ordering::Relaxed) {
                timed_out.store(true, Ordering::Relaxed);
                cancel.store(true, Ordering::Relaxed);
            }
        });
    }

    let threads = budget_summary.effective_threads;
    let pool = build_cpu_pool(threads).map_err(CliError::Other)?;
    let start = Instant::now();
    let outcome = match kind {
        SolverKind::Lbm if case.dimension == Dimension::D2 => exec_lbm_2d(
            &case,
            steps,
            prefer_gpu,
            &budget,
            &pool,
            &logger,
            &target_dir,
        )?,
        SolverKind::Lbm => exec_lbm_3d(
            &case,
            steps,
            avg_from,
            prefer_gpu,
            &budget,
            &pool,
            &logger,
            &target_dir,
        )?,
        SolverKind::Compressible => {
            exec_compressible_3d(&case, steps, &budget, &pool, &logger, &target_dir)?
        }
        SolverKind::Thermal => exec_thermal_2d(
            &case,
            steps,
            prefer_gpu,
            &budget,
            &pool,
            &logger,
            &target_dir,
        )?,
    };
    done.store(true, Ordering::Relaxed);
    drop(_gpu_lock);
    let elapsed_ms = start.elapsed().as_millis() as u64;
    let timed_out_flag = timed_out.load(Ordering::Relaxed);
    let cancelled =
        outcome.cancelled || (timed_out_flag && outcome.steps_completed < u64::from(steps));
    let status = if outcome.diverged {
        "diverged"
    } else if cancelled {
        "cancelled"
    } else {
        "ok"
    };
    let exit_code = match status {
        "ok" => EXIT_OK,
        "diverged" => EXIT_DIVERGED,
        "cancelled" => EXIT_CANCELLED,
        _ => crate::contract::EXIT_ERROR,
    };
    let steps_per_sec = if elapsed_ms > 0 {
        outcome.steps_completed as f64 / (elapsed_ms as f64 / 1000.0)
    } else {
        0.0
    };
    let mut outputs = outcome.outputs.clone();
    if kind != SolverKind::Thermal {
        write_run_meta(
            &target_dir,
            &case,
            &outcome,
            steps,
            u128::from(elapsed_ms),
            &mut outputs,
        )?;
    }
    let history_text = history_to_jsonl(&outcome.history)?;
    atomic_write(&target_dir.join("history.jsonl"), history_text.as_bytes())?;
    outputs.push("history.jsonl".to_string());
    let plots = write_history_plots(&outcome.history, &target_dir);
    for plot in &plots {
        if plot.status == "ok" {
            outputs.push(plot.path.clone());
        }
    }
    let policy = crate::checks::resolve_policy(&case, input.checks.as_ref(), &input.analysis);
    let peak_rss = current_rss_bytes();
    let (verification, mut diagnostics) = evaluate_verification(&VerificationInputs {
        analysis: &input.analysis,
        case: &case,
        steps_requested: steps,
        steps_completed: outcome.steps_completed,
        diverged: outcome.diverged,
        cancelled,
        max_speed: outcome.max_speed,
        residual: outcome.residual,
        history: &outcome.history,
        policy,
        backend_used: &outcome.backend,
        backend_requested: budget.backend.label(),
    });
    if envelope.override_used {
        diagnostics.push(Diagnostic {
            code: "outside_envelope_override".to_string(),
            severity: "warning".to_string(),
            message: format!("run executed outside the declared validated envelope with recorded override: {}", envelope.reason),
            evidence: Vec::new(),
            suggested_actions: vec![crate::contract::SuggestedAction {
                action: "treat the result as outside the validated envelope".to_string(),
                rationale: "allow_outside_envelope was set".to_string(),
                command: None,
            }],
        });
    }
    if outcome.backend.to_ascii_lowercase().contains("declined") {
        diagnostics.push(Diagnostic {
            code: "backend_declined".to_string(),
            severity: "warning".to_string(),
            message: format!("GPU backend was requested but declined; ran on {}", outcome.backend),
            evidence: Vec::new(),
            suggested_actions: vec![crate::contract::SuggestedAction {
                action: "use --backend cpu explicitly or adjust the case (LES or channel flow on 2D is CPU only)".to_string(),
                rationale: "WGSL kernel declines LES and channel-flow outlet cases".to_string(),
                command: None,
            }],
        });
    }
    let mut conventions = outcome.conventions.clone();
    conventions.notes.push(format!("verification criterion: {}", verification.criterion));
    if let Some(win) = verification.averaging_window {
        conventions.notes.push(format!("force averaging window: steps {} to {}", win[0], win[1]));
    }
    let deliverables = evaluate_deliverables(
        &input.deliverables,
        input.objective.as_deref(),
        &outputs,
        &verification,
        &plots,
        &outcome.history,
    );
    let job_hash = crate::checks::sha256_hex(resolved_text.as_bytes());
    let provenance = Provenance {
        cli_version: env!("CARGO_PKG_VERSION").to_string(),
        schema_version: "1".to_string(),
        source_revision: crate::checks::source_revision(),
        case_hash: case_hash(&case),
        job_hash,
        analysis: input.analysis.clone(),
        backend_requested: budget.backend.label().to_string(),
        backend_used: outcome.backend.clone(),
        approval: approval.clone(),
        started_unix,
        finished_unix: now_unix(),
        elapsed_ms,
        peak_rss_bytes: peak_rss,
        duty_cycle: budget.duty(),
        unthrottled: budget.unthrottled,
        budget: budget_summary.clone(),
        history_file: "history.jsonl".to_string(),
        determinism: "pacing inserts idle time only; snapshots are byte-identical across duty cycles".to_string(),
        envelope: envelope.clone(),
    };
    let execution_outcome = match status {
        "ok" => "completed",
        other => other,
    }
    .to_string();
    let summary = RunSummary {
        job_id: run_id.clone(),
        case_id: case.id.clone(),
        status: status.to_string(),
        exit_code,
        backend: outcome.backend.clone(),
        dimension: match case.dimension {
            Dimension::D2 => 2,
            Dimension::D3 => 3,
        },
        grid: grid_for_summary(&case),
        steps_requested: steps,
        steps_completed: outcome.steps_completed,
        elapsed_ms,
        steps_per_sec,
        max_speed: outcome.max_speed,
        residual: outcome.residual,
        cd: outcome.cd,
        cl: outcome.cl,
        diverged: outcome.diverged,
        cancelled,
        output_dir: target_dir.display().to_string(),
        budget: budget_summary.clone(),
    };
    let doc = ResultDocument {
        summary,
        peak_rss_bytes: peak_rss,
        warnings: warnings.clone(),
        outputs,
        log_file: Some("logs/solver.log".to_string()),
        timed_out: timed_out_flag,
        job_file: Some(job_file.display().to_string()),
        started_unix,
        execution_outcome,
        verification,
        history_file: Some("history.jsonl".to_string()),
        conventions: Some(conventions),
        deliverables,
        diagnostics,
        provenance: Some(provenance),
        plots,
        objective: input.objective.clone(),
        envelope: envelope.clone(),
    };
    let result_text = serde_json::to_string_pretty(&doc)
        .map_err(|e| CliError::Other(format!("failed to serialize result.json: {e}")))?;
    atomic_write(
        &target_dir.join("result.json"),
        format!("{result_text}\n").as_bytes(),
    )?;
    write_manifest(
        &target_dir,
        &run_id,
        &case.id,
        status,
        started_unix,
        &budget_summary,
    )?;
    logger.log(format!(
        "finished status={status} steps={} elapsed_ms={elapsed_ms} backend={}",
        outcome.steps_completed, outcome.backend
    ));

    if args.json {
        let sat = doc.deliverables.iter().filter(|d| d.status == "satisfied").count();
        let not_sat = doc.deliverables.iter().filter(|d| d.status == "not_satisfied").count();
        let blocked = doc.deliverables.iter().filter(|d| d.status == "blocked").count();
        let stdout_summary = serde_json::json!({
            "job_id": doc.summary.job_id,
            "case_id": doc.summary.case_id,
            "status": doc.summary.status,
            "execution_outcome": doc.execution_outcome,
            "exit_code": doc.summary.exit_code,
            "backend": doc.summary.backend,
            "steps_requested": doc.summary.steps_requested,
            "steps_completed": doc.summary.steps_completed,
            "elapsed_ms": doc.summary.elapsed_ms,
            "steps_per_sec": doc.summary.steps_per_sec,
            "max_speed": doc.summary.max_speed,
            "residual": doc.summary.residual,
            "cd": doc.summary.cd,
            "cl": doc.summary.cl,
            "verification_verdict": doc.verification.verdict,
            "steady_or_oscillatory": doc.verification.steady_or_oscillatory,
            "diagnostics_count": doc.diagnostics.len(),
            "deliverables": {"satisfied": sat, "not_satisfied": not_sat, "blocked": blocked},
            "approved": doc.provenance.as_ref().and_then(|p| p.approval.as_ref()).is_some(),
            "output_dir": doc.summary.output_dir,
            "result_file": "result.json",
            "history_file": "history.jsonl",
            "timed_out": doc.timed_out,
        });
        println!("{}", compact_json(&stdout_summary)?);
    } else {
        match status {
            "ok" => println!(
                "Completed '{}' via {} in {} ms ({} steps, max_speed={:.4}, cd={:.4}, cl={:.4})",
                case.id,
                outcome.backend,
                elapsed_ms,
                outcome.steps_completed,
                outcome.max_speed,
                outcome.cd,
                outcome.cl
            ),
            "diverged" => println!(
                "Diverged '{}' via {} at step {} after {} ms (max_speed={:.4e})",
                case.id, outcome.backend, outcome.steps_completed, elapsed_ms, outcome.max_speed
            ),
            "cancelled" => {
                let why = if timed_out_flag { "timeout" } else { "signal" };
                println!(
                    "Cancelled '{}' via {} ({}) at step {} after {} ms",
                    case.id, outcome.backend, why, outcome.steps_completed, elapsed_ms
                )
            }
            _ => {}
        }
        println!("Outputs written to {}", target_dir.display());
    }
    Ok(exit_code)
}
