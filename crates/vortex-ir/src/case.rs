use serde::{Deserialize, Serialize};

use crate::boundary::{BoundaryCondition, BoundaryKind};
use crate::geometry::{GeometryEntity, GeometryKind, Point2, Point3};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Dimension {
    D2,
    D3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SolverBackend {
    GpuLbm,
    CompressibleFvm,
    OpenFoam,
    PinnSurrogate,
}

impl SolverBackend {
    pub fn label(&self) -> &'static str {
        match self {
            SolverBackend::GpuLbm => "GPU-LBM",
            SolverBackend::CompressibleFvm => "Compressible-FVM",
            SolverBackend::OpenFoam => "OpenFOAM",
            SolverBackend::PinnSurrogate => "PINN",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WallTreatment {
    FreeSlip,
    NoSlip,
}

impl Default for WallTreatment {
    fn default() -> Self {
        WallTreatment::FreeSlip
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InletProfile {
    Uniform,
    Parabolic,
}

impl Default for InletProfile {
    fn default() -> Self {
        InletProfile::Uniform
    }
}

/// Sanitize an identifier so it can be used as a single path segment.
///
/// Every character outside ASCII alphanumeric, `-` and `_` becomes `_`,
/// leading and trailing underscores are trimmed, and an identifier that
/// leaves nothing usable falls back to `case`. A case id therefore cannot
/// escape the directory it is written into.
pub fn safe_case_token(id: &str) -> String {
    let token: String = id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = token.trim_matches('_');
    if trimmed.is_empty() {
        "case".to_string()
    } else {
        trimmed.to_string()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FluidParams {
    pub reynolds: f64,
    pub mach: f64,
    pub gamma: f64,
    pub t_ref: f64,
    pub u_inflow: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DomainGrid {
    pub nx: u32,
    pub ny: u32,
    pub nz: u32,
    pub lx: f64,
    pub ly: f64,
    pub lz: f64,
}

impl DomainGrid {
    pub fn total_cells(&self) -> u64 {
        (self.nx as u64) * (self.ny as u64) * (self.nz.max(1) as u64)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThermalParams {
    /// Ambient air temperature in kelvin.
    pub ambient_temp: f64,
    /// Fixed wall temperature in kelvin.
    pub wall_temp: f64,
    /// Thermal expansion coefficient (1/K) for the Boussinesq buoyancy term.
    pub beta: f64,
    /// Physical gravity vector in m/s^2.
    pub gravity: [f64; 3],
    /// Molecular Prandtl number.
    pub prandtl: f64,
    /// Reference temperature difference used to scale dimensionless theta = (T - T_amb) / delta_t_ref.
    pub delta_t_ref: f64,
    /// Physical characteristic velocity used to set the lattice time step.
    pub u_phys: f64,
    /// Use axisymmetric (r,z) cylindrical source terms in 2D.
    #[serde(default)]
    pub axisymmetric: bool,
    /// Open (ambient pressure / temperature) outer boundaries.
    #[serde(default)]
    pub open_boundaries: bool,
    /// Inlet temperature in kelvin for forced convection.
    #[serde(default)]
    pub inlet_temp: Option<f64>,
    /// Optional wall boundary mode: "fixed" (default) or "adiabatic".
    #[serde(default)]
    pub wall_bc: Option<String>,
    /// Optional 3D side boundary mode: true = open far-field, false = free-slip walls.
    #[serde(default)]
    pub flow_open_sides: Option<bool>,
    /// Optional solid-interior cap radius in metres for 3D external assemblies:
    /// all cells within this radius of the first mesh origin, across the STL z extent,
    /// are forced solid so no fluid can circulate inside a hollow housing.
    #[serde(default)]
    pub cap_solid_radius_m: Option<f64>,
}

/// Optional per-case overrides for verification tolerance defaults.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct CheckOverrides {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub residual_tol: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mass_drift_tol: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub force_drift_tol: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub force_window_fraction: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub oscillatory_amplitude_ratio: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_force_samples: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CaseDocument {
    pub id: String,
    pub name: String,
    pub dimension: Dimension,
    pub backend: SolverBackend,
    pub grid: DomainGrid,
    pub fluid: FluidParams,
    pub geometry: Vec<GeometryEntity>,
    pub boundaries: Vec<BoundaryCondition>,
    #[serde(default)]
    pub wall_treatment: WallTreatment,
    #[serde(default)]
    pub inlet_profile: InletProfile,
    /// Physical length used as the Reynolds reference (hydraulic diameter or
    /// channel height). `None` derives it from the obstacle geometry as before.
    #[serde(default)]
    pub ref_length: Option<f64>,
    /// Internal confined flow: velocity inlet with free pressure and pressure outlet.
    #[serde(default)]
    pub internal_flow: bool,
    /// Initialize the flow field at rest instead of a uniform free stream.
    #[serde(default)]
    pub initial_rest: bool,
    /// Optional lower bound on the lattice relaxation time tau (default 0.515).
    #[serde(default)]
    pub min_tau: Option<f32>,
    /// Optional upper bound on the collision relaxation rate omega (default 1.98).
    #[serde(default)]
    pub omega_max: Option<f32>,
    /// Use two-relaxation-time collision instead of the regularized BGK operator.
    #[serde(default)]
    pub trt: bool,
    /// Disable Smagorinsky LES even when tau is below 0.55 (fixed molecular viscosity).
    #[serde(default)]
    pub disable_les: bool,
    /// Quarter-sector mirror symmetry: mirror on low y and low z, walls on high sides.
    #[serde(default)]
    pub quarter_symmetry: bool,
    /// Optional passive-scalar temperature and Boussinesq buoyancy physics.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thermal: Option<ThermalParams>,
    /// Optional plain-language objective for the run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub objective: Option<String>,
    /// Optional deliverables requested for the run (default set when empty).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deliverables: Vec<String>,
    /// Optional verification tolerance overrides.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checks: Option<CheckOverrides>,
    /// Opt in to running outside the declared validated envelope; recorded in the result.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub allow_outside_envelope: bool,
}

impl CaseDocument {
    pub fn cylinder_re100() -> Self {
        Self {
            id: "case-cylinder-re100".to_string(),
            name: "Cylinder Re=100".to_string(),
            dimension: Dimension::D2,
            backend: SolverBackend::GpuLbm,
            grid: DomainGrid {
                nx: 256,
                ny: 100,
                nz: 1,
                lx: 2.5,
                ly: 1.0,
                lz: 0.0,
            },
            fluid: FluidParams {
                reynolds: 100.0,
                mach: 0.08,
                gamma: 1.4,
                t_ref: 300.0,
                u_inflow: 0.08,
            },
            geometry: vec![GeometryEntity {
                id: "geo-cyl-1".to_string(),
                name: "Circular Cylinder".to_string(),
                visible: true,
                kind: GeometryKind::Circle {
                    center: Point2::new(0.625, 0.5),
                    radius: 0.08,
                },
            }],
            boundaries: vec![
                BoundaryCondition {
                    id: "bc-inlet".to_string(),
                    name: "West Inlet".to_string(),
                    target_patch: "west".to_string(),
                    kind: BoundaryKind::VelocityInlet {
                        velocity: [0.08, 0.0, 0.0],
                    },
                },
                BoundaryCondition {
                    id: "bc-outlet".to_string(),
                    name: "East Outlet".to_string(),
                    target_patch: "east".to_string(),
                    kind: BoundaryKind::PressureOutlet { p_gauge: 0.0 },
                },
                BoundaryCondition {
                    id: "bc-walls".to_string(),
                    name: "Top/Bottom Slip".to_string(),
                    target_patch: "north_south".to_string(),
                    kind: BoundaryKind::SlipWall,
                },
                BoundaryCondition {
                    id: "bc-cyl".to_string(),
                    name: "Cylinder Surface".to_string(),
                    target_patch: "geo-cyl-1".to_string(),
                    kind: BoundaryKind::NoSlipWall,
                },
            ],
            wall_treatment: WallTreatment::FreeSlip,
            inlet_profile: InletProfile::Uniform,
            ref_length: None,
            internal_flow: false,
            initial_rest: false,
            min_tau: None,
            omega_max: None,
            trt: false,
            disable_les: false,
            quarter_symmetry: false,
            thermal: None,
            objective: None,
            deliverables: Vec::new(),
            checks: None,
            allow_outside_envelope: false,
        }
    }

    pub fn cavity_re400() -> Self {
        Self {
            id: "case-cavity-re400".to_string(),
            name: "Cavity Re=400".to_string(),
            dimension: Dimension::D2,
            backend: SolverBackend::PinnSurrogate,
            grid: DomainGrid {
                nx: 128,
                ny: 128,
                nz: 1,
                lx: 1.0,
                ly: 1.0,
                lz: 0.0,
            },
            fluid: FluidParams {
                reynolds: 400.0,
                mach: 0.05,
                gamma: 1.4,
                t_ref: 300.0,
                u_inflow: 0.1,
            },
            geometry: vec![],
            boundaries: vec![
                BoundaryCondition {
                    id: "bc-lid".to_string(),
                    name: "Moving Lid".to_string(),
                    target_patch: "north".to_string(),
                    kind: BoundaryKind::MovingWall {
                        velocity: [0.1, 0.0, 0.0],
                    },
                },
                BoundaryCondition {
                    id: "bc-cavity-walls".to_string(),
                    name: "Fixed Cavity Walls".to_string(),
                    target_patch: "south_east_west".to_string(),
                    kind: BoundaryKind::NoSlipWall,
                },
            ],
            wall_treatment: WallTreatment::FreeSlip,
            inlet_profile: InletProfile::Uniform,
            ref_length: None,
            internal_flow: false,
            initial_rest: false,
            min_tau: None,
            omega_max: None,
            trt: false,
            disable_les: false,
            quarter_symmetry: false,
            thermal: None,
            objective: None,
            deliverables: Vec::new(),
            checks: None,
            allow_outside_envelope: false,
        }
    }

    pub fn supersonic_nozzle() -> Self {
        Self {
            id: "case-supersonic-nozzle".to_string(),
            name: "Supersonic Nozzle".to_string(),
            dimension: Dimension::D2,
            backend: SolverBackend::OpenFoam,
            grid: DomainGrid {
                nx: 320,
                ny: 160,
                nz: 1,
                lx: 4.0,
                ly: 2.0,
                lz: 0.0,
            },
            fluid: FluidParams {
                reynolds: 1_200_000.0,
                mach: 2.4,
                gamma: 1.4,
                t_ref: 288.15,
                u_inflow: 816.0,
            },
            geometry: vec![GeometryEntity {
                id: "geo-nozzle-bell".to_string(),
                name: "Bell Nozzle Wall".to_string(),
                visible: true,
                kind: GeometryKind::Polygon {
                    points: vec![
                        Point2::new(0.5, 0.3),
                        Point2::new(1.1, 0.38),
                        Point2::new(1.6, 0.25),
                        Point2::new(1.6, 0.15),
                        Point2::new(0.5, 0.15),
                    ],
                },
            }],
            boundaries: vec![
                BoundaryCondition {
                    id: "bc-freestream".to_string(),
                    name: "Freestream Mach 2.4".to_string(),
                    target_patch: "west".to_string(),
                    kind: BoundaryKind::VelocityInlet {
                        velocity: [816.0, 0.0, 0.0],
                    },
                },
                BoundaryCondition {
                    id: "bc-nozzle-plume".to_string(),
                    name: "Nozzle Throat Inflow".to_string(),
                    target_patch: "nozzle_throat".to_string(),
                    kind: BoundaryKind::VelocityInlet {
                        velocity: [1120.0, 0.0, 0.0],
                    },
                },
                BoundaryCondition {
                    id: "bc-farfield".to_string(),
                    name: "Farfield Outlet".to_string(),
                    target_patch: "east_north_south".to_string(),
                    kind: BoundaryKind::PressureOutlet { p_gauge: 0.0 },
                },
            ],
            wall_treatment: WallTreatment::FreeSlip,
            inlet_profile: InletProfile::Uniform,
            ref_length: None,
            internal_flow: false,
            initial_rest: false,
            min_tau: None,
            omega_max: None,
            trt: false,
            disable_les: false,
            quarter_symmetry: false,
            thermal: None,
            objective: None,
            deliverables: Vec::new(),
            checks: None,
            allow_outside_envelope: false,
        }
    }

    pub fn step_re100() -> Self {
        Self {
            id: "case-step-re100".to_string(),
            name: "Backward-Facing Step Re=100".to_string(),
            dimension: Dimension::D2,
            backend: SolverBackend::GpuLbm,
            grid: DomainGrid {
                nx: 512,
                ny: 96,
                nz: 1,
                lx: 8.0,
                ly: 1.0,
                lz: 0.0,
            },
            fluid: FluidParams {
                reynolds: 100.0,
                mach: 0.05,
                gamma: 1.4,
                t_ref: 300.0,
                u_inflow: 0.1,
            },
            geometry: vec![GeometryEntity {
                id: "geo-step-1".to_string(),
                name: "Upstream Raised Floor".to_string(),
                visible: true,
                // Solid on the floor from x=0 to x=2.0 (lattice 0..128, rows 0..47),
                // corner at lattice x=128, floor drops to y=0 downstream. The inlet
                // channel is 48 cells tall and expands to the full 96-cell domain.
                kind: GeometryKind::Rectangle {
                    origin: Point2::new(0.0, 0.0),
                    width: 2.0,
                    height: 0.5,
                },
            }],
            boundaries: vec![
                BoundaryCondition {
                    id: "bc-inlet".to_string(),
                    name: "West Inlet".to_string(),
                    target_patch: "west".to_string(),
                    kind: BoundaryKind::VelocityInlet {
                        velocity: [0.1, 0.0, 0.0],
                    },
                },
                BoundaryCondition {
                    id: "bc-outlet".to_string(),
                    name: "East Outlet".to_string(),
                    target_patch: "east".to_string(),
                    kind: BoundaryKind::PressureOutlet { p_gauge: 0.0 },
                },
                BoundaryCondition {
                    id: "bc-walls".to_string(),
                    name: "Top/Bottom Slip".to_string(),
                    target_patch: "north_south".to_string(),
                    kind: BoundaryKind::SlipWall,
                },
            ],
            wall_treatment: WallTreatment::NoSlip,
            inlet_profile: InletProfile::Parabolic,
            // Reynolds reference is the hydraulic diameter D_h = 2 * h_inlet, matching the legacy solver.
            ref_length: Some(1.0),
            internal_flow: false,
            initial_rest: false,
            min_tau: None,
            omega_max: None,
            trt: false,
            disable_les: false,
            quarter_symmetry: false,
            thermal: None,
            objective: None,
            deliverables: Vec::new(),
            checks: None,
            allow_outside_envelope: false,
        }
    }

    pub fn orifice_1p1h() -> Self {
        Self {
            id: "case-orifice-1p1h".to_string(),
            name: "Orifice Plate 1p1h Re=100".to_string(),
            dimension: Dimension::D2,
            backend: SolverBackend::GpuLbm,
            grid: DomainGrid {
                nx: 256,
                ny: 96,
                nz: 1,
                lx: 3.0,
                ly: 1.0,
                lz: 0.0,
            },
            fluid: FluidParams {
                reynolds: 100.0,
                mach: 0.05,
                gamma: 1.4,
                t_ref: 300.0,
                u_inflow: 0.025,
            },
            geometry: vec![
                // Gap of 0.125 of the channel height matches the legacy hole_width = NY/8;
                // plate thickness 4 cells matches plate_thickness = max(4, ds).
                GeometryEntity {
                    id: "geo-orifice-upper".to_string(),
                    name: "Upper Plate".to_string(),
                    visible: true,
                    kind: GeometryKind::Rectangle {
                        origin: Point2::new(1.0, 0.5625),
                        width: 0.046875,
                        height: 0.4375,
                    },
                },
                GeometryEntity {
                    id: "geo-orifice-lower".to_string(),
                    name: "Lower Plate".to_string(),
                    visible: true,
                    kind: GeometryKind::Rectangle {
                        origin: Point2::new(1.0, 0.0),
                        width: 0.046875,
                        height: 0.4375,
                    },
                },
            ],
            boundaries: vec![
                BoundaryCondition {
                    id: "bc-inlet".to_string(),
                    name: "West Inlet".to_string(),
                    target_patch: "west".to_string(),
                    kind: BoundaryKind::VelocityInlet {
                        velocity: [0.025, 0.0, 0.0],
                    },
                },
                BoundaryCondition {
                    id: "bc-outlet".to_string(),
                    name: "East Outlet".to_string(),
                    target_patch: "east".to_string(),
                    kind: BoundaryKind::PressureOutlet { p_gauge: 0.0 },
                },
                BoundaryCondition {
                    id: "bc-walls".to_string(),
                    name: "Top/Bottom Slip".to_string(),
                    target_patch: "north_south".to_string(),
                    kind: BoundaryKind::SlipWall,
                },
            ],
            wall_treatment: WallTreatment::NoSlip,
            inlet_profile: InletProfile::Uniform,
            // The legacy solver uses the full channel height as the Reynolds reference.
            ref_length: Some(1.0),
            internal_flow: false,
            initial_rest: false,
            min_tau: None,
            omega_max: None,
            trt: false,
            disable_les: false,
            quarter_symmetry: false,
            thermal: None,
            objective: None,
            deliverables: Vec::new(),
            checks: None,
            allow_outside_envelope: false,
        }
    }

    pub fn cavity_3d_re100() -> Self {
        Self {
            id: "3d_cavity_re100".to_string(),
            name: "3D Lid-Driven Cavity (Re=100)".to_string(),
            dimension: Dimension::D3,
            backend: SolverBackend::GpuLbm,
            grid: DomainGrid {
                nx: 32,
                ny: 32,
                nz: 32,
                lx: 1.0,
                ly: 1.0,
                lz: 1.0,
            },
            fluid: FluidParams {
                reynolds: 100.0,
                mach: 0.05,
                gamma: 1.4,
                t_ref: 300.0,
                u_inflow: 0.08,
            },
            geometry: vec![],
            boundaries: vec![
                BoundaryCondition {
                    id: "bc-lid-3d".to_string(),
                    name: "Moving Top Lid".to_string(),
                    target_patch: "top".to_string(),
                    kind: BoundaryKind::MovingWall {
                        velocity: [0.08, 0.0, 0.0],
                    },
                },
                BoundaryCondition {
                    id: "bc-walls-3d".to_string(),
                    name: "Fixed Cavity Walls".to_string(),
                    target_patch: "walls".to_string(),
                    kind: BoundaryKind::NoSlipWall,
                },
            ],
            wall_treatment: WallTreatment::NoSlip,
            inlet_profile: InletProfile::Uniform,
            ref_length: None,
            internal_flow: false,
            initial_rest: false,
            min_tau: None,
            omega_max: None,
            trt: false,
            disable_les: false,
            quarter_symmetry: false,
            thermal: None,
            objective: None,
            deliverables: Vec::new(),
            checks: None,
            allow_outside_envelope: false,
        }
    }

    pub fn sphere_3d_re100() -> Self {
        Self {
            id: "3d_sphere_re100".to_string(),
            name: "3D Sphere Flow (Re=100)".to_string(),
            dimension: Dimension::D3,
            backend: SolverBackend::GpuLbm,
            grid: DomainGrid {
                nx: 64,
                ny: 32,
                nz: 32,
                lx: 2.0,
                ly: 1.0,
                lz: 1.0,
            },
            fluid: FluidParams {
                reynolds: 100.0,
                mach: 0.05,
                gamma: 1.4,
                t_ref: 300.0,
                u_inflow: 0.06,
            },
            geometry: vec![GeometryEntity {
                id: "geo-sphere".to_string(),
                name: "Sphere".to_string(),
                visible: true,
                kind: GeometryKind::Sphere {
                    center: Point3::new(0.6, 0.5, 0.5),
                    radius: 0.125,
                },
            }],
            boundaries: vec![
                BoundaryCondition {
                    id: "bc-inlet-3d".to_string(),
                    name: "West Inlet".to_string(),
                    target_patch: "west".to_string(),
                    kind: BoundaryKind::VelocityInlet {
                        velocity: [0.06, 0.0, 0.0],
                    },
                },
                BoundaryCondition {
                    id: "bc-outlet-3d".to_string(),
                    name: "East Outlet".to_string(),
                    target_patch: "east".to_string(),
                    kind: BoundaryKind::PressureOutlet { p_gauge: 0.0 },
                },
            ],
            wall_treatment: WallTreatment::FreeSlip,
            inlet_profile: InletProfile::Uniform,
            ref_length: None,
            internal_flow: false,
            initial_rest: false,
            min_tau: None,
            omega_max: None,
            trt: false,
            disable_les: false,
            quarter_symmetry: false,
            thermal: None,
            objective: None,
            deliverables: Vec::new(),
            checks: None,
            allow_outside_envelope: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::safe_case_token;

    #[test]
    fn safe_case_token_strips_path_separators() {
        assert_eq!(safe_case_token("case-cavity-re400"), "case-cavity-re400");
        assert_eq!(safe_case_token("../../etc/passwd"), "etc_passwd");
        assert_eq!(safe_case_token("a/b\\c"), "a_b_c");
        assert_eq!(safe_case_token(".."), "case");
        assert_eq!(safe_case_token("///"), "case");
        assert_eq!(
            safe_case_token("_leading_and_trailing_"),
            "leading_and_trailing"
        );
        assert_eq!(safe_case_token(""), "case");
    }

    #[test]
    fn case_3d_presets_json_roundtrip() {
        for case in [
            super::CaseDocument::cavity_3d_re100(),
            super::CaseDocument::sphere_3d_re100(),
        ] {
            let json = serde_json::to_string_pretty(&case).expect("serialize 3d case");
            let parsed: super::CaseDocument =
                serde_json::from_str(&json).expect("deserialize 3d case");
            assert_eq!(case, parsed);
        }
    }
}
