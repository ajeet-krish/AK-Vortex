use rayon::prelude::*;
use vortex_ir::{
    parse_stl_bytes, CaseDocument, FieldSnapshot3D, GeometryKind, MeshFormat, SolverTelemetry,
    SurfaceField3D,
};
use vortex_lbm::extract_surface_3d;
use vortex_lbm::voxelizer::{compute_mask_metrics, voxelize_stl_triangles};

use crate::hllc::{
    cons_to_prim, hllc_flux_x, hllc_flux_y, hllc_flux_z, minmod, prim_to_cons, sound_speed, Cons,
    Prim,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompressibleBc {
    SupersonicExternal,
    ShockTube,
}

#[derive(Debug, Clone)]
pub struct CompressibleConfig3D {
    pub nx: u32,
    pub ny: u32,
    pub nz: u32,
    pub lx: f64,
    pub ly: f64,
    pub lz: f64,
    pub mach: f32,
    pub gamma: f32,
    pub cfl: f32,
    pub bc: CompressibleBc,
    pub solid_mask: Vec<u8>,
    pub ref_area_phys: f32,
}

impl CompressibleConfig3D {
    pub fn from_case(case: &CaseDocument) -> Self {
        let nx = case.grid.nx.max(4);
        let ny = case.grid.ny.max(4);
        let nz = case.grid.nz.max(4);
        let lx = case.grid.lx.max(1e-6);
        let ly = case.grid.ly.max(1e-6);
        let lz = case.grid.lz.max(1e-6);

        let n_cells = (nx as usize) * (ny as usize) * (nz as usize);
        let mut solid_mask = vec![0u8; n_cells];

        let dx = lx / (nx as f64);
        let dy = ly / (ny as f64);
        let dz = lz / (nz as f64);

        let mut ref_area_phys = (ly * lz * 0.1) as f32;

        for ent in &case.geometry {
            if !ent.visible {
                continue;
            }
            match &ent.kind {
                GeometryKind::Sphere { center, radius } => {
                    ref_area_phys = (std::f64::consts::PI * radius * radius) as f32;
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
                                    solid_mask[((z * ny + y) * nx + x) as usize] = 1;
                                }
                            }
                        }
                    }
                }
                GeometryKind::Box3D { min, max } => {
                    ref_area_phys = (((max.y - min.y).abs()) * ((max.z - min.z).abs())).max(1e-6) as f32;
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
                                    solid_mask[((z * ny + y) * nx + x) as usize] = 1;
                                }
                            }
                        }
                    }
                }
                GeometryKind::MeshFile {
                    path,
                    format: MeshFormat::Stl,
                    ..
                } => {
                    if let Ok(bytes) = std::fs::read(path) {
                        if let Ok(geom) = parse_stl_bytes(path, &bytes) {
                            voxelize_stl_triangles(
                                &geom.triangles,
                                nx,
                                ny,
                                nz,
                                lx,
                                ly,
                                lz,
                                &mut solid_mask,
                            );
                            let (_cl, frontal_cells) = compute_mask_metrics(&solid_mask, nx, ny, nz);
                            ref_area_phys = (frontal_cells as f64 * dy * dz).max(1e-6) as f32;
                        }
                    }
                }
                _ => {}
            }
        }

        Self {
            nx,
            ny,
            nz,
            lx,
            ly,
            lz,
            mach: (case.fluid.mach as f32).max(0.5),
            gamma: (case.fluid.gamma as f32).max(1.1),
            cfl: 0.35,
            bc: CompressibleBc::SupersonicExternal,
            solid_mask,
            ref_area_phys,
        }
    }
}

pub struct CompressibleSolver3D {
    pub config: CompressibleConfig3D,
    pub step: u64,
    pub time: f64,
    pub diverged: bool,
    u: Vec<Cons>,
    u_stage: Vec<Cons>,
    rhs: Vec<Cons>,
    prev_speed: Vec<f32>,
    last_cd: f32,
    last_cl: f32,
}

impl CompressibleSolver3D {
    pub fn new(config: CompressibleConfig3D) -> Self {
        let n_cells = (config.nx as usize) * (config.ny as usize) * (config.nz as usize);
        let p_inf = 1.0 / config.gamma;
        let freestream = prim_to_cons(
            Prim {
                rho: 1.0,
                u: config.mach,
                v: 0.0,
                w: 0.0,
                p: p_inf,
            },
            config.gamma,
        );

        let u = vec![freestream; n_cells];
        let prev_speed = vec![config.mach; n_cells];

        Self {
            config,
            step: 0,
            time: 0.0,
            diverged: false,
            u_stage: u.clone(),
            rhs: vec![Cons::zero(); n_cells],
            u,
            prev_speed,
            last_cd: 0.0,
            last_cl: 0.0,
        }
    }

