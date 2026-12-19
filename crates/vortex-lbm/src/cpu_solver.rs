use rayon::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use vortex_ir::{FieldSnapshot, InletProfile, SolverTelemetry};

use crate::config::{CaseMode, LbmConfig};
use crate::lattice::{feq, MrtParams, CX, CY, NUM_DIRS, OPPOSITE, WEIGHTS};

pub struct CpuLbmSolver {
    pub config: LbmConfig,
    f: Vec<f32>,
    f_next: Vec<f32>,
    u: Vec<f32>,
    v: Vec<f32>,
    rho: Vec<f32>,
    prev_speed: Vec<f32>,
    initial_mass: f64,
    pub step: u64,
    pub diverged: bool,
    cancel: Arc<AtomicBool>,
}

impl CpuLbmSolver {
    pub fn new(config: LbmConfig) -> Self {
        Self::new_with_cancel(config, Arc::new(AtomicBool::new(false)))
    }

    /// Build a CPU solver sharing the caller's cancellation flag.
    pub fn new_with_cancel(config: LbmConfig, cancel: Arc<AtomicBool>) -> Self {
        crate::budget::ensure_safe_global_thread_pool();
        let n_cells = (config.nx * config.ny) as usize;
        let mut f = vec![0.0f32; n_cells * NUM_DIRS];
        let u = vec![0.0f32; n_cells];
        let v = vec![0.0f32; n_cells];
        let rho = vec![1.0f32; n_cells];
        let prev_speed = vec![0.0f32; n_cells];

        for idx in 0..n_cells {
            let ux = if config.mode == CaseMode::ChannelFlow && config.solid_mask[idx] == 0 {
                config.u_inflow
            } else {
                0.0
            };
            for i in 0..NUM_DIRS {
                f[idx * NUM_DIRS + i] = feq(i, 1.0, ux, 0.0);
            }
        }

        let f_next = f.clone();
        let initial_mass = config
            .solid_mask
            .iter()
            .filter(|&&s| s == 0)
            .count() as f64;
        Self {
            config,
            f,
            f_next,
            u,
            v,
            rho,
            prev_speed,
            initial_mass,
            step: 0,
            diverged: false,
            cancel,
        }
    }

    pub fn total_mass(&self) -> f64 {
        self.rho
            .iter()
            .enumerate()
            .filter(|(idx, _)| self.config.solid_mask[*idx] == 0)
            .map(|(_, &r)| r as f64)
            .sum()
    }

    pub fn cancel_token(&self) -> Arc<AtomicBool> {
        self.cancel.clone()
    }

