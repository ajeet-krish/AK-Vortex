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
            FieldKind::VelocityMag | FieldKind::Scalar => Colormap::Jet,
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FieldSnapshot {
    pub nx: u32,
    pub ny: u32,
    pub step: u64,
    pub u: Vec<f32>,
    pub v: Vec<f32>,
    pub speed: Vec<f32>,
    pub rho: Vec<f32>,
    pub pressure: Vec<f32>,
    pub vorticity: Vec<f32>,
    pub solid: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FieldSnapshot3D {
    pub nx: u32,
    pub ny: u32,
    pub nz: u32,
    pub step: u64,
    pub u: Vec<f32>,
    pub v: Vec<f32>,
    pub w: Vec<f32>,
    pub speed: Vec<f32>,
    pub rho: Vec<f32>,
    pub pressure: Vec<f32>,
    pub solid: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SurfaceSample3D {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub nx: f32,
    pub ny: f32,
    pub nz: f32,
    pub area: f32,
    pub pressure: f32,
    pub cp: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SurfaceField3D {
    pub step: u64,
    pub p_inf: f32,
    pub q_inf: f32,
    pub cd: f32,
    pub cl: f32,
    pub cz: f32,
    pub samples: Vec<SurfaceSample3D>,
}

impl FieldSnapshot {
    pub fn scalar_slice(&self, field: FieldKind) -> &[f32] {
        match field {
            FieldKind::VelocityMag | FieldKind::Mach | FieldKind::Temperature | FieldKind::Scalar => {
                &self.speed
            }
            FieldKind::Pressure => &self.pressure,
            FieldKind::Vorticity => &self.vorticity,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SolverTelemetry {
    pub step: u64,
    pub max_speed: f32,
    pub residual: f32,
    pub cd: f32,
    pub cl: f32,
    pub diverged: bool,
    pub backend: String,
}

impl Default for SolverTelemetry {
    fn default() -> Self {
        Self {
            step: 0,
            max_speed: 0.0,
            residual: 0.0,
            cd: 0.0,
            cl: 0.0,
            diverged: false,
            backend: "Uninitialized".to_string(),
        }
    }
}