    pub fn init_sod_shock_tube(&mut self) {
        let nx = self.config.nx as usize;
        let ny = self.config.ny as usize;
        let nz = self.config.nz as usize;
        let gamma = self.config.gamma;

        let left = prim_to_cons(
            Prim {
                rho: 1.0,
                u: 0.0,
                v: 0.0,
                w: 0.0,
                p: 1.0,
            },
            gamma,
        );
        let right = prim_to_cons(
            Prim {
                rho: 0.125,
                u: 0.0,
                v: 0.0,
                w: 0.0,
                p: 0.1,
            },
            gamma,
        );

        for z in 0..nz {
            for y in 0..ny {
                for x in 0..nx {
                    let idx = (z * ny + y) * nx + x;
                    let x_phys = ((x as f64) + 0.5) * (self.config.lx / nx as f64);
                    self.u[idx] = if x_phys < 0.5 * self.config.lx {
                        left
                    } else {
                        right
                    };
                }
            }
        }
        self.prev_speed.fill(0.0);
    }

    pub fn compute_dt(&self) -> f32 {
        let nx = self.config.nx as usize;
        let ny = self.config.ny as usize;
        let nz = self.config.nz as usize;
        let dx = (self.config.lx / nx as f64) as f32;
        let dy = (self.config.ly / ny as f64) as f32;
        let dz = (self.config.lz / nz as f64) as f32;
        let gamma = self.config.gamma;

        let mut max_rate = 1e-6f32;
        for (idx, &cell) in self.u.iter().enumerate() {
            if self.config.solid_mask[idx] != 0 {
                continue;
            }
            let p = cons_to_prim(cell, gamma);
            let a = sound_speed(p, gamma);
            let rate = (p.u.abs() + a) / dx + (p.v.abs() + a) / dy + (p.w.abs() + a) / dz;
            if rate > max_rate {
                max_rate = rate;
            }
        }
        self.config.cfl / max_rate
    }

    pub fn step_dt(&mut self, dt: f32) {
        if self.diverged {
            return;
        }
        let n = self.u.len();
        // Stage 1: U1 = U0 + dt * L(U0)
        Self::compute_rhs(&self.config, &self.u, &mut self.rhs);
        for i in 0..n {
            if self.config.solid_mask[i] != 0 {
                self.u_stage[i] = self.u[i];
            } else {
                self.u_stage[i] = self.u[i] + self.rhs[i] * dt;
            }
        }

        // Stage 2: U_new = 0.5 * U0 + 0.5 * (U1 + dt * L(U1))
        Self::compute_rhs(&self.config, &self.u_stage, &mut self.rhs);
        for i in 0..n {
            if self.config.solid_mask[i] == 0 {
                self.u[i] = (self.u[i] + (self.u_stage[i] + self.rhs[i] * dt)) * 0.5;
                if !self.u[i].rho.is_finite() || !self.u[i].e.is_finite() || self.u[i].rho <= 0.0 {
                    self.diverged = true;
                }
            }
        }
        self.step += 1;
        self.time += dt as f64;
    }

    pub fn step(&mut self, n_steps: u32) -> SolverTelemetry {
        for _ in 0..n_steps {
            if self.diverged {
                break;
            }
            let dt = self.compute_dt();
            self.step_dt(dt);
        }

        let gamma = self.config.gamma;
        let mut max_speed = 0.0f32;
        let mut diff_sq = 0.0f64;
        let mut norm_sq = 0.0f64;

        for (i, &c) in self.u.iter().enumerate() {
            if self.config.solid_mask[i] != 0 {
                continue;
            }
            let p = cons_to_prim(c, gamma);
            let spd = (p.u * p.u + p.v * p.v + p.w * p.w).sqrt();
            if !spd.is_finite() {
                self.diverged = true;
            }
            if spd > max_speed {
                max_speed = spd;
            }
            let d = (spd - self.prev_speed[i]) as f64;
            diff_sq += d * d;
            norm_sq += (spd as f64) * (spd as f64);
            self.prev_speed[i] = spd;
        }

        let residual = if norm_sq > 1e-12 {
            (diff_sq / norm_sq).sqrt() as f32
        } else {
            0.0
        };

        if !self.diverged && self.config.solid_mask.iter().any(|&s| s != 0) {
            let surf = self.surface_cp();
            self.last_cd = surf.cd;
            self.last_cl = surf.cl;
        }

        SolverTelemetry {
            step: self.step,
            max_speed,
            residual,
            cd: self.last_cd,
            cl: self.last_cl,
            diverged: self.diverged,
            backend: "Compressible-FVM-3D (HLLC/MUSCL)".to_string(),
        }
    }

