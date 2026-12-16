use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Point2 {
    pub x: f64,
    pub y: f64,
}

impl Point2 {
    pub fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Point3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Point3 {
    pub fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MeshFormat {
    Stl,
    Step,
    Svg,
    Dxf,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum GeometryKind {
    Circle {
        center: Point2,
        radius: f64,
    },
    Rectangle {
        origin: Point2,
        width: f64,
        height: f64,
    },
    Polygon {
        points: Vec<Point2>,
    },
    NacaAirfoil {
        digits: String,
        chord: f64,
        aoa_deg: f64,
        center: Point2,
    },
    MeshFile {
        path: String,
        format: MeshFormat,
        #[serde(default)]
        invert_mask: bool,
        #[serde(default)]
        scale: Option<f64>,
        #[serde(default)]
        rotate_z_to_x: bool,
        #[serde(default)]
        offset: Option<[f64; 3]>,
    },
    Sphere {
        center: Point3,
        radius: f64,
    },
    Box3D {
        min: Point3,
        max: Point3,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GeometryEntity {
    pub id: String,
    pub name: String,
    pub visible: bool,
    pub kind: GeometryKind,
}

impl GeometryEntity {
    pub fn kind_label(&self) -> &'static str {
        match &self.kind {
            GeometryKind::Circle { .. } => "Circle",
            GeometryKind::Rectangle { .. } => "Rectangle",
            GeometryKind::Polygon { .. } => "Polygon",
            GeometryKind::NacaAirfoil { .. } => "NACA",
            GeometryKind::MeshFile { format, .. } => match format {
                MeshFormat::Stl => "STL",
                MeshFormat::Step => "STEP",
                MeshFormat::Svg => "SVG",
                MeshFormat::Dxf => "DXF",
            },
            GeometryKind::Sphere { .. } => "Sphere",
            GeometryKind::Box3D { .. } => "Box3D",
        }
    }
}

/// Generates closed 2D coordinates for a 4-digit NACA airfoil (upper surface TE->LE, lower LE->TE).
pub fn generate_naca4_points(digits: &str, chord: f64, n_points: usize) -> Vec<Point2> {
    let n = n_points.max(8);
    let bytes = digits.as_bytes();
    let (m, p, t) = if bytes.len() == 4 && bytes.iter().all(|b| b.is_ascii_digit()) {
        let m = (bytes[0] - b'0') as f64 / 100.0;
        let p = (bytes[1] - b'0') as f64 / 10.0;
        let t = ((bytes[2] - b'0') as f64 * 10.0 + (bytes[3] - b'0') as f64) / 100.0;
        (m, p, t)
    } else {
        (0.0, 0.0, 0.12) // Default NACA 0012
    };

    let half = n / 2;
    let mut upper = Vec::with_capacity(half + 1);
    let mut lower = Vec::with_capacity(half + 1);

    for i in 0..=half {
        let beta = std::f64::consts::PI * (i as f64) / (half as f64);
        let xc = 0.5 * (1.0 - beta.cos());
        let yt = 5.0
            * t
            * (0.2969 * xc.sqrt()
                - 0.1260 * xc
                - 0.3516 * xc * xc
                + 0.2843 * xc * xc * xc
                - 0.1015 * xc * xc * xc * xc);

        let (yc, dyc_dx) = if m > 0.0 && p > 0.0 && p < 1.0 {
            if xc < p {
                let yc = (m / (p * p)) * (2.0 * p * xc - xc * xc);
                let dy = (2.0 * m / (p * p)) * (p - xc);
                (yc, dy)
            } else {
                let yc = (m / ((1.0 - p) * (1.0 - p))) * ((1.0 - 2.0 * p) + 2.0 * p * xc - xc * xc);
                let dy = (2.0 * m / ((1.0 - p) * (1.0 - p))) * (p - xc);
                (yc, dy)
            }
        } else {
            (0.0, 0.0)
        };

        let theta = dyc_dx.atan();
        let xu = (xc - yt * theta.sin()) * chord;
        let yu = (yc + yt * theta.cos()) * chord;
        let xl = (xc + yt * theta.sin()) * chord;
        let yl = (yc - yt * theta.cos()) * chord;

        upper.push(Point2::new(xu, yu));
        lower.push(Point2::new(xl, yl));
    }

    let mut pts = Vec::with_capacity(upper.len() + lower.len());
    for pt in upper.into_iter().rev() {
        pts.push(pt);
    }
    for pt in lower.into_iter().skip(1) {
        pts.push(pt);
    }
    pts
}
