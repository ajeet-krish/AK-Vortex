pub mod hllc;
pub mod solver;

pub use solver::{CompressibleBc, CompressibleConfig3D, CompressibleSolver3D};

#[cfg(test)]
mod tests {
    use super::*;
    use vortex_ir::{CaseDocument, Dimension, GeometryEntity, GeometryKind, Point3, SolverBackend};

    #[test]
    fn hllc_uniform_state_preserves_freestream() {
        let mut case = CaseDocument::sphere_3d_re100();
        case.geometry.clear();
        case.backend = SolverBackend::CompressibleFvm;
        case.grid.nx = 16;
        case.grid.ny = 8;
        case.grid.nz = 8;
        case.fluid.mach = 2.5;

        let cfg = CompressibleConfig3D::from_case(&case);
        let mut solver = CompressibleSolver3D::new(cfg);
        let tel = solver.step(20);
        assert!(!tel.diverged);
        assert!((tel.max_speed - 2.5).abs() < 1e-5);
        assert!(tel.residual < 1e-6);
    }

    #[test]
    fn sod_shock_tube_matches_exact_riemann() {
        let cfg = CompressibleConfig3D {
            nx: 128,
            ny: 4,
            nz: 4,
            lx: 1.0,
            ly: 0.1,
            lz: 0.1,
            mach: 1.0,
            gamma: 1.4,
            cfl: 0.4,
            bc: CompressibleBc::ShockTube,
            solid_mask: vec![0; 128 * 4 * 4],
            ref_area_phys: 0.01,
        };
        let mut solver = CompressibleSolver3D::new(cfg);
        solver.init_sod_shock_tube();

        while solver.time < 0.20 && !solver.diverged {
            let dt = solver.compute_dt().min((0.20 - solver.time) as f32 + 1e-6);
            solver.step_dt(dt);
        }
        assert!(!solver.diverged);

        let snap = solver.snapshot_3d();
        // Sample star region around x = 0.60 (between contact ~0.685 and rarefaction tail ~0.50)
        let nx = snap.nx as usize;
        let ny = snap.ny as usize;
        let nz = snap.nz as usize;
        let ix = (0.60 * nx as f32) as usize;
        let idx = ((nz / 2) * ny + (ny / 2)) * nx + ix;
        let p_star = snap.pressure[idx];
        let u_star = snap.u[idx];

        let p_err = (p_star - 0.30313).abs() / 0.30313;
        let u_err = (u_star - 0.92745).abs() / 0.92745;
        assert!(p_err < 0.05, "Sod p_star={p_star} (err={p_err})");
        assert!(u_err < 0.08, "Sod u_star={u_star} (err={u_err})");
    }

    #[test]
    fn supersonic_bluff_body_bow_shock_forms() {
        let mut case = CaseDocument::sphere_3d_re100();
        case.dimension = Dimension::D3;
        case.backend = SolverBackend::CompressibleFvm;
        case.grid.nx = 48;
        case.grid.ny = 24;
        case.grid.nz = 24;
        case.fluid.mach = 2.0;
        case.geometry = vec![GeometryEntity {
            id: "sphere".to_string(),
            name: "Sphere".to_string(),
            visible: true,
            kind: GeometryKind::Sphere {
                center: Point3::new(0.6, 0.5, 0.5),
                radius: 0.14,
            },
        }];

        let cfg = CompressibleConfig3D::from_case(&case);
        let mut solver = CompressibleSolver3D::new(cfg);
        let tel = solver.step(120);
        assert!(!tel.diverged);
        assert!(tel.cd > 0.4, "expected positive wave drag, got {}", tel.cd);

        let snap = solver.snapshot_3d();
        let p_inf = 1.0 / 1.4;
        let p_max = snap.pressure.iter().copied().fold(0.0f32, f32::max);
        let p_ratio = p_max / p_inf;
        assert!(p_ratio > 3.0, "expected strong bow shock p_max/p_inf > 3.0, got {p_ratio}");
    }
}