    fn compute_rhs(cfg: &CompressibleConfig3D, state: &[Cons], rhs: &mut [Cons]) {
        let nx = cfg.nx as usize;
        let ny = cfg.ny as usize;
        let nz = cfg.nz as usize;
        let dx = (cfg.lx / nx as f64) as f32;
        let dy = (cfg.ly / ny as f64) as f32;
        let dz = (cfg.lz / nz as f64) as f32;
        let inv_dx = 1.0 / dx;
        let inv_dy = 1.0 / dy;
        let inv_dz = 1.0 / dz;
        let gamma = cfg.gamma;
        let solid = &cfg.solid_mask;

        let freestream = Prim {
            rho: 1.0,
            u: cfg.mach,
            v: 0.0,
            w: 0.0,
            p: 1.0 / gamma,
        };

        let prims: Vec<Prim> = state.par_iter().map(|&c| cons_to_prim(c, gamma)).collect();

        let muscl_x = |idx_l: usize, idx_r: usize| -> (Prim, Prim) {
            let z = idx_l / (nx * ny);
            let rem = idx_l % (nx * ny);
            let y = rem / nx;
            let xl = rem % nx;
            let xr = xl + 1;
            let pl = prims[idx_l];
            let pr = prims[idx_r];

            let mut ql = pl;
            let mut qr = pr;

            if xl > 0 && solid[idx_l - 1] == 0 {
                let pm = prims[idx_l - 1];
                ql.rho += 0.5 * minmod(pl.rho - pm.rho, pr.rho - pl.rho);
                ql.u += 0.5 * minmod(pl.u - pm.u, pr.u - pl.u);
                ql.v += 0.5 * minmod(pl.v - pm.v, pr.v - pl.v);
                ql.w += 0.5 * minmod(pl.w - pm.w, pr.w - pl.w);
                ql.p += 0.5 * minmod(pl.p - pm.p, pr.p - pl.p);
            }
            if xr + 1 < nx && solid[idx_r + 1] == 0 {
                let pp = prims[idx_r + 1];
                qr.rho -= 0.5 * minmod(pr.rho - pl.rho, pp.rho - pr.rho);
                qr.u -= 0.5 * minmod(pr.u - pl.u, pp.u - pr.u);
                qr.v -= 0.5 * minmod(pr.v - pl.v, pp.v - pr.v);
                qr.w -= 0.5 * minmod(pr.w - pl.w, pp.w - pr.w);
                qr.p -= 0.5 * minmod(pr.p - pl.p, pp.p - pr.p);
            }
            let _ = (y, z);
            ql.rho = ql.rho.max(1e-5);
            ql.p = ql.p.max(1e-5);
            qr.rho = qr.rho.max(1e-5);
            qr.p = qr.p.max(1e-5);
            (ql, qr)
        };

        rhs.par_chunks_mut(nx * ny)
            .enumerate()
            .for_each(|(z, z_rhs)| {
                for y in 0..ny {
                    for x in 0..nx {
                        let idx = (z * ny + y) * nx + x;
                        if solid[idx] != 0 {
                            z_rhs[y * nx + x] = Cons::zero();
                            continue;
                        }
                        let pc = prims[idx];

                        // X-faces
                        let fx_l = if x == 0 {
                            let ghost = match cfg.bc {
                                CompressibleBc::SupersonicExternal => freestream,
                                CompressibleBc::ShockTube => pc,
                            };
                            hllc_flux_x(ghost, pc, gamma)
                        } else if solid[idx - 1] != 0 {
                            let ghost = Prim { u: -pc.u, ..pc };
                            hllc_flux_x(ghost, pc, gamma)
                        } else {
                            let (ql, qr) = muscl_x(idx - 1, idx);
                            hllc_flux_x(ql, qr, gamma)
                        };

                        let fx_r = if x + 1 == nx {
                            hllc_flux_x(pc, pc, gamma)
                        } else if solid[idx + 1] != 0 {
                            let ghost = Prim { u: -pc.u, ..pc };
                            hllc_flux_x(pc, ghost, gamma)
                        } else {
                            let (ql, qr) = muscl_x(idx, idx + 1);
                            hllc_flux_x(ql, qr, gamma)
                        };

                        // Y-faces
                        let fy_l = if y == 0 {
                            let ghost = Prim { v: -pc.v, ..pc };
                            hllc_flux_y(ghost, pc, gamma)
                        } else if solid[idx - nx] != 0 {
                            let ghost = Prim { v: -pc.v, ..pc };
                            hllc_flux_y(ghost, pc, gamma)
                        } else {
                            hllc_flux_y(prims[idx - nx], pc, gamma)
                        };

                        let fy_r = if y + 1 == ny {
                            let ghost = Prim { v: -pc.v, ..pc };
                            hllc_flux_y(pc, ghost, gamma)
                        } else if solid[idx + nx] != 0 {
                            let ghost = Prim { v: -pc.v, ..pc };
                            hllc_flux_y(pc, ghost, gamma)
                        } else {
                            hllc_flux_y(pc, prims[idx + nx], gamma)
                        };

                        // Z-faces
                        let stride_z = nx * ny;
                        let fz_l = if z == 0 {
                            let ghost = Prim { w: -pc.w, ..pc };
                            hllc_flux_z(ghost, pc, gamma)
                        } else if solid[idx - stride_z] != 0 {
                            let ghost = Prim { w: -pc.w, ..pc };
                            hllc_flux_z(ghost, pc, gamma)
                        } else {
                            hllc_flux_z(prims[idx - stride_z], pc, gamma)
                        };

                        let fz_r = if z + 1 == nz {
                            let ghost = Prim { w: -pc.w, ..pc };
                            hllc_flux_z(pc, ghost, gamma)
                        } else if solid[idx + stride_z] != 0 {
                            let ghost = Prim { w: -pc.w, ..pc };
                            hllc_flux_z(pc, ghost, gamma)
                        } else {
                            hllc_flux_z(pc, prims[idx + stride_z], gamma)
                        };

                        z_rhs[y * nx + x] = (fx_l - fx_r) * inv_dx
                            + (fy_l - fy_r) * inv_dy
                            + (fz_l - fz_r) * inv_dz;
                    }
                }
            });
    }