    pub fn request_cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    pub fn clear_cancel(&self) {
        self.cancel.store(false, Ordering::Relaxed);
    }

    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    pub fn step(&mut self, n_steps: u32) -> SolverTelemetry {
        let nx = self.config.nx as usize;
        let ny = self.config.ny as usize;
        let n_cells = nx * ny;
        let mrt_base = MrtParams::from_tau(self.config.tau);
        let u_in = self.config.u_inflow;
        let use_les = self.config.use_les;
        let cs = self.config.cs_smagorinsky;
        let tau_0 = self.config.tau;
        let mut last_fx = 0.0f32;
        let mut last_fy = 0.0f32;
        let mut diff_sq = 0.0f64;
        let mut norm_sq = 0.0f64;
        let mut max_speed = 0.0f32;
        let mut diverged = self.diverged;
        let start_step = self.step;
        // Only the tail of the call is averaged, so residual describes how much
        // the field is still moving at the end rather than the startup transient.
        let tail_from = start_step + u64::from(n_steps.saturating_sub(n_steps.min(2000)));

        for _ in 0..n_steps {
            if self.diverged || self.cancel.load(Ordering::Relaxed) {
                break;
            }

            // 1. Parallel pull-streaming + MRT collision
            {
                let solid = &self.config.solid_mask;
                let f_in = &self.f;
                let f_out = &mut self.f_next;
                let u_buf = &mut self.u;
                let v_buf = &mut self.v;
                let rho_buf = &mut self.rho;

                f_out
                    .par_chunks_mut(NUM_DIRS)
                    .zip(u_buf.par_iter_mut())
                    .zip(v_buf.par_iter_mut())
                    .zip(rho_buf.par_iter_mut())
                    .enumerate()
                    .for_each(|(idx, (((cell_out, u_cell), v_cell), rho_cell))| {
                        let x = idx % nx;
                        let y = idx / nx;

                        if solid[idx] != 0 {
                            *u_cell = 0.0;
                            *v_cell = 0.0;
                            *rho_cell = 1.0;
                            for i in 0..NUM_DIRS {
                                cell_out[i] = f_in[idx * NUM_DIRS + i];
                            }
                            return;
                        }

                        // Pull populations from neighbors (with half-way bounce-back on solid/walls)
                        let mut pop = [0.0f32; NUM_DIRS];
                        for i in 0..NUM_DIRS {
                            let sx = x as i32 - CX[i];
                            let sy = y as i32 - CY[i];
                            if sx >= 0 && sx < nx as i32 && sy >= 0 && sy < ny as i32 {
                                let sidx = (sy as usize) * nx + (sx as usize);
                                if solid[sidx] != 0 {
                                    pop[i] = f_in[idx * NUM_DIRS + OPPOSITE[i]];
                                } else {
                                    pop[i] = f_in[sidx * NUM_DIRS + i];
                                }
                            } else {
                                pop[i] = f_in[idx * NUM_DIRS + OPPOSITE[i]];
                            }
                        }

                        // Macroscopic quantities
                        let mut r = 0.0f32;
                        let mut ux = 0.0f32;
                        let mut uy = 0.0f32;
                        for i in 0..NUM_DIRS {
                            r += pop[i];
                            ux += pop[i] * (CX[i] as f32);
                            uy += pop[i] * (CY[i] as f32);
                        }
                        let inv_r = if r > 1e-6 { 1.0 / r } else { 1.0 };
                        ux *= inv_r;
                        uy *= inv_r;

                        *rho_cell = r;
                        *u_cell = ux;
                        *v_cell = uy;

                        // Optional Smagorinsky LES effective shear rate
                        let mut s_shear = mrt_base.s_shear;
                        if use_les {
                            let mut pxx = 0.0f32;
                            let mut pyy = 0.0f32;
                            let mut pxy = 0.0f32;
                            for i in 0..NUM_DIRS {
                                let fneq = pop[i] - feq(i, r, ux, uy);
                                let cx = CX[i] as f32;
                                let cy = CY[i] as f32;
                                pxx += cx * cx * fneq;
                                pyy += cy * cy * fneq;
                                pxy += cx * cy * fneq;
                            }
                            let q = (pxx * pxx + pyy * pyy + 2.0 * pxy * pxy).sqrt();
                            let tau_eff = 0.5
                                * (tau_0
                                    + (tau_0 * tau_0 + 18.0 * cs * cs * q / r.max(0.1)).sqrt());
                            s_shear = (1.0 / tau_eff.max(0.505)).clamp(0.5, 1.99);
                        }

                        // d'Humieres D2Q9 MRT collision
                        let m = to_moments(&pop);
                        let uu = ux * ux + uy * uy;
                        let meq = [
                            r,
                            r * (-2.0 + 3.0 * uu),
                            r * (1.0 - 3.0 * uu),
                            r * ux,
                            -r * ux,
                            r * uy,
                            -r * uy,
                            r * (ux * ux - uy * uy),
                            r * ux * uy,
                        ];
                        let s = [
                            0.0,
                            mrt_base.s_bulk,
                            mrt_base.s_bulk,
                            0.0,
                            mrt_base.s_normal,
                            0.0,
                            mrt_base.s_normal,
                            s_shear,
                            s_shear,
                        ];
                        let mut m_post = [0.0f32; NUM_DIRS];
                        for k in 0..NUM_DIRS {
                            m_post[k] = m[k] - s[k] * (m[k] - meq[k]);
                        }
                        let post = to_populations(&m_post);
                        cell_out.copy_from_slice(&post);
                    });
            }

            std::mem::swap(&mut self.f, &mut self.f_next);

            // 2. Boundary conditions
            match self.config.mode {
                CaseMode::LidCavity => {
                    self.apply_cavity_bcs(u_in);
                }
                CaseMode::ChannelFlow => {
                    self.apply_channel_bcs(u_in);
                }
            }

            // 3. Force integration on solid obstacles (momentum exchange)
            let (fx, fy) = self.compute_obstacle_forces();
            last_fx = fx;
            last_fy = fy;
            self.step += 1;

            // Track divergence, peak speed and convergence every timestep so a
            // diverging run stops on the step it breaks, and a single large
            // step() call still reports a meaningful residual.
            for idx in 0..n_cells {
                if self.config.solid_mask[idx] != 0 {
                    self.prev_speed[idx] = 0.0;
                    continue;
                }
                let spd = (self.u[idx] * self.u[idx] + self.v[idx] * self.v[idx]).sqrt();
                if !spd.is_finite() || !self.rho[idx].is_finite() || spd > 0.65 {
                    diverged = true;
                }
                if spd > max_speed {
                    max_speed = spd;
                }
                let d = (spd - self.prev_speed[idx]) as f64;
                if self.step > tail_from {
                    diff_sq += d * d;
                    norm_sq += (spd as f64) * (spd as f64);
                }
                self.prev_speed[idx] = spd;
            }
            self.diverged = diverged;
        }

        // Explicit global mass correction for confined channel flows: the
        // open outlet can accumulate a small net mass error over long runs.
        // Every 50 steps rescale the fluid populations by the ratio of target
        // to current mass. Scaling all populations multiplies density and
        // momentum equally, so velocities are unchanged.
        if !diverged
            && self.config.mode == CaseMode::ChannelFlow
            && self.step % 50 == 0
            && self.initial_mass > 0.0
        {
            let nx = self.config.nx as usize;
            let ny = self.config.ny as usize;
            let n = nx * ny;
            let mut mass = 0.0f64;
            for idx in 0..n {
                if self.config.solid_mask[idx] != 0 {
                    continue;
                }
                let base = idx * NUM_DIRS;
                for i in 0..NUM_DIRS {
                    mass += self.f[base + i] as f64;
                }
            }
            if mass > 1e-9 {
                let scale = (self.initial_mass / mass) as f32;
                if scale.is_finite() && scale > 0.0 {
                    for idx in 0..n {
                        if self.config.solid_mask[idx] != 0 {
                            continue;
                        }
                        let base = idx * NUM_DIRS;
                        for i in 0..NUM_DIRS {
                            self.f[base + i] *= scale;
                        }
                        if self.rho[idx].is_finite() {
                            self.rho[idx] *= scale;
                        }
                    }
                }
            }
        }

        let residual = if norm_sq > 1e-18 {
            (diff_sq / norm_sq).sqrt() as f32
        } else {
            0.0
        };
        let denom = (0.5 * u_in * u_in * self.config.char_length).max(1e-6);
        let cd = last_fx / denom;
        let cl = last_fy / denom;

        SolverTelemetry {
            step: self.step,
            max_speed,
            residual,
            cd,
            cl,
            diverged,
            backend: "CPU-LBM (rayon)".to_string(),
        }
    }

