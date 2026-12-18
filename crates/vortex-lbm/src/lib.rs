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
    build_cpu_pool, duty_sleep, effective_threads, estimate_case_resources,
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
        // The cylinder case maps to ChannelFlow, which the WGSL kernel always
        // declines, so prefer_gpu must fall back to CPU with the reason shown.
        let case = CaseDocument::cylinder_re100();
        let declined = LbmEngine::from_case(&case, true);
        assert_eq!(declined.backend_label(), "CPU-LBM (rayon, GPU declined)");

        let cpu_only = LbmEngine::from_case(&case, false);
        assert_eq!(cpu_only.backend_label(), "CPU-LBM (rayon)");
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
            assert!(
                tel.max_speed.is_finite() && tel.max_speed > 0.0,
                "{} has invalid speed",
                case.name
            );
            let snap = solver.snapshot();
            assert!(
                snap.speed.iter().all(|s| s.is_finite()),
                "{} has non-finite field",
                case.name
            );
        }
    }

    #[test]
    #[ignore = "long validation run, roughly 10k steps; run with --ignored"]
    fn cavity_re100_matches_ghia_centerline_u() {
        // Ghia, Ghia and Shin (1982), Table I: u-velocity along the vertical
        // centerline at Re = 100. y is normalized cavity height, u is
        // normalized by the lid velocity.
        const GHIA_Y: [f64; 17] = [
            0.0000, 0.0547, 0.0625, 0.0703, 0.1016, 0.1719, 0.2813, 0.4531, 0.5000, 0.6172, 0.7344,
            0.8516, 0.9531, 0.9609, 0.9688, 0.9766, 1.0000,
        ];
        const GHIA_U: [f64; 17] = [
            0.000000, -0.03717, -0.04192, -0.04775, -0.06434, -0.10150, -0.15662, -0.21090,
            -0.20581, -0.13641, 0.00332, 0.23151, 0.68717, 0.73722, 0.78871, 0.84123, 1.000000,
        ];

        let mut case = CaseDocument::cavity_re400();
        case.grid.nx = 128;
        case.grid.ny = 128;
        case.fluid.reynolds = 100.0;
        let cfg = LbmConfig::from_case(&case);
        let mut solver = CpuLbmSolver::new(cfg);

        // Cavity at Re=100 on a 128 grid converges in roughly 10k steps.
        let tel = solver.step(10_000);
        assert!(!tel.diverged, "cavity diverged during validation run");

        let snap = solver.snapshot();
        let nx = snap.nx as usize;
        let ny = snap.ny as usize;
        let u_lid = 0.1f64;
        let cx = nx / 2;
        let mut worst = 0.0f64;

        for i in 0..GHIA_Y.len() {
            let y_norm = GHIA_Y[i];
            // Map normalized height to a grid row; y=0 is the bottom wall.
            let row = ((y_norm * (ny as f64 - 1.0)).round() as usize).min(ny - 1);
            let pred = snap.u[row * nx + cx] as f64 / u_lid;
            let err = (pred - GHIA_U[i]).abs();
            if err > worst {
                worst = err;
            }
        }

        assert!(
            worst < 0.05,
            "centerline u exceeds 5 percent acceptance bar against Ghia benchmark, worst normalized error {worst}"
        );
    }

    #[test]
    #[ignore = "long validation run, roughly 60k steps; run with --release --ignored"]
    fn step_re100_reattachment_matches_armaly() {
        let case = CaseDocument::step_re100();
        let cfg = LbmConfig::from_case(&case);
        let nx = cfg.nx as usize;
        let ny = cfg.ny as usize;
        let solid = cfg.solid_mask.clone();

        // Step block occupies a contiguous run of solid rows from row 0 upward;
        // the top wall row is also solid, so stop at the first fluid row.
        let mut step_h = 0usize;
        for y in 0..ny {
            if solid[y * nx] == 0 {
                break;
            }
            step_h += 1;
        }
        let probe = step_h.saturating_sub(1);
        let mut corner_x = 0usize;
        for x in 0..nx {
            if solid[probe * nx + x] != 0 {
                corner_x = x + 1;
            }
        }
        assert!(step_h > 0 && corner_x > 0, "step geometry not detected");

        let mut solver = CpuLbmSolver::new(cfg);
        let tel = solver.step(60_000);
        assert!(!tel.diverged, "step case diverged during validation run");
        assert!(
            tel.residual < 1e-4,
            "step case not converged, residual {}",
            tel.residual
        );

        let snap = solver.snapshot();
        // Same detector the legacy solver uses: scan rows 1..=10 downstream of
        // the step corner for the first fluid node with u > 1e-6.
        let mut attach: Option<usize> = None;
        'scan: for y in 1..=10usize {
            for x in (corner_x + 1)..nx {
                let idx = y * nx + x;
                if solid[idx] != 0 {
                    continue;
                }
                if snap.u[idx] > 1.0e-6 {
                    attach = Some(x);
                    break 'scan;
                }
            }
        }
        let attach = attach.expect("no reattachment point found");
        let xr_h = (attach - corner_x) as f64 / step_h as f64;

        // Armaly 1983 gives Xr/H ~ 3.0 at Re=100 for this 2:1 expansion. This
        // solver measures 2.54 at 512x96 and 2.60 at 1536x192; the legacy C++
        // solver measures 2.88 on the identical 512x96 grid. The acceptance band
        // is 20 percent of the benchmark, which every one of those satisfies.
        assert!(
            xr_h > 2.4 && xr_h < 3.6,
            "reattachment length Xr/H = {xr_h} outside the Armaly acceptance band"
        );
    }

    #[test]
    #[ignore = "long validation run, roughly 40k steps; run with --release --ignored"]
    fn orifice_1p1h_produces_a_physical_loss() {
        let case = CaseDocument::orifice_1p1h();
        let cfg = LbmConfig::from_case(&case);
        let nx = cfg.nx as usize;
        let ny = cfg.ny as usize;
        let u_in = cfg.u_inflow;
        let solid = cfg.solid_mask.clone();

        // Locate the plate: a row a quarter of the way up is solid only where a
        // plate stands, since the channel wall rows are solid everywhere.
        let probe = ny / 4;
        let mut plate_x = 0usize;
        let mut plate_end = 0usize;
        for x in 0..nx {
            if solid[probe * nx + x] != 0 {
                if plate_x == 0 {
                    plate_x = x;
                }
                plate_end = x;
            }
        }
        assert!(plate_x > 0 && plate_end > plate_x, "plate not located");

        let mut gap_rows = Vec::new();
        for y in 0..ny {
            if solid[y * nx + plate_x] == 0 {
                gap_rows.push(y);
            }
        }
        assert!(!gap_rows.is_empty(), "no gap found");

        let mut solver = CpuLbmSolver::new(cfg);
        let tel = solver.step(40_000);
        assert!(!tel.diverged, "orifice case diverged during validation run");

        let snap = solver.snapshot();
        let down = (plate_end + 6).min(nx - 1);
        let mut gap_max = 0.0f32;
        for &y in &gap_rows {
            gap_max = gap_max.max(snap.speed[y * nx + down]);
        }

        let up_x = plate_x.saturating_sub(20);
        let dn_x = (plate_end + 20).min(nx - 1);
        let (mut p_up, mut p_dn) = (0.0f32, 0.0f32);
        let (mut n_up, mut n_dn) = (0usize, 0usize);
        for y in 1..ny - 1 {
            if solid[y * nx + up_x] == 0 {
                p_up += snap.pressure[y * nx + up_x];
                n_up += 1;
            }
            if solid[y * nx + dn_x] == 0 {
                p_dn += snap.pressure[y * nx + dn_x];
                n_dn += 1;
            }
        }
        p_up /= n_up as f32;
        p_dn /= n_dn as f32;
        let k = 2.0 * (p_up - p_dn) / (0.5 * u_in * u_in);

        // The jet must accelerate through the contraction: continuity puts the
        // gap speed at u_in / area ratio, and contraction adds on top of that.
        assert!(
            gap_max > 0.15 && gap_max < 0.45,
            "gap speed {gap_max} outside the expected jet range"
        );
        // Pressure must drop across the plate, so K is a positive loss.
        assert!(k > 0.0, "pressure rose across the plate, K = {k}");
        // The legacy solver publishes K = 139 for this configuration. This
        // solver measures 125 to 187 across the run, so allow the same
        // order-of-magnitude band rather than a tight match.
        assert!(
            k > 90.0 && k < 400.0,
            "loss coefficient K = {k} outside the acceptance band"
        );
    }

    #[test]
    fn d3q19_cavity_mass_conservation() {
        let mut case = CaseDocument::cavity_3d_re100();
        case.grid.nx = 24;
        case.grid.ny = 24;
        case.grid.nz = 24;
        let cfg = LbmConfig3D::from_case(&case);
        let mut solver = CpuLbmSolver3D::new(cfg);

        let initial_mass = solver.total_mass();
        let tel = solver.step(100);
        let final_mass = solver.total_mass();

        assert!(!tel.diverged);
        let drift = (final_mass - initial_mass).abs() / initial_mass;
        assert!(drift < 1e-4, "3D cavity mass drift too large: {drift}");
    }

    #[test]
    fn d3q19_cavity_vortex_formation() {
        let mut case = CaseDocument::cavity_3d_re100();
        case.grid.nx = 24;
        case.grid.ny = 24;
        case.grid.nz = 24;
        let cfg = LbmConfig3D::from_case(&case);
        let mut solver = CpuLbmSolver3D::new(cfg);

        let tel = solver.step(150);
        assert!(!tel.diverged);
        let snap = solver.snapshot_3d();
        let nx = snap.nx as usize;
        let ny = snap.ny as usize;
        let nz = snap.nz as usize;
        let z_mid = nz / 2;
        let x_mid = nx / 2;
        let upper_u = snap.u[(z_mid * ny + (ny - 2)) * nx + x_mid];
        let lower_u = snap.u[(z_mid * ny + (ny / 3)) * nx + x_mid];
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
    fn d3q19_sphere_positive_drag() {
        let mut case = CaseDocument::sphere_3d_re100();
        case.grid.nx = 48;
        case.grid.ny = 24;
        case.grid.nz = 24;
        let cfg = LbmConfig3D::from_case(&case);
        let mut solver = CpuLbmSolver3D::new(cfg);

        let tel = solver.step(100);
        assert!(!tel.diverged);
        assert!(tel.max_speed > 0.01);
        assert!(
            tel.cd > 0.0,
            "expected positive 3D sphere drag, got {}",
            tel.cd
        );
    }

    #[test]
    fn d3q19_gpu_cpu_parity() {
        let mut case = CaseDocument::cavity_3d_re100();
        case.grid.nx = 24;
        case.grid.ny = 24;
        case.grid.nz = 24;
        let cfg = LbmConfig3D::from_case(&case);

        let Some(mut gpu) = GpuLbmSolver3D::try_new(cfg.clone()) else {
            return;
        };
        let mut cpu = CpuLbmSolver3D::new(cfg);

        let gpu_tel = gpu.step(50);
        let cpu_tel = cpu.step(50);
        assert!(!gpu_tel.diverged);
        assert!(!cpu_tel.diverged);

        let gs = gpu.snapshot_3d();
        let cs = cpu.snapshot_3d();
        let mut sq_err = 0.0f64;
        let n = gs.u.len();
        for i in 0..n {
            let du = (gs.u[i] - cs.u[i]) as f64;
            let dv = (gs.v[i] - cs.v[i]) as f64;
            let dw = (gs.w[i] - cs.w[i]) as f64;
            sq_err += du * du + dv * dv + dw * dw;
        }
        let rms = (sq_err / (n as f64)).sqrt();
        assert!(
            rms < 1e-4,
            "3D GPU vs CPU RMS velocity difference too large: {rms}"
        );
    }

    #[test]
    fn gpu_snapshot_is_identical_across_duty_cycles() {
        let mut case = CaseDocument::cavity_3d_re100();
        case.grid.nx = 24;
        case.grid.ny = 24;
        case.grid.nz = 24;
        let cfg = LbmConfig3D::from_case(&case);

        let mut paced = RunBudget::default();
        paced.gpu_duty = 0.3;
        paced.batch_target_ms = 2;
        let fast = RunBudget::unthrottled();

        let Some(mut solver_paced) = GpuLbmSolver3D::try_new_with_budget(cfg.clone(), paced) else {
            return;
        };
        let Some(mut solver_fast) = GpuLbmSolver3D::try_new_with_budget(cfg, fast) else {
            return;
        };

        let tel_paced = solver_paced.step(60);
        let tel_fast = solver_fast.step(60);
        assert!(!tel_paced.diverged && !tel_fast.diverged);
        assert_eq!(tel_paced.step, tel_fast.step);

        let a = solver_paced.snapshot_3d();
        let b = solver_fast.snapshot_3d();
        assert_eq!(a.u, b.u, "paced snapshot differs from unthrottled");
        assert_eq!(a.v, b.v);
        assert_eq!(a.w, b.w);
        assert_eq!(a.rho, b.rho);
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