    pub fn total_mass(&self) -> f64 {
        self.u.iter().map(|c| c.rho as f64).sum()
    }

    pub fn snapshot_3d(&self) -> FieldSnapshot3D {
        let n = self.u.len();
        let gamma = self.config.gamma;
        let mut u = Vec::with_capacity(n);
        let mut v = Vec::with_capacity(n);
        let mut w = Vec::with_capacity(n);
        let mut speed = Vec::with_capacity(n);
        let mut rho = Vec::with_capacity(n);
        let mut pressure = Vec::with_capacity(n);

        for (i, &c) in self.u.iter().enumerate() {
            if self.config.solid_mask[i] != 0 {
                u.push(0.0);
                v.push(0.0);
                w.push(0.0);
                speed.push(0.0);
                rho.push(1.0);
                pressure.push(1.0 / gamma);
            } else {
                let p = cons_to_prim(c, gamma);
                u.push(p.u);
                v.push(p.v);
                w.push(p.w);
                speed.push((p.u * p.u + p.v * p.v + p.w * p.w).sqrt());
                rho.push(p.rho);
                pressure.push(p.p);
            }
        }

        FieldSnapshot3D {
            nx: self.config.nx,
            ny: self.config.ny,
            nz: self.config.nz,
            step: self.step,
            u,
            v,
            w,
            speed,
            rho,
            pressure,
            solid: self.config.solid_mask.clone(),
        }
    }

    pub fn mach_field(&self) -> Vec<f32> {
        let gamma = self.config.gamma;
        self.u
            .iter()
            .enumerate()
            .map(|(i, &c)| {
                if self.config.solid_mask[i] != 0 {
                    0.0
                } else {
                    let p = cons_to_prim(c, gamma);
                    let a = sound_speed(p, gamma);
                    (p.u * p.u + p.v * p.v + p.w * p.w).sqrt() / a.max(1e-6)
                }
            })
            .collect()
    }

    pub fn surface_cp(&self) -> SurfaceField3D {
        let snap = self.snapshot_3d();
        extract_surface_3d(
            &snap,
            self.config.lx,
            self.config.ly,
            self.config.lz,
            self.config.mach,
            self.config.ref_area_phys,
        )
    }
}
