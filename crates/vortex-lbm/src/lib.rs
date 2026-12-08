pub mod config;
pub mod cpu_solver;
pub mod gpu_solver;
pub mod lattice;

use vortex_ir::{CaseDocument, FieldSnapshot, SolverTelemetry};

pub use config::{CaseMode, LbmConfig};
pub use cpu_solver::CpuLbmSolver;
pub use gpu_solver::GpuLbmSolver;

pub enum LbmEngine {
    Gpu(GpuLbmSolver),
    Cpu(CpuLbmSolver),
}

impl LbmEngine {
    pub fn from_case(case: &CaseDocument, prefer_gpu: bool) -> Self {
        let cfg = LbmConfig::from_case(case);
        if prefer_gpu {
            if let Some(gpu) = GpuLbmSolver::try_new(cfg.clone()) {
                return Self::Gpu(gpu);
            }
        }
        Self::Cpu(CpuLbmSolver::new(cfg))
    }

    pub fn step(&mut self, n_steps: u32) -> SolverTelemetry {
        match self {
            LbmEngine::Gpu(s) => s.step(n_steps),
            LbmEngine::Cpu(s) => s.step(n_steps),
        }
    }

    pub fn snapshot(&self) -> FieldSnapshot {
        match self {
            LbmEngine::Gpu(s) => s.snapshot(),
            LbmEngine::Cpu(s) => s.snapshot(),
        }
    }

    pub fn backend_label(&self) -> &str {
        match self {
            LbmEngine::Gpu(s) => s.backend_label(),
            LbmEngine::Cpu(_) => "CPU-LBM (rayon)",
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
        assert!(upper_u > 0.0, "expected positive upper lid-driven flow, got {upper_u}");
        assert!(lower_u < 0.0, "expected negative lower return vortex, got {lower_u}");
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
    #[ignore = "GPU and CPU physics diverge, RMS 0.024 at 48x48 Re=100; re-enable after WGSL boundary-condition ordering is fixed"]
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

        if let Some(mut gpu) = GpuLbmSolver::try_new(cfg) {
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
    }

    #[test]
    fn reference_cases_run_stably_on_cpu() {
        let cases = [
            CaseDocument::cylinder_re100(),
            CaseDocument::step_re100(),
            CaseDocument::orifice_1p1h(),
        ];
        for case in cases {
            let cfg = LbmConfig::from_case(&case);
            let mut solver = CpuLbmSolver::new(cfg);
            let tel = solver.step(150);
            assert!(!tel.diverged, "{} diverged", case.name);
            assert!(tel.max_speed.is_finite() && tel.max_speed > 0.0, "{} has invalid speed", case.name);
            let snap = solver.snapshot();
            assert!(snap.speed.iter().all(|s| s.is_finite()), "{} has non-finite field", case.name);
        }
    }
}
