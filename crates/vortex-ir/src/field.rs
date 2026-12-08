use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FieldKind {
    VelocityMag,
    Pressure,
    Vorticity,
    Temperature,
    Mach,
    Scalar,
}

impl FieldKind {
    pub fn label(&self) -> &'static str {
        match self {
            FieldKind::VelocityMag => "Velocity |V|",
            FieldKind::Pressure => "Pressure p",
            FieldKind::Vorticity => "Vorticity",
            FieldKind::Temperature => "Temperature T",
            FieldKind::Mach => "Mach Ma",
            FieldKind::Scalar => "Scalar",
        }
    }

    pub fn default_colormap(&self) -> Colormap {
        match self {
            FieldKind::VelocityMag | FieldKind::Scalar => Colormap::Turbo,
            FieldKind::Temperature | FieldKind::Mach => Colormap::Inferno,
            FieldKind::Vorticity | FieldKind::Pressure => Colormap::RdBu,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Colormap {
    Turbo,
    Inferno,
    RdBu,
    Jet,
}

impl Colormap {
    pub fn label(&self) -> &'static str {
        match self {
            Colormap::Turbo => "Turbo",
            Colormap::Inferno => "Inferno",
            Colormap::RdBu => "RdBu",
            Colormap::Jet => "Jet",
        }
    }
}