    fn apply_cavity_bcs(&mut self, u_lid: f32) {
        let nx = self.config.nx as usize;
        let ny = self.config.ny as usize;

        // North moving lid (y = ny - 1). Matches the validated C++ enforce_lid():
        // take the density from the current node populations, then prescribe the
        // whole node as equilibrium at (u_lid, 0).
        let y_top = ny - 1;
        for x in 0..nx {
            let idx = y_top * nx + x;
            let base = idx * NUM_DIRS;
            let mut r = 0.0f32;
            for i in 0..NUM_DIRS {
                r += self.f[base + i];
            }
            for i in 0..NUM_DIRS {
                self.f[base + i] = feq(i, r, u_lid, 0.0);
            }
            self.u[idx] = u_lid;
            self.v[idx] = 0.0;
            self.rho[idx] = r;
        }

        // West, East, South no-slip walls (equilibrium at u=0, v=0)
        for y in 0..ny - 1 {
            for x in [0, nx - 1] {
                let idx = y * nx + x;
                for i in 0..NUM_DIRS {
                    self.f[idx * NUM_DIRS + i] = WEIGHTS[i] * self.rho[idx];
                }
                self.u[idx] = 0.0;
                self.v[idx] = 0.0;
            }
        }
        for x in 0..nx {
            let idx = x;
            for i in 0..NUM_DIRS {
                self.f[idx * NUM_DIRS + i] = WEIGHTS[i] * self.rho[idx];
            }
            self.u[idx] = 0.0;
            self.v[idx] = 0.0;
        }
    }

