pub mod adapter;
pub mod budget;
pub mod cht;
pub mod config;
pub mod config3d;
pub mod cpu_solver;
pub mod cpu_solver_3d;
pub mod gpu_solver;
pub mod gpu_solver_3d;
pub mod lattice;
pub mod lattice3d;
pub mod lock;
pub mod steady;
pub mod surface3d;
pub mod voxelizer;

use vortex_ir::{CaseDocument, FieldSnapshot, FieldSnapshot3D, SolverTelemetry};

pub use adapter::{probe_adapter, AdapterProbe};
pub use budget::{
    build_cpu_pool, duty_sleep, effective_threads, ensure_safe_global_thread_pool,
    estimate_case_resources, safe_default_threads,
    resolve_estimate_backend, BudgetSummary, PacingState, ProgressCallback, RunBackend, RunBudget,
    RunSummary,
};
pub use config::{CaseMode, LbmConfig};
pub use config3d::{CaseMode3D, LbmConfig3D};
pub use cpu_solver::CpuLbmSolver;
pub use cpu_solver_3d::CpuLbmSolver3D;
pub use gpu_solver::GpuLbmSolver;
pub use gpu_solver_3d::GpuLbmSolver3D;
pub use lock::{GpuLock, LockError};
pub use surface3d::extract_surface_3d;

fn default_budget() -> RunBudget {
    RunBudget::from_env().unwrap_or_else(|e| {
        eprintln!("vortex-lbm: ignoring invalid budget configuration: {e}");
        RunBudget::default()
    })
}

pub enum LbmEngine3D {
    Gpu(GpuLbmSolver3D),
    Cpu {
        solver: CpuLbmSolver3D,
        gpu_declined: bool,
    },
}

impl LbmEngine3D {
    /// Build a 3D engine with the default (environment-resolved) budget.
    pub fn from_case(case: &CaseDocument, prefer_gpu: bool) -> Self {
        Self::from_case_with_budget(case, prefer_gpu, default_budget())
    }

    /// Build a 3D engine with an explicit budget. The budget's cancel token is
    /// shared with the solver, so a caller can cancel from a signal handler.
    pub fn from_case_with_budget(case: &CaseDocument, prefer_gpu: bool, budget: RunBudget) -> Self {
        let cfg = LbmConfig3D::from_case(case);
        if prefer_gpu {
            if let Some(gpu) = GpuLbmSolver3D::try_new_with_budget(cfg.clone(), budget.clone()) {
                return Self::Gpu(gpu);
            }
            return Self::Cpu {
                solver: CpuLbmSolver3D::new_with_cancel(cfg, budget.cancel.clone()),
                gpu_declined: true,
            };
        }
        Self::Cpu {
            solver: CpuLbmSolver3D::new_with_cancel(cfg, budget.cancel.clone()),
            gpu_declined: false,
        }
    }

    pub fn step(&mut self, n_steps: u32) -> SolverTelemetry {
        match self {
            LbmEngine3D::Gpu(s) => s.step(n_steps),
            LbmEngine3D::Cpu { solver, .. } => solver.step(n_steps),
        }
    }

    pub fn snapshot_3d(&self) -> FieldSnapshot3D {
        match self {
            LbmEngine3D::Gpu(s) => s.snapshot_3d(),
            LbmEngine3D::Cpu { solver, .. } => solver.snapshot_3d(),
        }
    }

    pub fn snapshot_temperature(&mut self) -> Option<Vec<f32>> {
        match self {
            LbmEngine3D::Gpu(s) => s.read_temperature(),
            LbmEngine3D::Cpu { .. } => None,
        }
    }

    pub fn config(&self) -> &LbmConfig3D {
        match self {
            LbmEngine3D::Gpu(s) => &s.config,
            LbmEngine3D::Cpu { solver, .. } => &solver.config,
        }
    }

    pub fn backend_label(&self) -> &str {
        match self {
            LbmEngine3D::Gpu(s) => s.backend_label(),
            LbmEngine3D::Cpu {
                gpu_declined: false,
                ..
            } => "CPU-LBM-3D (rayon)",
            LbmEngine3D::Cpu {
                gpu_declined: true, ..
            } => "CPU-LBM-3D (rayon, GPU declined)",
        }
    }

    pub fn total_mass(&self) -> f64 {
        match self {
            LbmEngine3D::Gpu(s) => s.total_mass(),
            LbmEngine3D::Cpu { solver, .. } => solver.total_mass(),
        }
    }

    pub fn request_cancel(&self) {
        match self {
            LbmEngine3D::Gpu(s) => s.request_cancel(),
            LbmEngine3D::Cpu { solver, .. } => solver.request_cancel(),
        }
    }

    pub fn clear_cancel(&self) {
        match self {
            LbmEngine3D::Gpu(s) => s.clear_cancel(),
            LbmEngine3D::Cpu { solver, .. } => solver.clear_cancel(),
        }
    }

