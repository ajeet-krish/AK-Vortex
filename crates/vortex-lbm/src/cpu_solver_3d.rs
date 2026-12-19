use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use rayon::prelude::*;
use vortex_ir::{FieldSnapshot3D, SolverTelemetry};

use crate::config3d::{CaseMode3D, LbmConfig3D};
use crate::lattice3d::{
    feq3d, CX3, CY3, CZ3, NUM_DIRS_3D, OPPOSITE3, REFLECT_Y3, REFLECT_Z3, WEIGHTS3,
};

pub struct CpuLbmSolver3D {
    pub config: LbmConfig3D,
    pub step: u64,
    pub diverged: bool,
    f: Vec<f32>,
    f_next: Vec<f32>,
    u: Vec<f32>,
    v: Vec<f32>,
    w: Vec<f32>,
    rho: Vec<f32>,
    speed: Vec<f32>,
    prev_speed: Vec<f32>,
    last_cd: f32,
    last_cl: f32,
    cancel_flag: Arc<AtomicBool>,
}

impl CpuLbmSolver3D {
    pub fn new(config: LbmConfig3D) -> Self {
        Self::new_with_cancel(config, Arc::new(AtomicBool::new(false)))
    }

    /// Build a CPU solver sharing the caller's cancellation flag.
    pub fn new_with_cancel(config: LbmConfig3D, cancel_flag: Arc<AtomicBool>) -> Self {
        crate::budget::ensure_safe_global_thread_pool();
        let n_cells = (config.nx as usize) * (config.ny as usize) * (config.nz as usize);
        let mut f = vec![0.0f32; n_cells * NUM_DIRS_3D];
        let mut u = vec![0.0f32; n_cells];
        let v = vec![0.0f32; n_cells];
        let w = vec![0.0f32; n_cells];
        let rho = vec![1.0f32; n_cells];
        let mut speed = vec![0.0f32; n_cells];

        for idx in 0..n_cells {
            let ux = if config.mode == CaseMode3D::ExternalFlow
                && !config.initial_rest
                && !config.internal_flow
                && config.solid_mask[idx] == 0
            {
                config.u_inflow
            } else {
                0.0
            };
            u[idx] = ux;
            speed[idx] = ux.abs();
            for i in 0..NUM_DIRS_3D {
                f[i * n_cells + idx] = feq3d(i, 1.0, ux, 0.0, 0.0);
            }
        }

        Self {
            config,
            step: 0,
            diverged: false,
            f_next: f.clone(),
            f,
            u,
            v,
            w,
            rho,
            prev_speed: speed.clone(),
            speed,
            last_cd: 0.0,
            last_cl: 0.0,
            cancel_flag,
        }
    }

    pub fn cancel_token(&self) -> Arc<AtomicBool> {
        self.cancel_flag.clone()
    }

    pub fn cancelled(&self) -> bool {
        self.cancel_flag.load(Ordering::Relaxed)
    }

    pub fn request_cancel(&self) {
        self.cancel_flag.store(true, Ordering::Relaxed);
    }

    pub fn clear_cancel(&self) {
        self.cancel_flag.store(false, Ordering::Relaxed);
    }

    pub fn total_mass(&self) -> f64 {
        self.rho
            .iter()
            .zip(self.config.solid_mask.iter())
            .filter(|(_, &s)| s == 0)
            .map(|(&r, _)| r as f64)
            .sum()
    }

    pub fn step(&mut self, n_steps: u32) -> SolverTelemetry {
        if self.diverged {
            return self.telemetry(0.0);
        }

        let mut residual = 0.0f32;
        for _ in 0..n_steps {
            if self.cancel_flag.load(Ordering::Relaxed) {
                break;
            }
            self.step_once();
            self.step += 1;

            if self.speed.iter().any(|s| !s.is_finite() || *s > 0.6) {
                self.diverged = true;
                break;
            }
        }

        if !self.diverged {
            let mut diff_sq = 0.0f64;
            let mut norm_sq = 0.0f64;
            for (s_new, s_old) in self.speed.iter().zip(self.prev_speed.iter()) {
                let d = (*s_new - *s_old) as f64;
                diff_sq += d * d;
                norm_sq += (*s_new as f64) * (*s_new as f64);
            }
            residual = if norm_sq > 1e-12 {
                (diff_sq / norm_sq).sqrt() as f32
            } else {
                0.0
            };
            self.prev_speed.copy_from_slice(&self.speed);
            self.compute_forces();
        }

        self.telemetry(residual)
    }

