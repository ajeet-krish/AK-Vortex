pub mod generator;
pub mod runner;
pub mod vtu;

pub use generator::{generate_openfoam_case, select_openfoam_solver, GeneratedCase};
pub use runner::{build_launch_command, parse_residual_log, ExecutionTarget, OpenFoamResidual};
pub use vtu::{export_vtk_structured_points, parse_vtk_structured_points};

#[cfg(test)]
mod tests {
    use super::*;
    use vortex_ir::{CaseDocument, FieldSnapshot};

    #[test]
    fn generates_incompressible_and_compressible_openfoam_cases() {
        let base = std::env::temp_dir().join("ak_vortex_of_test");
        let _ = std::fs::remove_dir_all(&base);

        let cyl = CaseDocument::cylinder_re100();
        let gen_cyl = generate_openfoam_case(&cyl, &base.join("cyl")).expect("cyl openfoam");
        assert_eq!(gen_cyl.solver_name, "pimpleFoam");
        assert!(base.join("cyl/0/U").exists());
        assert!(base.join("cyl/system/snappyHexMeshDict").exists());

        let noz = CaseDocument::supersonic_nozzle();
        let gen_noz = generate_openfoam_case(&noz, &base.join("noz")).expect("noz openfoam");
        assert_eq!(gen_noz.solver_name, "rhoPimpleFoam");
        assert!(base.join("noz/0/T").exists());

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn formats_docker_and_parses_residual_logs() {
        let cmd = build_launch_command(
            &ExecutionTarget::DockerOrbStack {
                image: "opencfd/openfoam-default:2406".into(),
            },
            std::path::Path::new("/tmp/case"),
            "pimpleFoam",
        );
        assert!(cmd.contains("docker run"));
        assert!(cmd.contains("pimpleFoam"));

        let log = "Time = 0.05\nsmoothSolver:  Solving for Ux, Initial residual = 0.25, Final residual = 1.5e-06, No Iterations 4\n";
        let res = parse_residual_log(log);
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].field, "Ux");
        assert!((res[0].final_residual - 1.5e-6).abs() < 1e-9);
    }

    #[test]
    fn vtk_structured_points_roundtrip() {
        let snap = FieldSnapshot {
            nx: 4,
            ny: 2,
            step: 10,
            u: vec![0.1; 8],
            v: vec![-0.02; 8],
            speed: vec![0.102; 8],
            rho: vec![1.0; 8],
            pressure: vec![0.005; 8],
            vorticity: vec![0.03; 8],
            solid: vec![0; 8],
        };
        let path = std::env::temp_dir().join("ak_vortex_vtk_test.vtk");
        export_vtk_structured_points(&snap, &path).expect("write vtk");
        let text = std::fs::read_to_string(&path).expect("read vtk");
        let parsed = parse_vtk_structured_points(&text).expect("parse vtk");
        assert_eq!(parsed.nx, 4);
        assert_eq!(parsed.ny, 2);
        assert!((parsed.u[0] - 0.1).abs() < 1e-5);
        assert!((parsed.pressure[0] - 0.005).abs() < 1e-5);
        let _ = std::fs::remove_file(&path);
    }
}