    pub fn cancelled(&self) -> bool {
        match self {
            LbmEngine3D::Gpu(s) => s.cancelled(),
            LbmEngine3D::Cpu { solver, .. } => solver.cancelled(),
        }
    }

    /// Progress callback for GPU batching (ignored by the CPU solver).
    pub fn set_progress(&mut self, callback: ProgressCallback) {
        if let LbmEngine3D::Gpu(s) = self {
            s.set_progress(callback);
        }
    }
}

pub enum LbmEngine {
    Gpu(GpuLbmSolver),
    Cpu {
        solver: CpuLbmSolver,
        /// Set when the caller asked for GPU and the kernel declined.
        gpu_declined: bool,
    },
}

impl LbmEngine {
    /// Build a 2D engine with the default (environment-resolved) budget.
    pub fn from_case(case: &CaseDocument, prefer_gpu: bool) -> Self {
        Self::from_case_with_budget(case, prefer_gpu, default_budget())
    }

    /// Build a 2D engine with an explicit budget. The budget's cancel token is
    /// shared with the solver.
    pub fn from_case_with_budget(case: &CaseDocument, prefer_gpu: bool, budget: RunBudget) -> Self {
        let cfg = LbmConfig::from_case(case);
        if prefer_gpu {
            if let Some(gpu) = GpuLbmSolver::try_new_with_budget(cfg.clone(), budget.clone()) {
                return Self::Gpu(gpu);
            }
            return Self::Cpu {
                solver: CpuLbmSolver::new_with_cancel(cfg, budget.cancel.clone()),
                gpu_declined: true,
            };
        }
        Self::Cpu {
            solver: CpuLbmSolver::new_with_cancel(cfg, budget.cancel.clone()),
            gpu_declined: false,
        }
    }

    pub fn step(&mut self, n_steps: u32) -> SolverTelemetry {
        match self {
            LbmEngine::Gpu(s) => s.step(n_steps),
            LbmEngine::Cpu { solver, .. } => solver.step(n_steps),
        }
    }

    pub fn snapshot(&self) -> FieldSnapshot {
        match self {
            LbmEngine::Gpu(s) => s.snapshot(),
            LbmEngine::Cpu { solver, .. } => solver.snapshot(),
        }
    }

    pub fn config(&self) -> &LbmConfig {
        match self {
            LbmEngine::Gpu(s) => &s.config,
            LbmEngine::Cpu { solver, .. } => &solver.config,
        }
    }

    pub fn backend_label(&self) -> &str {
        match self {
            LbmEngine::Gpu(s) => s.backend_label(),
            LbmEngine::Cpu {
                gpu_declined: false,
                ..
            } => "CPU-LBM (rayon)",
            LbmEngine::Cpu {
                gpu_declined: true, ..
            } => "CPU-LBM (rayon, GPU declined)",
        }
    }

    pub fn total_mass(&self) -> f64 {
        match self {
            LbmEngine::Gpu(s) => s.total_mass(),
            LbmEngine::Cpu { solver, .. } => solver.total_mass(),
        }
    }

    pub fn request_cancel(&self) {
        match self {
            LbmEngine::Gpu(s) => s.request_cancel(),
            LbmEngine::Cpu { solver, .. } => solver.request_cancel(),
        }
    }

    pub fn clear_cancel(&self) {
        match self {
            LbmEngine::Gpu(s) => s.clear_cancel(),
            LbmEngine::Cpu { solver, .. } => solver.clear_cancel(),
        }
    }

    pub fn cancelled(&self) -> bool {
        match self {
            LbmEngine::Gpu(s) => s.cancelled(),
            LbmEngine::Cpu { solver, .. } => solver.cancelled(),
        }
    }

