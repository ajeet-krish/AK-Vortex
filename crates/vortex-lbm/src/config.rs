use vortex_ir::{
    generate_naca4_points, BoundaryKind, CaseDocument, GeometryKind, InletProfile, Point2,
    WallTreatment,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaseMode {
    LidCavity,
    ChannelFlow,
}

#[derive(Debug, Clone)]
pub struct LbmConfig {
    pub nx: u32,
    pub ny: u32,
    pub reynolds: f32,
    pub u_inflow: f32,
    pub tau: f32,
    pub use_les: bool,
    pub cs_smagorinsky: f32,
    pub mode: CaseMode,
    pub solid_mask: Vec<u8>,
    pub char_length: f32,
    pub no_slip_walls: bool,
    pub inlet_profile: InletProfile,
}

impl LbmConfig {
    pub fn from_case(case: &CaseDocument) -> Self {
        let nx = case.grid.nx.max(32);
        let ny = case.grid.ny.max(32);
        let mode = if case
            .boundaries
            .iter()
            .any(|b| matches!(b.kind, BoundaryKind::MovingWall { .. }))
        {
            CaseMode::LidCavity
        } else {
            CaseMode::ChannelFlow
        };

        let mut solid_mask = vec![0u8; (nx * ny) as usize];
        let lx = case.grid.lx.max(1e-6);
        let ly = case.grid.ly.max(1e-6);
        let dx = lx / (nx as f64);
        let dy = ly / (ny as f64);

        let mut char_length = (ny as f32) * 0.16;

        for ent in &case.geometry {
            if !ent.visible {
                continue;
            }
            match &ent.kind {
                GeometryKind::Circle { center, radius } => {
                    char_length = ((2.0 * radius / ly) * (ny as f64)).max(4.0) as f32;
                    for y in 0..ny {
                        let py = ((y as f64) + 0.5) * dy;
                        for x in 0..nx {
                            let px = ((x as f64) + 0.5) * dx;
                            let d2 = (px - center.x).powi(2) + (py - center.y).powi(2);
                            if d2 <= radius * radius {
                                solid_mask[(y * nx + x) as usize] = 1;
                            }
                        }
                    }
                }
                GeometryKind::Rectangle {
                    origin,
                    width,
                    height,
                } => {
                    char_length = ((height / ly) * (ny as f64)).max(4.0) as f32;
                    for y in 0..ny {
                        let py = ((y as f64) + 0.5) * dy;
                        for x in 0..nx {
                            let px = ((x as f64) + 0.5) * dx;
                            if px >= origin.x
                                && px <= origin.x + width
                                && py >= origin.y
                                && py <= origin.y + height
                            {
                                solid_mask[(y * nx + x) as usize] = 1;
                            }
                        }
                    }
                }
                GeometryKind::Polygon { points } if points.len() >= 3 => {
                    rasterize_polygon(&mut solid_mask, nx, ny, dx, dy, points);
                }
                GeometryKind::NacaAirfoil {
                    digits,
                    chord,
                    aoa_deg,
                    center,
                } => {
                    char_length = ((chord / ly) * (ny as f64)).max(4.0) as f32;
                    let raw = generate_naca4_points(digits, *chord, 80);
                    let rad = -aoa_deg.to_radians();
                    let (s, c) = rad.sin_cos();
                    let transformed: Vec<Point2> = raw
                        .into_iter()
                        .map(|pt| {
                            let xr = pt.x - chord * 0.25;
                            let yr = pt.y;
                            Point2::new(center.x + xr * c - yr * s, center.y + xr * s + yr * c)
                        })
                        .collect();
                    rasterize_polygon(&mut solid_mask, nx, ny, dx, dy, &transformed);
                }
                _ => {}
            }
        }

        if mode == CaseMode::LidCavity {
            char_length = (ny.saturating_sub(2) as f32).max(8.0);
        }

        // Confined internal channels prescribe no-slip on the top and bottom
        // rows, matching the legacy solver which marks both rows as solid
        // obstacles so streaming bounces back against them.
        if case.wall_treatment == vortex_ir::WallTreatment::NoSlip {
            for x in 0..nx {
                solid_mask[x as usize] = 1;
                solid_mask[((ny - 1) * nx + x) as usize] = 1;
            }
        }

        // A per-case Reynolds reference length (hydraulic diameter or channel
        // height) takes precedence over the geometry-derived value, so the
        // viscosity matches the legacy solver's convention.
        if let Some(ref_len) = case.ref_length {
            char_length = (ref_len / ly * ny as f64).max(4.0) as f32;
        }

        let re = (case.fluid.reynolds as f32).max(1.0);
        let u_inflow = (case.fluid.u_inflow as f32).clamp(0.02, 0.12);
        // A parabolic duct profile has u_mean = (2/3) * u_peak; Reynolds number
        // is defined on the mean velocity, while u_inflow stays the inlet peak.
        let ref_u = match case.inlet_profile {
            InletProfile::Parabolic => u_inflow * (2.0 / 3.0),
            InletProfile::Uniform => u_inflow,
        };
        let nu = ref_u * char_length / re;
        let tau = (0.5 + 3.0 * nu).max(0.515);
        let use_les = tau < 0.55;

        Self {
            nx,
            ny,
            reynolds: re,
            u_inflow,
            tau,
            use_les,
            cs_smagorinsky: 0.12,
            mode,
            solid_mask,
            char_length,
            no_slip_walls: case.wall_treatment == WallTreatment::NoSlip,
            inlet_profile: case.inlet_profile,
        }
    }
}

fn rasterize_polygon(
    mask: &mut [u8],
    nx: u32,
    ny: u32,
    dx: f64,
    dy: f64,
    points: &[Point2],
) {
    for y in 0..ny {
        let py = ((y as f64) + 0.5) * dy;
        for x in 0..nx {
            let px = ((x as f64) + 0.5) * dx;
            if point_in_poly(px, py, points) {
                mask[(y * nx + x) as usize] = 1;
            }
        }
    }
}

fn point_in_poly(x: f64, y: f64, pts: &[Point2]) -> bool {
    let mut inside = false;
    let mut j = pts.len() - 1;
    for i in 0..pts.len() {
        let xi = pts[i].x;
        let yi = pts[i].y;
        let xj = pts[j].x;
        let yj = pts[j].y;
        let denom = yj - yi;
        let safe_denom = if denom.abs() < 1e-12 { 1e-12 } else { denom };
        let intersect = ((yi > y) != (yj > y)) && (x < (xj - xi) * (y - yi) / safe_denom + xi);
        if intersect {
            inside = !inside;
        }
        j = i;
    }
    inside
}
