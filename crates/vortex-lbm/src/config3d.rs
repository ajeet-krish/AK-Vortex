use vortex_ir::{
    parse_stl_bytes, BoundaryKind, CaseDocument, GeometryKind, MeshFormat, WallTreatment,
};

use crate::lattice3d::NUM_DIRS_3D;
use crate::voxelizer::{compute_bouzidi_q, compute_mask_metrics, voxelize_stl_triangles};
use crate::thermal::ThermalConfig3D;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaseMode3D {
    LidCavity,
    ExternalFlow,
}

#[derive(Debug, Clone)]
pub struct LbmConfig3D {
    pub nx: u32,
    pub ny: u32,
    pub nz: u32,
    pub reynolds: f32,
    pub u_inflow: f32,
    pub tau: f32,
    pub use_les: bool,
    pub cs_smagorinsky: f32,
    pub mode: CaseMode3D,
    pub solid_mask: Vec<u8>,
    pub bouzidi_q: Vec<f32>,
    pub char_length: f32,
    pub ref_area: f32,
    pub free_slip_sides: bool,
    pub internal_flow: bool,
    pub initial_rest: bool,
    pub omega_max: f32,
    pub trt: bool,
    pub thermal: Option<ThermalConfig3D>,
}

impl LbmConfig3D {
    pub fn from_case(case: &CaseDocument) -> Self {
        let nx = case.grid.nx.max(16);
        let ny = case.grid.ny.max(16);
        let nz = case.grid.nz.max(16);

        let mode = if case
            .boundaries
            .iter()
            .any(|b| matches!(b.kind, BoundaryKind::MovingWall { .. }))
        {
            CaseMode3D::LidCavity
        } else {
            CaseMode3D::ExternalFlow
        };

        let n_cells = (nx as usize) * (ny as usize) * (nz as usize);
        let mut solid_mask = vec![0u8; n_cells];
        let lx = case.grid.lx.max(1e-6);
        let ly = case.grid.ly.max(1e-6);
        let lz = case.grid.lz.max(1e-6);
        let dx = lx / (nx as f64);
        let dy = ly / (ny as f64);
        let dz = lz / (nz as f64);

        let mut char_length = (ny as f32) * 0.25;
        let mut ref_area = (ny as f32) * (nz as f32) * 0.1;
        let mut bouzidi_q = vec![-1.0f32; NUM_DIRS_3D * n_cells];

        for ent in &case.geometry {
            if !ent.visible {
                continue;
            }
            match &ent.kind {
                GeometryKind::Sphere { center, radius } => {
                    let r_cells = (radius / dy) as f32;
                    char_length = (2.0 * r_cells).max(4.0);
                    ref_area = (std::f32::consts::PI * r_cells * r_cells).max(1.0);
                    let r2 = radius * radius;
                    for z in 0..nz {
                        let pz = ((z as f64) + 0.5) * dz;
                        for y in 0..ny {
                            let py = ((y as f64) + 0.5) * dy;
                            for x in 0..nx {
                                let px = ((x as f64) + 0.5) * dx;
                                let d2 = (px - center.x).powi(2)
                                    + (py - center.y).powi(2)
                                    + (pz - center.z).powi(2);
                                if d2 <= r2 {
                                    let idx = ((z * ny + y) * nx + x) as usize;
                                    solid_mask[idx] = 1;
                                }
                            }
                        }
                    }
                }
                GeometryKind::Box3D { min, max } => {
                    let h_cells = ((max.y - min.y).abs() / dy) as f32;
                    let w_cells = ((max.z - min.z).abs() / dz) as f32;
                    char_length = h_cells.max(4.0);
                    ref_area = (h_cells * w_cells).max(1.0);
                    for z in 0..nz {
                        let pz = ((z as f64) + 0.5) * dz;
                        for y in 0..ny {
                            let py = ((y as f64) + 0.5) * dy;
                            for x in 0..nx {
                                let px = ((x as f64) + 0.5) * dx;
                                if px >= min.x
                                    && px <= max.x
                                    && py >= min.y
                                    && py <= max.y
                                    && pz >= min.z
                                    && pz <= max.z
                                {
                                    let idx = ((z * ny + y) * nx + x) as usize;
                                    solid_mask[idx] = 1;
                                }
                            }
                        }
                    }
                }
                GeometryKind::MeshFile {
                    path,
                    format: MeshFormat::Stl,
                    invert_mask,
                    scale,
                    rotate_z_to_x,
                    offset,
                } => {
                    if let Ok(bytes) = std::fs::read(path) {
                        if let Ok(geom) = parse_stl_bytes(path, &bytes) {
                            let s = scale.unwrap_or(1.0);
                            let [ox, oy, oz] = offset.unwrap_or([0.0, 0.0, 0.0]);
                            let triangles: Vec<[vortex_ir::Point3; 3]> = geom
                                .triangles
                                .iter()
                                .map(|tri| {
                                    tri.map(|p| {
                                        let (rx, ry, rz) = if *rotate_z_to_x {
                                            (-p.z, p.y, p.x)
                                        } else {
                                            (p.x, p.y, p.z)
                                        };
                                        vortex_ir::Point3::new(
                                            rx * s + ox,
                                            ry * s + oy,
                                            rz * s + oz,
                                        )
                                    })
                                })
                                .collect();
                            let mut stl_mask = vec![0u8; n_cells];
                            voxelize_stl_triangles(
                                &triangles,
                                nx,
                                ny,
                                nz,
                                lx,
                                ly,
                                lz,
                                &mut stl_mask,
                            );
                            if *invert_mask {
                                for (dst, &m) in solid_mask.iter_mut().zip(stl_mask.iter()) {
                                    *dst = if m == 0 { 1 } else { 0 };
                                }
                                // Compute inlet fluid area at x = 0 plane
                                let mut inlet_fluid = 0usize;
                                let nx_u = nx as usize;
                                let ny_u = ny as usize;
                                let nz_u = nz as usize;
                                for z in 0..nz_u {
                                    for y in 0..ny_u {
                                        if solid_mask[(z * ny_u + y) * nx_u] == 0 {
                                            inlet_fluid += 1;
                                        }
                                    }
                                }
                                char_length = ((4.0 * (inlet_fluid as f64) / std::f64::consts::PI)
                                    .sqrt() as f32)
                                    .max(4.0);
                                ref_area = (inlet_fluid as f32).max(1.0);
                            } else {
                                for (dst, &m) in solid_mask.iter_mut().zip(stl_mask.iter()) {
                                    if m != 0 {
                                        *dst = 1;
                                    }
                                }
                                let (cl, area) = compute_mask_metrics(&solid_mask, nx, ny, nz);
                                char_length = cl;
                                ref_area = area;
                            }
                            bouzidi_q = compute_bouzidi_q(
                                &triangles,
                                &solid_mask,
                                nx,
                                ny,
                                nz,
                                lx,
                                ly,
                                lz,
                            );
                        }
                    }
                }
                _ => {}
            }
        }

        if mode == CaseMode3D::LidCavity {
            char_length = (ny.saturating_sub(2) as f32).max(8.0);
            ref_area = (nx as f32) * (nz as f32);
        }

        if let Some(ref_len) = case.ref_length {
            char_length = (ref_len / ly * (ny as f64)).max(4.0) as f32;
        }

        let re = (case.fluid.reynolds as f32).max(1.0);
        let u_inflow = (case.fluid.u_inflow as f32).clamp(0.005, 0.12);
        let nu = u_inflow * char_length / re;
        let min_tau = case.min_tau.unwrap_or(0.515).clamp(0.5005, 0.9);
        let tau = (0.5 + 3.0 * nu).max(min_tau);
        let use_les = tau < 0.55;
        let omega_max = case.omega_max.unwrap_or(if min_tau < 0.515 { 1.995 } else { 1.98 });

        let thermal = if case.thermal.is_some() {
            ThermalConfig3D::from_case(case, tau, u_inflow, char_length).ok()
        } else {
            None
        };
        Self {
            nx,
            ny,
            nz,
            reynolds: re,
            u_inflow,
            tau,
            use_les,
            cs_smagorinsky: 0.14,
            mode,
            solid_mask,
            bouzidi_q,
            char_length,
            ref_area,
            free_slip_sides: case.wall_treatment == WallTreatment::FreeSlip,
            internal_flow: case.internal_flow,
            initial_rest: case.initial_rest,
            omega_max,
            trt: case.trt,
            thermal,
        }
    }
}
