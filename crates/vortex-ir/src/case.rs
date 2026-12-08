use serde::{Deserialize, Serialize};

use crate::boundary::{BoundaryCondition, BoundaryKind};
use crate::geometry::{GeometryEntity, GeometryKind, Point2};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Dimension {
    D2,
    D3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SolverBackend {
    GpuLbm,
    OpenFoam,
    PinnSurrogate,
}

impl SolverBackend {
    pub fn label(&self) -> &'static str {
        match self {
            SolverBackend::GpuLbm => "GPU-LBM",
            SolverBackend::OpenFoam => "OpenFOAM",
            SolverBackend::PinnSurrogate => "PINN",
        }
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
pub struct CaseDocument {
    pub id: String,
    pub name: String,
    pub dimension: Dimension,
    pub backend: SolverBackend,
    pub grid: DomainGrid,
    pub fluid: FluidParams,
    pub geometry: Vec<GeometryEntity>,
    pub boundaries: Vec<BoundaryCondition>,
}

impl CaseDocument {
    pub fn cylinder_re100() -> Self {
        Self {
            id: "case-cylinder-re100".to_string(),
            name: "Cylinder Re=100".to_string(),
            dimension: Dimension::D2,
            backend: SolverBackend::GpuLbm,
            grid: DomainGrid {
                nx: 640,
                ny: 256,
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
        }
    }

    pub fn cavity_re400() -> Self {
        Self {
            id: "case-cavity-re400".to_string(),
            name: "Cavity Re=400".to_string(),
            dimension: Dimension::D2,
            backend: SolverBackend::PinnSurrogate,
            grid: DomainGrid {
                nx: 256,
                ny: 256,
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
        }
    }

    pub fn supersonic_nozzle() -> Self {
        Self {
            id: "case-supersonic-nozzle".to_string(),
            name: "Supersonic Nozzle".to_string(),
            dimension: Dimension::D2,
            backend: SolverBackend::OpenFoam,
            grid: DomainGrid {
                nx: 800,
                ny: 400,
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
        }
    }
}