    fn step_once(&mut self) {
        let nx = self.config.nx as usize;
        let ny = self.config.ny as usize;
        let nz = self.config.nz as usize;
        let n_cells = nx * ny * nz;
        let u_in = self.config.u_inflow;
        let tau = self.config.tau;
        let use_les = self.config.use_les;
        let cs = self.config.cs_smagorinsky;
        let is_cavity = self.config.mode == CaseMode3D::LidCavity;
        let free_slip_sides = self.config.free_slip_sides;
        let omega_max = self.config.omega_max;
        let internal_flow = self.config.internal_flow;

        let f_in = &self.f;
        let solid = &self.config.solid_mask;
        let bouzidi_q = &self.config.bouzidi_q;

        // Per-cell output packed into a temporary Vec<(idx_unused, [f32; 4], [f32; 19])>
        // would allocate per step; instead compute into macro + f_next slices.
        let mut macro_out = vec![[0.0f32; 4]; n_cells];
        let f_next = &mut self.f_next;

        // Parallelize over z-y rows and write directly? Since f_next is SoA (19 * n_cells),
        // writing across 19 strided planes in parallel would require unsafe or split.
        // Instead compute each cell's post-collision 19 values in parallel by z-slice
        // into a flat AoS scratch buffer, or scatter in a tight loop. Even cleaner:
        // compute per-cell post-collision AoS in parallel, then scatter to SoA.
        let mut aos_out = vec![0.0f32; n_cells * NUM_DIRS_3D];

        aos_out
            .par_chunks_mut(NUM_DIRS_3D)
            .zip(macro_out.par_iter_mut())
            .enumerate()
            .for_each(|(idx, (cell_out, mac_out))| {
                if solid[idx] != 0 {
                    *mac_out = [0.0, 0.0, 0.0, 1.0];
                    for i in 0..NUM_DIRS_3D {
                        cell_out[i] = f_in[i * n_cells + idx];
                    }
                    return;
                }

                let z = idx / (nx * ny);
                let rem = idx % (nx * ny);
                let y = rem / nx;
                let x = rem % nx;

                let mut pop = [0.0f32; NUM_DIRS_3D];
                for i in 0..NUM_DIRS_3D {
                    let sx = x as i32 - CX3[i];
                    let sy = y as i32 - CY3[i];
                    let sz = z as i32 - CZ3[i];

                    if is_cavity {
                        if sy >= ny as i32 {
                            pop[i] = f_in[OPPOSITE3[i] * n_cells + idx]
                                + 6.0 * WEIGHTS3[i] * (CX3[i] as f32) * u_in;
                        } else if sx < 0 || sx >= nx as i32 || sy < 0 || sz < 0 || sz >= nz as i32 {
                            pop[i] = f_in[OPPOSITE3[i] * n_cells + idx];
                        } else {
                            let sidx = ((sz as usize) * ny + (sy as usize)) * nx + (sx as usize);
                            if solid[sidx] != 0 {
                                let q = bouzidi_q[i * n_cells + idx];
                                if q > 0.0 {
                                    let fx = x as i32 + CX3[i];
                                    let fy = y as i32 + CY3[i];
                                    let fz = z as i32 + CZ3[i];
                                    if fx >= 0
                                        && fx < nx as i32
                                        && fy >= 0
                                        && fy < ny as i32
                                        && fz >= 0
                                        && fz < nz as i32
                                    {
                                        let fidx = ((fz as usize) * ny + (fy as usize)) * nx
                                            + (fx as usize);
                                        if solid[fidx] == 0 {
                                            if q < 0.5 {
                                                pop[i] =
                                                    (2.0 * q * f_in[OPPOSITE3[i] * n_cells + idx]
                                                        + (1.0 - 2.0 * q)
                                                            * f_in[OPPOSITE3[i] * n_cells + fidx])
                                                        .max(0.0);
                                            } else {
                                                pop[i] = ((0.5 / q)
                                                    * f_in[OPPOSITE3[i] * n_cells + idx]
                                                    + ((2.0 * q - 1.0) / (2.0 * q))
                                                        * f_in[i * n_cells + idx])
                                                    .max(0.0);
                                            }
                                        } else {
                                            pop[i] = f_in[OPPOSITE3[i] * n_cells + idx];
                                        }
                                    } else {
                                        pop[i] = f_in[OPPOSITE3[i] * n_cells + idx];
                                    }
                                } else {
                                    pop[i] = f_in[OPPOSITE3[i] * n_cells + idx];
                                }
                            } else {
                                pop[i] = f_in[i * n_cells + sidx];
                            }
                        }
                    } else if sx < 0 {
                        if internal_flow {
                            let mut rc = 0.0f32;
                            for k in 0..NUM_DIRS_3D {
                                rc += f_in[k * n_cells + idx];
                            }
                            pop[i] = feq3d(i, rc.max(0.5), u_in, 0.0, 0.0);
                        } else {
                            pop[i] = feq3d(i, 1.0, u_in, 0.0, 0.0);
                        }
                    } else if sx >= nx as i32 {
                        if internal_flow {
                            let mut rc = 0.0f32;
                            let mut ux_c = 0.0f32;
                            let mut uy_c = 0.0f32;
                            let mut uz_c = 0.0f32;
                            for k in 0..NUM_DIRS_3D {
                                let fk = f_in[k * n_cells + idx];
                                rc += fk;
                                ux_c += fk * (CX3[k] as f32);
                                uy_c += fk * (CY3[k] as f32);
                                uz_c += fk * (CZ3[k] as f32);
                            }
                            let inv = if rc > 1e-6 { 1.0 / rc } else { 1.0 };
                            pop[i] = feq3d(i, 1.0, ux_c * inv, uy_c * inv, uz_c * inv);
                        } else {
                            let ex_idx = (z * ny + y) * nx + (nx - 2);
                            pop[i] = f_in[i * n_cells + ex_idx];
                        }
                    } else if sy < 0 || sy >= ny as i32 {
                        if free_slip_sides {
                            pop[i] = f_in[REFLECT_Y3[i] * n_cells + idx];
                        } else {
                            pop[i] = f_in[OPPOSITE3[i] * n_cells + idx];
                        }
                    } else if sz < 0 || sz >= nz as i32 {
                        if free_slip_sides {
                            pop[i] = f_in[REFLECT_Z3[i] * n_cells + idx];
                        } else {
                            pop[i] = f_in[OPPOSITE3[i] * n_cells + idx];
                        }
                    } else {
                        let sidx = ((sz as usize) * ny + (sy as usize)) * nx + (sx as usize);
                        if solid[sidx] != 0 {
                            let q = bouzidi_q[i * n_cells + idx];
                            if q > 0.0 {
                                let fx = x as i32 + CX3[i];
                                let fy = y as i32 + CY3[i];
                                let fz = z as i32 + CZ3[i];
                                if fx >= 0
                                    && fx < nx as i32
                                    && fy >= 0
                                    && fy < ny as i32
                                    && fz >= 0
                                    && fz < nz as i32
                                {
                                    let fidx =
                                        ((fz as usize) * ny + (fy as usize)) * nx + (fx as usize);
                                    if solid[fidx] == 0 {
                                        if q < 0.5 {
                                            pop[i] = (2.0 * q * f_in[OPPOSITE3[i] * n_cells + idx]
                                                + (1.0 - 2.0 * q)
                                                    * f_in[OPPOSITE3[i] * n_cells + fidx])
                                                .max(0.0);
                                        } else {
                                            pop[i] = ((0.5 / q)
                                                * f_in[OPPOSITE3[i] * n_cells + idx]
                                                + ((2.0 * q - 1.0) / (2.0 * q))
                                                    * f_in[i * n_cells + idx])
                                                .max(0.0);
                                        }
                                    } else {
                                        pop[i] = f_in[OPPOSITE3[i] * n_cells + idx];
                                    }
                                } else {
                                    pop[i] = f_in[OPPOSITE3[i] * n_cells + idx];
                                }
                            } else {
                                pop[i] = f_in[OPPOSITE3[i] * n_cells + idx];
                            }
                        } else {
                            pop[i] = f_in[i * n_cells + sidx];
                        }
                    }
                }

                let mut r = 0.0f32;
                let mut ux = 0.0f32;
                let mut uy = 0.0f32;
                let mut uz = 0.0f32;
                for i in 0..NUM_DIRS_3D {
                    r += pop[i];
                    ux += pop[i] * (CX3[i] as f32);
                    uy += pop[i] * (CY3[i] as f32);
                    uz += pop[i] * (CZ3[i] as f32);
                }
                let inv_r = if r > 1e-6 { 1.0 / r } else { 1.0 };
                ux *= inv_r;
                uy *= inv_r;
                uz *= inv_r;
                *mac_out = [ux, uy, uz, r];

                // Regularized LBM collision
                let mut pxx = 0.0f32;
                let mut pyy = 0.0f32;
                let mut pzz = 0.0f32;
                let mut pxy = 0.0f32;
                let mut pxz = 0.0f32;
                let mut pyz = 0.0f32;
                let mut eq_arr = [0.0f32; NUM_DIRS_3D];

                for i in 0..NUM_DIRS_3D {
                    let fe = feq3d(i, r, ux, uy, uz);
                    eq_arr[i] = fe;
                    let fneq = pop[i] - fe;
                    let cx = CX3[i] as f32;
                    let cy = CY3[i] as f32;
                    let cz = CZ3[i] as f32;
                    pxx += fneq * cx * cx;
                    pyy += fneq * cy * cy;
                    pzz += fneq * cz * cz;
                    pxy += fneq * cx * cy;
                    pxz += fneq * cx * cz;
                    pyz += fneq * cy * cz;
                }

                let tau_eff = if use_les {
                    let pi_norm = (pxx * pxx
                        + pyy * pyy
                        + pzz * pzz
                        + 2.0 * (pxy * pxy + pxz * pxz + pyz * pyz))
                        .sqrt();
                    0.5 * (tau
                        + (tau * tau
                            + 18.0 * std::f32::consts::SQRT_2 * cs * cs * pi_norm / r.max(1e-6))
                        .sqrt())
                } else {
                    tau
                };
                let omega = (1.0 / tau_eff).clamp(0.05, omega_max);
                let one_minus_omega = 1.0 - omega;

                for i in 0..NUM_DIRS_3D {
                    let cx = CX3[i] as f32;
                    let cy = CY3[i] as f32;
                    let cz = CZ3[i] as f32;
                    let f1 = 4.5
                        * WEIGHTS3[i]
                        * ((cx * cx - 1.0 / 3.0) * pxx
                            + (cy * cy - 1.0 / 3.0) * pyy
                            + (cz * cz - 1.0 / 3.0) * pzz
                            + 2.0 * cx * cy * pxy
                            + 2.0 * cx * cz * pxz
                            + 2.0 * cy * cz * pyz);
                    cell_out[i] = eq_arr[i] + one_minus_omega * f1;
                }
            });

        for idx in 0..n_cells {
            let [ux, uy, uz, r] = macro_out[idx];
            self.u[idx] = ux;
            self.v[idx] = uy;
            self.w[idx] = uz;
            self.rho[idx] = r;
            self.speed[idx] = (ux * ux + uy * uy + uz * uz).sqrt();
            let base = idx * NUM_DIRS_3D;
            for i in 0..NUM_DIRS_3D {
                f_next[i * n_cells + idx] = aos_out[base + i];
            }
        }

        std::mem::swap(&mut self.f, &mut self.f_next);
    }