    fn apply_channel_bcs(&mut self, u_in: f32) {
        let nx = self.config.nx as usize;
        let ny = self.config.ny as usize;

        // West Zou-He velocity inlet (x = 0). A parabolic profile spans the open
        // channel from the first fluid row to the opposite wall, matching the
        // legacy solver; a uniform profile applies u_in everywhere.
        let parabolic = matches!(self.config.inlet_profile, InletProfile::Parabolic);
        let mut y_start = 1usize;
        if parabolic {
            while y_start + 1 < ny && self.config.solid_mask[y_start * nx] != 0 {
                y_start += 1;
            }
        }
        let h = (ny - 1 - y_start) as f32;
        for y in 1..ny - 1 {
            let idx = y * nx;
            if self.config.solid_mask[idx] != 0 {
                continue;
            }
            let u_local = if parabolic && h > 0.0 && y >= y_start {
                let yy = (y - y_start) as f32;
                (u_in * 4.0 * yy * (h - yy) / (h * h)).max(0.0)
            } else {
                u_in
            };
            let base = idx * NUM_DIRS;
            let r = (self.f[base]
                + self.f[base + 2]
                + self.f[base + 4]
                + 2.0 * (self.f[base + 3] + self.f[base + 6] + self.f[base + 7]))
                / (1.0 - u_local).max(0.1);
            self.f[base + 1] = self.f[base + 3] + (2.0 / 3.0) * r * u_local;
            self.f[base + 5] = self.f[base + 7] - 0.5 * (self.f[base + 2] - self.f[base + 4])
                + (1.0 / 6.0) * r * u_local;
            self.f[base + 8] = self.f[base + 6]
                + 0.5 * (self.f[base + 2] - self.f[base + 4])
                + (1.0 / 6.0) * r * u_local;
            self.u[idx] = u_local;
            self.v[idx] = 0.0;
            self.rho[idx] = r;
        }

        // East outlet (x = nx - 1). Non-equilibrium extrapolation: take the
        // interior neighbour state (density and velocity) and extend it to the
        // boundary, replacing the incoming directions (3, 6, 7) with their
        // equilibrium value plus the neighbour's non-equilibrium part. This
        // replaces the old copy of incoming populations from nx-2, which added
        // 13 percent mass on the step case and 55 percent on the orifice.
        for y in 1..ny - 1 {
            let idx = y * nx + (nx - 1);
            if self.config.solid_mask[idx] != 0 {
                continue;
            }
            let base = idx * NUM_DIRS;
            let nb = (idx - 1) * NUM_DIRS;
            let mut rn = 0.0f32;
            let mut un = 0.0f32;
            let mut vn = 0.0f32;
            for i in 0..NUM_DIRS {
                let fv = self.f[nb + i];
                rn += fv;
                un += fv * (CX[i] as f32);
                vn += fv * (CY[i] as f32);
            }
            let inv = if rn > 1e-6 { 1.0 / rn } else { 1.0 };
            un *= inv;
            vn *= inv;
            let u_b = un.clamp(-0.5, 0.5);
            for &i in &[3usize, 6, 7] {
                self.f[base + i] = feq(i, rn, u_b, 0.0) + (self.f[nb + i] - feq(i, rn, un, vn));
            }
            self.u[idx] = u_b;
            self.v[idx] = 0.0;
            self.rho[idx] = rn;
        }

        // North and South boundaries. External-flow cases keep the free-slip
        // treatment so the far field does not add artificial blockage; confined
        // internal cases (backward-facing step, orifice) need a true no-slip wall
        // so wall shear, separation and reattachment are physically meaningful.
        if self.config.no_slip_walls {
            // No override. Streaming already applies standard bounce-back at the
            // domain boundaries, which reproduces a no-slip wall; the legacy
            // solver relies on the same mechanism for the confined channel cases.
            for y in [0, ny - 1] {
                for x in 0..nx {
                    let idx = y * nx + x;
                    if self.config.solid_mask[idx] != 0 {
                        continue;
                    }
                    self.v[idx] = 0.0;
                }
            }
        } else {
            for x in 0..nx {
                let s_idx = x;
                let n_idx = (ny - 1) * nx + x;
                self.f[s_idx * NUM_DIRS + 2] = self.f[s_idx * NUM_DIRS + 4];
                self.f[s_idx * NUM_DIRS + 5] = self.f[s_idx * NUM_DIRS + 8];
                self.f[s_idx * NUM_DIRS + 6] = self.f[s_idx * NUM_DIRS + 7];
                self.v[s_idx] = 0.0;

                self.f[n_idx * NUM_DIRS + 4] = self.f[n_idx * NUM_DIRS + 2];
                self.f[n_idx * NUM_DIRS + 7] = self.f[n_idx * NUM_DIRS + 6];
                self.f[n_idx * NUM_DIRS + 8] = self.f[n_idx * NUM_DIRS + 5];
                self.v[n_idx] = 0.0;
            }
        }
    }

    fn compute_obstacle_forces(&self) -> (f32, f32) {
        let nx = self.config.nx as usize;
        let ny = self.config.ny as usize;
        let solid = &self.config.solid_mask;
        let mut fx = 0.0f32;
        let mut fy = 0.0f32;

        for y in 1..ny - 1 {
            for x in 1..nx - 1 {
                let idx = y * nx + x;
                if solid[idx] != 0 {
                    continue;
                }
                for i in 1..NUM_DIRS {
                    let sx = (x as i32 + CX[i]) as usize;
                    let sy = (y as i32 + CY[i]) as usize;
                    let nidx = sy * nx + sx;
                    if solid[nidx] != 0 {
                        let pop = self.f[idx * NUM_DIRS + i];
                        fx += 2.0 * pop * (CX[i] as f32);
                        fy += 2.0 * pop * (CY[i] as f32);
                    }
                }
            }
        }
        (fx, fy)
    }

