pub mod boundary;
pub mod cad_import;
pub mod case;
pub mod field;
pub mod geometry;
pub mod grid;

pub use boundary::{BoundaryCondition, BoundaryKind};
pub use cad_import::{
    parse_dxf_str, parse_step_str, parse_stl_bytes, parse_svg_str, ImportedGeometry,
};
pub use case::{
    safe_case_token, CaseDocument, CheckOverrides, Dimension, DomainGrid, FluidParams, InletProfile,
    SolverBackend, ThermalParams, WallTreatment,
};
pub use field::{
    Colormap, FieldKind, FieldSnapshot, FieldSnapshot3D, SolverTelemetry, SurfaceField3D,
    SurfaceSample3D,
};
pub use geometry::{
    generate_naca4_points, GeometryEntity, GeometryKind, MeshFormat, Point2, Point3,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn case_document_json_roundtrip() {
        let cases = [
            CaseDocument::cylinder_re100(),
            CaseDocument::cavity_re400(),
            CaseDocument::supersonic_nozzle(),
        ];

        for case in cases {
            let json = serde_json::to_string_pretty(&case).expect("serialize case");
            let parsed: CaseDocument = serde_json::from_str(&json).expect("deserialize case");
            assert_eq!(case, parsed);
        }
    }

    #[test]
    fn naca4_generation_produces_closed_airfoil() {
        let pts = generate_naca4_points("0012", 1.0, 64);
        assert!(pts.len() >= 60);
        let first = pts.first().unwrap();
        let last = pts.last().unwrap();
        assert!((first.x - 1.0).abs() < 1e-6);
        assert!((last.x - 1.0).abs() < 1e-6);
    }

    #[test]
    fn field_default_colormaps_match_design_spec() {
        assert_eq!(FieldKind::VelocityMag.default_colormap(), Colormap::Jet);
        assert_eq!(FieldKind::Scalar.default_colormap(), Colormap::Jet);
        assert_eq!(FieldKind::Temperature.default_colormap(), Colormap::Inferno);
        assert_eq!(FieldKind::Mach.default_colormap(), Colormap::Inferno);
        assert_eq!(FieldKind::Vorticity.default_colormap(), Colormap::RdBu);
        assert_eq!(FieldKind::Pressure.default_colormap(), Colormap::RdBu);
    }

    #[test]
    fn preset_cell_counts_are_nonzero() {
        assert!(CaseDocument::cylinder_re100().grid.total_cells() > 0);
        assert!(CaseDocument::cavity_re400().grid.total_cells() > 0);
        assert!(CaseDocument::supersonic_nozzle().grid.total_cells() > 0);
    }
}
