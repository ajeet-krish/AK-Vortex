use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum BoundaryKind {
    VelocityInlet { velocity: [f64; 3] },
    PressureOutlet { p_gauge: f64 },
    NoSlipWall,
    SlipWall,
    Symmetry,
    MovingWall { velocity: [f64; 3] },
    HeatFlux { q_w_m2: f64 },
}

impl BoundaryKind {
    pub fn short_badge(&self) -> &'static str {
        match self {
            BoundaryKind::VelocityInlet { .. } => "INLET",
            BoundaryKind::PressureOutlet { .. } => "OUTLET",
            BoundaryKind::NoSlipWall => "WALL",
            BoundaryKind::SlipWall => "SLIP",
            BoundaryKind::Symmetry => "SYM",
            BoundaryKind::MovingWall { .. } => "MOVING",
            BoundaryKind::HeatFlux { .. } => "HEAT",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BoundaryCondition {
    pub id: String,
    pub name: String,
    pub target_patch: String,
    pub kind: BoundaryKind,
}