    pub fn snapshot(&self) -> FieldSnapshot {
        let nx = self.config.nx as usize;
        let ny = self.config.ny as usize;
        let n_cells = nx * ny;

        let mut speed = vec![0.0f32; n_cells];
        let mut pressure = vec![0.0f32; n_cells];
        let mut vorticity = vec![0.0f32; n_cells];

        for idx in 0..n_cells {
            if self.config.solid_mask[idx] == 0 {
                speed[idx] = (self.u[idx] * self.u[idx] + self.v[idx] * self.v[idx]).sqrt();
                pressure[idx] = (self.rho[idx] - 1.0) / 3.0;
            }
        }

        for y in 1..ny - 1 {
            for x in 1..nx - 1 {
                let idx = y * nx + x;
                if self.config.solid_mask[idx] != 0 {
                    continue;
                }
                let dv_dx = 0.5 * (self.v[idx + 1] - self.v[idx - 1]);
                let du_dy = 0.5 * (self.u[(y + 1) * nx + x] - self.u[(y - 1) * nx + x]);
                vorticity[idx] = dv_dx - du_dy;
            }
        }

        FieldSnapshot {
            nx: self.config.nx,
            ny: self.config.ny,
            step: self.step,
            u: self.u.clone(),
            v: self.v.clone(),
            speed,
            rho: self.rho.clone(),
            pressure,
            vorticity,
            solid: self.config.solid_mask.clone(),
        }
    }
}

#[inline]
fn to_moments(f: &[f32; 9]) -> [f32; 9] {
    let f0 = f[0];
    let f1 = f[1];
    let f2 = f[2];
    let f3 = f[3];
    let f4 = f[4];
    let f5 = f[5];
    let f6 = f[6];
    let f7 = f[7];
    let f8 = f[8];

    let sum_ax = f1 + f2 + f3 + f4;
    let sum_diag = f5 + f6 + f7 + f8;
    [
        f0 + sum_ax + sum_diag,
        -4.0 * f0 - sum_ax + 2.0 * sum_diag,
        4.0 * f0 - 2.0 * sum_ax + sum_diag,
        f1 - f3 + f5 - f6 - f7 + f8,
        -2.0 * (f1 - f3) + f5 - f6 - f7 + f8,
        f2 - f4 + f5 + f6 - f7 - f8,
        -2.0 * (f2 - f4) + f5 + f6 - f7 - f8,
        (f1 + f3) - (f2 + f4),
        f5 - f6 + f7 - f8,
    ]
}

#[inline]
fn to_populations(m: &[f32; 9]) -> [f32; 9] {
    let m0 = m[0];
    let m1 = m[1];
    let m2 = m[2];
    let m3 = m[3];
    let m4 = m[4];
    let m5 = m[5];
    let m6 = m[6];
    let m7 = m[7];
    let m8 = m[8];

    [
        (m0 - m1 + m2) / 9.0,
        (4.0 * m0 - m1 - 2.0 * m2 + 6.0 * m3 - 6.0 * m4 + 9.0 * m7) / 36.0,
        (4.0 * m0 - m1 - 2.0 * m2 + 6.0 * m5 - 6.0 * m6 - 9.0 * m7) / 36.0,
        (4.0 * m0 - m1 - 2.0 * m2 - 6.0 * m3 + 6.0 * m4 + 9.0 * m7) / 36.0,
        (4.0 * m0 - m1 - 2.0 * m2 - 6.0 * m5 + 6.0 * m6 - 9.0 * m7) / 36.0,
        (4.0 * m0 + 2.0 * m1 + m2 + 6.0 * m3 + 3.0 * m4 + 6.0 * m5 + 3.0 * m6 + 9.0 * m8) / 36.0,
        (4.0 * m0 + 2.0 * m1 + m2 - 6.0 * m3 - 3.0 * m4 + 6.0 * m5 + 3.0 * m6 - 9.0 * m8) / 36.0,
        (4.0 * m0 + 2.0 * m1 + m2 - 6.0 * m3 - 3.0 * m4 - 6.0 * m5 - 3.0 * m6 + 9.0 * m8) / 36.0,
        (4.0 * m0 + 2.0 * m1 + m2 + 6.0 * m3 + 3.0 * m4 - 6.0 * m5 - 3.0 * m6 - 9.0 * m8) / 36.0,
    ]
}