    /// Progress callback for GPU batching (ignored by the CPU solver).
    pub fn set_progress(&mut self, callback: ProgressCallback) {
        if let LbmEngine::Gpu(s) = self {
            s.set_progress(callback);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cavity_mass_conservation() {
        let mut case = CaseDocument::cavity_re400();
        case.grid.nx = 48;
        case.grid.ny = 48;
        case.fluid.reynolds = 100.0;
        let cfg = LbmConfig::from_case(&case);
        let mut solver = CpuLbmSolver::new(cfg);

        let initial_mass = solver.total_mass();
        let tel = solver.step(200);
        let final_mass = solver.total_mass();

        assert!(!tel.diverged);
        let drift = (final_mass - initial_mass).abs() / initial_mass;
        assert!(drift < 1e-2, "mass drift too large: {drift}");
    }

    #[test]
    fn cavity_re100_vortex_formation() {
        let mut case = CaseDocument::cavity_re400();
        case.grid.nx = 64;
        case.grid.ny = 64;
        case.fluid.reynolds = 100.0;
        let cfg = LbmConfig::from_case(&case);
        let mut solver = CpuLbmSolver::new(cfg);

        let tel = solver.step(300);
        assert!(!tel.diverged);
        let snap = solver.snapshot();
        let nx = snap.nx as usize;
        let ny = snap.ny as usize;
        let upper_u = snap.u[(ny - 3) * nx + nx / 2];
        let lower_u = snap.u[(ny / 3) * nx + nx / 2];
        assert!(
            upper_u > 0.0,
            "expected positive upper lid-driven flow, got {upper_u}"
        );
        assert!(
            lower_u < 0.0,
            "expected negative lower return vortex, got {lower_u}"
        );
    }

    #[test]
    fn cylinder_re100_positive_drag() {
        let mut case = CaseDocument::cylinder_re100();
        case.grid.nx = 128;
        case.grid.ny = 64;
        let cfg = LbmConfig::from_case(&case);
        let mut solver = CpuLbmSolver::new(cfg);

        let tel = solver.step(150);
        assert!(!tel.diverged);
        assert!(tel.max_speed > 0.01);
        assert!(tel.cd > 0.0, "expected positive drag, got {}", tel.cd);
    }

    #[test]
    fn gpu_wgsl_shader_initializes_and_steps() {
        let mut case = CaseDocument::cavity_re400();
        case.grid.nx = 64;
        case.grid.ny = 64;
        let cfg = LbmConfig::from_case(&case);
        if let Some(mut gpu) = GpuLbmSolver::try_new(cfg) {
            let tel = gpu.step(20);
            assert!(!tel.diverged);
            assert!(tel.max_speed > 0.0);
        }
    }

    #[test]
    fn gpu_decline_is_surfaced_in_backend_label() {
        // ChannelFlow maps to the CPU solver because the WGSL channel outlet
        // does not yet match the CPU formulation; prefer_gpu falls back with
        // the reason surfaced in the label.
        let case = CaseDocument::cylinder_re100();
        let declined = LbmEngine::from_case(&case, true);
        assert_eq!(declined.backend_label(), "CPU-LBM (rayon, GPU declined)");
        let cpu_only = LbmEngine::from_case(&case, false);
        assert_eq!(cpu_only.backend_label(), "CPU-LBM (rayon)");
        // An LES config is declined too, independent of channel mode.
        let mut les_case = CaseDocument::cavity_re400();
        les_case.fluid.reynolds = 5000.0;
        assert!(LbmConfig::from_case(&les_case).use_les);
        assert_eq!(
            LbmEngine::from_case(&les_case, true).backend_label(),
            "CPU-LBM (rayon, GPU declined)"
        );
    }

    #[test]
    fn gpu_cpu_parity_for_laminar_cavity() {
        let mut case = CaseDocument::cavity_re400();
        case.grid.nx = 48;
        case.grid.ny = 48;
        case.fluid.reynolds = 100.0;
        let cfg = LbmConfig::from_case(&case);
        if cfg.use_les {
            return;
        }

        let mut cpu = CpuLbmSolver::new(cfg.clone());
        let cpu_tel = cpu.step(120);
        let cpu_snap = cpu.snapshot();

        let mut gpu = GpuLbmSolver::try_new(cfg).expect("2D GPU parity gate enabled");
        let gpu_tel = gpu.step(120);
        let gpu_snap = gpu.snapshot();
        assert!(!cpu_tel.diverged && !gpu_tel.diverged);
        let n = (cpu_snap.nx * cpu_snap.ny) as usize;
        let mut sq_diff = 0.0f64;
        for i in 0..n {
            let d = cpu_snap.speed[i] - gpu_snap.speed[i];
            sq_diff += (d * d) as f64;
        }
        let rms = (sq_diff / n as f64).sqrt();
        assert!(rms < 0.01, "GPU and CPU speed fields diverge, RMS={rms}");
    }

    #[test]
    fn cancel_flag_stops_cpu_and_gpu_before_first_pass() {
        let mut case = CaseDocument::cavity_3d_re100();
        case.grid.nx = 24;
        case.grid.ny = 24;
        case.grid.nz = 24;
        let cfg = LbmConfig3D::from_case(&case);

        let budget = RunBudget::unthrottled();
        budget
            .cancel
            .store(true, std::sync::atomic::Ordering::Relaxed);
        let mut cpu = CpuLbmSolver3D::new_with_cancel(cfg.clone(), budget.cancel.clone());
        let tel = cpu.step(100);
        assert_eq!(tel.step, 0, "CPU solver ignored pre-set cancel");

        if let Some(mut gpu) = GpuLbmSolver3D::try_new_with_budget(cfg, budget) {
            let tel = gpu.step(100);
            assert_eq!(tel.step, 0, "GPU solver ignored pre-set cancel");
        }
    }
}
pub mod thermal;