    fn compute_forces(&mut self) {
        if self.config.mode == CaseMode3D::LidCavity {
            self.last_cd = 0.0;
            self.last_cl = 0.0;
            return;
        }

        let nx = self.config.nx as usize;
        let ny = self.config.ny as usize;
        let nz = self.config.nz as usize;
        let n_cells = nx * ny * nz;
        let solid = &self.config.solid_mask;

        let mut fx = 0.0f64;
        let mut fy = 0.0f64;

        for z in 1..nz.saturating_sub(1) {
            for y in 1..ny.saturating_sub(1) {
                for x in 1..nx.saturating_sub(1) {
                    let idx = (z * ny + y) * nx + x;
                    if solid[idx] != 0 {
                        continue;
                    }
                    for i in 1..NUM_DIRS_3D {
                        let tx = x as i32 + CX3[i];
                        let ty = y as i32 + CY3[i];
                        let tz = z as i32 + CZ3[i];
                        if tx >= 0
                            && tx < nx as i32
                            && ty >= 0
                            && ty < ny as i32
                            && tz >= 0
                            && tz < nz as i32
                        {
                            let nidx = ((tz as usize) * ny + (ty as usize)) * nx + (tx as usize);
                            if solid[nidx] != 0 {
                                let f_post = self.f[i * n_cells + idx] as f64;
                                fx += 2.0 * f_post * (CX3[i] as f64);
                                fy += 2.0 * f_post * (CY3[i] as f64);
                            }
                        }
                    }
                }
            }
        }

        let dyn_p =
            0.5 * (self.config.u_inflow as f64).powi(2) * (self.config.ref_area as f64).max(1.0);
        self.last_cd = (fx / dyn_p) as f32;
        self.last_cl = (fy / dyn_p) as f32;
    }

    fn telemetry(&self, residual: f32) -> SolverTelemetry {
        let max_speed = self.speed.iter().copied().fold(0.0f32, f32::max);
        SolverTelemetry {
            step: self.step,
            max_speed,
            residual,
            cd: self.last_cd,
            cl: self.last_cl,
            diverged: self.diverged,
            backend: "CPU-LBM-3D (rayon)".to_string(),
        }
    }

    pub fn snapshot_3d(&self) -> FieldSnapshot3D {
        let pressure = self.rho.iter().map(|&r| (r - 1.0) / 3.0).collect();
        FieldSnapshot3D {
            nx: self.config.nx,
            ny: self.config.ny,
            nz: self.config.nz,
            step: self.step,
            u: self.u.clone(),
            v: self.v.clone(),
            w: self.w.clone(),
            speed: self.speed.clone(),
            rho: self.rho.clone(),
            pressure,
            solid: self.config.solid_mask.clone(),
        }
    }
}
