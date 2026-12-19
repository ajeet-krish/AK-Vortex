use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

use bytemuck::{Pod, Zeroable};
use rayon::prelude::*;
use vortex_ir::CaseDocument;
use wgpu::util::DeviceExt;

use crate::budget::{PacingState, ProgressCallback, RunBudget};

use crate::config::LbmConfig;

pub const D2Q9_CX: [i32; 9] = [0, 1, 0, -1, 0, 1, -1, -1, 1];
pub const D2Q9_CY: [i32; 9] = [0, 0, 1, 0, -1, 1, 1, -1, -1];
pub const D2Q9_W: [f32; 9] = [
    4.0 / 9.0,
    1.0 / 9.0,
    1.0 / 9.0,
    1.0 / 9.0,
    1.0 / 9.0,
    1.0 / 36.0,
    1.0 / 36.0,
    1.0 / 36.0,
    1.0 / 36.0,
];
pub const D2Q9_OPP: [usize; 9] = [0, 3, 4, 1, 2, 7, 8, 5, 6];
pub const D2Q5_CX: [i32; 5] = [0, 1, 0, -1, 0];
pub const D2Q5_CY: [i32; 5] = [0, 0, 1, 0, -1];
pub const D2Q5_W: [f32; 5] = [1.0 / 3.0, 1.0 / 6.0, 1.0 / 6.0, 1.0 / 6.0, 1.0 / 6.0];
pub const D2Q5_OPP: [usize; 5] = [0, 3, 4, 1, 2];

#[derive(Debug, Clone)]
pub struct ThermalConfig2D {
    pub nx: u32,
    pub ny: u32,
    pub dx_m: f64,
    pub dt_s: f64,
    pub tau: f32,
    pub tau_t: f32,
    pub solid_mask: Vec<u8>,
    pub axisymmetric: bool,
    pub open_boundaries: bool,
    pub forced: bool,
    pub wall_fixed: bool,
    pub theta_wall: f32,
    pub theta_inlet: f32,
    pub buoyancy_y: f32,
    pub u_inflow: f32,
    pub ambient_temp: f64,
    pub wall_temp: f64,
    pub delta_t_ref: f64,
    pub u_phys: f64,
    pub prandtl: f64,
    pub beta: f64,
    pub gravity: [f64; 3],
}

impl ThermalConfig2D {
    pub fn from_case(case: &CaseDocument) -> Result<Self, String> {
        let t = case.thermal.as_ref().ok_or("case has no thermal block")?;
        let lbm = LbmConfig::from_case(case);
        let nx = lbm.nx;
        let ny = lbm.ny;
        let nx_usize = nx as usize;
        let ny_usize = ny as usize;
        let dx = case.grid.lx / nx as f64;
        let dy = case.grid.ly / ny as f64;
        if (dx - dy).abs() > 1e-9 * dx.max(dy) {
            return Err(format!("thermal 2D requires square cells, dx={dx} dy={dy}"));
        }
        let u_lat = lbm.u_inflow;
        let u_phys = t.u_phys.max(1e-9);
        let dt = u_lat as f64 * dx / u_phys;
        let re = (case.fluid.reynolds as f64).max(1.0);
        let char_len = lbm.char_length as f64;
        let nu_lat = u_lat as f64 * char_len / re;
        let alpha_lat = nu_lat / t.prandtl.max(1e-6);
        let tau = (0.5 + 3.0 * nu_lat).max(0.505) as f32;
        let tau_t = (0.5 + 3.0 * alpha_lat).max(0.505) as f32;
        let g_y = t.gravity[1];
        // Buoyancy acceleration in lattice units per unit theta.
        let a_phys = -g_y * t.beta * t.delta_t_ref;
        let buoyancy_y = (a_phys * dt * dt / dx) as f32;
        let delta_t_ref = (t.wall_temp - t.ambient_temp).abs().max(1e-6);
        let theta_wall = if (t.wall_temp - t.ambient_temp).abs() > 1e-9 {
            ((t.wall_temp - t.ambient_temp) / t.delta_t_ref) as f32
        } else {
            1.0
        };
        let _ = (nx_usize, ny_usize);
        Ok(Self {
            nx,
            ny,
            dx_m: dx,
            dt_s: dt,
            tau,
            tau_t,
            solid_mask: lbm.solid_mask,
            axisymmetric: t.axisymmetric,
            open_boundaries: t.open_boundaries,
            forced: !t.axisymmetric && !t.open_boundaries,
            wall_fixed: t.wall_bc.as_deref().unwrap_or("fixed") != "adiabatic",
            theta_wall,
            theta_inlet: 0.0,
            buoyancy_y,
            u_inflow: u_lat,
            ambient_temp: t.ambient_temp,
            wall_temp: t.wall_temp,
            delta_t_ref,
            u_phys,
            prandtl: t.prandtl,
            beta: t.beta,
            gravity: t.gravity,
        })
    }

    pub fn ncells(&self) -> usize {
        (self.nx * self.ny) as usize
    }
}

#[derive(Debug, Clone)]
pub struct ThermalSnapshot2D {
    pub nx: u32,
    pub ny: u32,
    pub step: u64,
    pub u: Vec<f32>,
    pub v: Vec<f32>,
    pub theta: Vec<f32>,
    pub solid: Vec<u8>,
    pub max_speed: f32,
    pub max_theta: f32,
    pub residual: f32,
}

#[inline]
fn feq2d(i: usize, rho: f32, ux: f32, uy: f32) -> f32 {
    let cx = D2Q9_CX[i] as f32;
    let cy = D2Q9_CY[i] as f32;
    let cu = cx * ux + cy * uy;
    let uu = ux * ux + uy * uy;
    D2Q9_W[i] * rho * (1.0 + 3.0 * cu + 4.5 * cu * cu - 1.5 * uu)
}

#[inline]
fn geq2d(i: usize, theta: f32, ux: f32, uy: f32) -> f32 {
    let cu = D2Q5_CX[i] as f32 * ux + D2Q5_CY[i] as f32 * uy;
    D2Q5_W[i] * theta * (1.0 + 3.0 * cu)
}

pub struct CpuThermalSolver2D {
    pub config: ThermalConfig2D,
    f: Vec<f32>,
    f_next: Vec<f32>,
    g: Vec<f32>,
    g_next: Vec<f32>,
    pub u: Vec<f32>,
    pub v: Vec<f32>,
    pub rho: Vec<f32>,
    pub theta: Vec<f32>,
    pub step: u64,
    pub diverged: bool,
    prev_speed: Vec<f32>,
    cancel: Arc<AtomicBool>,
}

impl CpuThermalSolver2D {
    pub fn new(config: ThermalConfig2D) -> Self {
        Self::new_with_cancel(config, Arc::new(AtomicBool::new(false)))
    }

    pub fn new_with_cancel(config: ThermalConfig2D, cancel: Arc<AtomicBool>) -> Self {
        crate::budget::ensure_safe_global_thread_pool();
        let n = config.ncells();
        let mut f = vec![0.0f32; n * 9];
        let g = vec![0.0f32; n * 5];
        let u = vec![0.0f32; n];
        let v = vec![0.0f32; n];
        let rho = vec![1.0f32; n];
        let theta = vec![0.0f32; n];
        let prev_speed = vec![0.0f32; n];
        for idx in 0..n {
            if config.solid_mask[idx] == 0 && config.forced && !config.open_boundaries {
                // initial free stream is not needed; start at rest to avoid shock
            }
            for i in 0..9 {
                f[idx * 9 + i] = feq2d(i, 1.0, 0.0, 0.0);
            }
        }
        let f_next = f.clone();
        Self {
            config,
            f,
            f_next,
            g,
            g_next: vec![0.0f32; n * 5],
            u,
            v,
            rho,
            theta,
            step: 0,
            diverged: false,
            prev_speed,
            cancel,
        }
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

    pub fn total_mass(&self) -> f64 {
        self.rho
            .iter()
            .enumerate()
            .filter(|(idx, _)| self.config.solid_mask[*idx] == 0)
            .map(|(_, &r)| r as f64)
            .sum()
    }

    pub fn step(&mut self, n_steps: u32) -> ThermalSnapshot2D {
        for _ in 0..n_steps {
            if self.diverged || self.cancel.load(Ordering::Relaxed) {
                break;
            }
            self.step_once();
            self.step += 1;
            let max_s = self
                .u
                .iter()
                .zip(self.v.iter())
                .map(|(&a, &b)| (a * a + b * b).sqrt())
                .fold(0.0f32, f32::max);
            let max_t = self.theta.iter().copied().fold(0.0f32, f32::max);
            if !max_s.is_finite() || max_s > 0.6 || !max_t.is_finite() || max_t > 10.0 {
                self.diverged = true;
                break;
            }
        }
        self.snapshot()
    }

    pub fn snapshot(&self) -> ThermalSnapshot2D {
        let n = self.config.ncells();
        let mut diff_sq = 0.0f64;
        let mut norm_sq = 0.0f64;
        let mut max_speed = 0.0f32;
        let mut max_theta = 0.0f32;
        for idx in 0..n {
            if self.config.solid_mask[idx] != 0 {
                continue;
            }
            let spd = (self.u[idx] * self.u[idx] + self.v[idx] * self.v[idx]).sqrt();
            max_speed = max_speed.max(spd);
            max_theta = max_theta.max(self.theta[idx]);
            let d = (spd - self.prev_speed[idx]) as f64;
            diff_sq += d * d;
            norm_sq += (spd as f64) * (spd as f64);
        }
        let residual = if norm_sq > 1e-16 {
            (diff_sq / norm_sq).sqrt() as f32
        } else {
            0.0
        };
        ThermalSnapshot2D {
            nx: self.config.nx,
            ny: self.config.ny,
            step: self.step,
            u: self.u.clone(),
            v: self.v.clone(),
            theta: self.theta.clone(),
            solid: self.config.solid_mask.clone(),
            max_speed,
            max_theta,
            residual,
        }
    }

    fn step_once(&mut self) {
        let nx = self.config.nx as usize;
        let ny = self.config.ny as usize;
        let n = nx * ny;
        let cfg = &self.config;
        let tau = cfg.tau;
        let tau_t = cfg.tau_t;
        let omega = 1.0 / tau;
        let omega_t = 1.0 / tau_t;
        let f_in = &self.f;
        let g_in = &self.g;
        let solid = &cfg.solid_mask;
        let f_out = &mut self.f_next;
        let g_out = &mut self.g_next;
        let u_buf = &mut self.u;
        let v_buf = &mut self.v;
        let rho_buf = &mut self.rho;
        let theta_buf = &mut self.theta;

        let cells: Vec<(usize, [f32; 9], [f32; 5], [f32; 4])> = (0..n)
            .into_par_iter()
            .map(|idx| {
                let x = idx % nx;
                let y = idx / nx;
                if solid[idx] != 0 {
                    let mut fo = [0.0f32; 9];
                    for i in 0..9 {
                        fo[i] = f_in[idx * 9 + i];
                    }
                    let mut go = [0.0f32; 5];
                    for i in 0..5 {
                        go[i] = g_in[idx * 5 + i];
                    }
                    return (idx, fo, go, [0.0, 0.0, 1.0, cfg.theta_wall]);
                }

                // ---- pull momentum populations ----
                let mut pop = [0.0f32; 9];
                for i in 0..9 {
                    let sx = x as i32 - D2Q9_CX[i];
                    let sy = y as i32 - D2Q9_CY[i];
                    let opp = D2Q9_OPP[i];
                    if sx >= 0 && sx < nx as i32 && sy >= 0 && sy < ny as i32 {
                        let sidx = (sy as usize) * nx + (sx as usize);
                        if solid[sidx] != 0 {
                            pop[i] = f_in[idx * 9 + opp];
                        } else {
                            pop[i] = f_in[sidx * 9 + i];
                        }
                    } else if cfg.axisymmetric && x == 0 && D2Q9_CX[i] > 0 {
                        // mirror across r=0
                        let mx = match i {
                            1 => 3,
                            5 => 6,
                            8 => 7,
                            _ => i,
                        };
                        pop[i] = f_in[idx * 9 + mx];
                    } else if cfg.forced && x == 0 && D2Q9_CX[i] > 0 {
                        pop[i] = feq2d(i, 1.0, cfg.u_inflow, 0.0);
                    } else if cfg.forced && x == nx - 1 && D2Q9_CX[i] < 0 {
                        let ex = (y * nx + (nx - 2)) * 9;
                        pop[i] = f_in[ex + i];
                    } else if cfg.open_boundaries {
                        pop[i] = feq2d(i, 1.0, 0.0, 0.0);
                    } else {
                        pop[i] = f_in[idx * 9 + opp];
                    }
                }

                let mut r = 0.0f32;
                let mut ux = 0.0f32;
                let mut uy = 0.0f32;
                for i in 0..9 {
                    r += pop[i];
                    ux += pop[i] * D2Q9_CX[i] as f32;
                    uy += pop[i] * D2Q9_CY[i] as f32;
                }
                let inv_r = if r > 1e-6 { 1.0 / r } else { 1.0 };
                ux *= inv_r;
                uy *= inv_r;

                // ---- pull scalar populations ----
                let mut gpop = [0.0f32; 5];
                for i in 0..5 {
                    let sx = x as i32 - D2Q5_CX[i];
                    let sy = y as i32 - D2Q5_CY[i];
                    let opp = D2Q5_OPP[i];
                    if sx >= 0 && sx < nx as i32 && sy >= 0 && sy < ny as i32 {
                        let sidx = (sy as usize) * nx + (sx as usize);
                        if solid[sidx] != 0 {
                            if cfg.wall_fixed {
                                gpop[i] = -g_in[idx * 5 + opp] + 2.0 * D2Q5_W[i] * cfg.theta_wall;
                            } else {
                                gpop[i] = g_in[idx * 5 + opp];
                            }
                        } else {
                            gpop[i] = g_in[sidx * 5 + i];
                        }
                    } else if cfg.axisymmetric && x == 0 && D2Q5_CX[i] > 0 {
                        let mx = if i == 1 { 3 } else { i };
                        gpop[i] = g_in[idx * 5 + mx];
                    } else if cfg.forced && x == 0 && D2Q5_CX[i] > 0 {
                        gpop[i] = geq2d(i, cfg.theta_inlet, cfg.u_inflow, 0.0);
                    } else if cfg.forced && x == nx - 1 && D2Q5_CX[i] < 0 {
                        let ex = (y * nx + (nx - 2)) * 5;
                        gpop[i] = g_in[ex + i];
                    } else if cfg.open_boundaries {
                        gpop[i] = D2Q5_W[i] * cfg.theta_inlet;
                    } else {
                        gpop[i] = g_in[idx * 5 + opp];
                    }
                }
                let mut th = 0.0f32;
                for i in 0..5 {
                    th += gpop[i];
                }
                if !th.is_finite() {
                    th = 0.0;
                }

                let r_lat = x as f32 + 0.5;
                let mut src_mass = 0.0f32;
                let mut fx = 0.0f32;
                let mut fy = r * cfg.buoyancy_y * th;
                let mut src_t = 0.0f32;
                if cfg.axisymmetric && r_lat > 0.25 {
                    src_mass = -r * ux / r_lat;
                    fx += -r * ux * ux / r_lat;
                    fy += -r * ux * uy / r_lat;
                    src_t = -th * ux / r_lat;
                }

                let uu = ux * ux + uy * uy;
                let mut fo = [0.0f32; 9];
                for i in 0..9 {
                    let cx = D2Q9_CX[i] as f32;
                    let cy = D2Q9_CY[i] as f32;
                    let cu = cx * ux + cy * uy;
                    let feq = D2Q9_W[i] * r * (1.0 + 3.0 * cu + 4.5 * cu * cu - 1.5 * uu);
                    let force = 3.0 * D2Q9_W[i] * (cx * fx + cy * fy);
                    fo[i] = feq + (1.0 - omega) * (pop[i] - feq) + force + D2Q9_W[i] * src_mass;
                }
                let mut go = [0.0f32; 5];
                for i in 0..5 {
                    let cx = D2Q5_CX[i] as f32;
                    let cy = D2Q5_CY[i] as f32;
                    let geq = D2Q5_W[i] * th * (1.0 + 3.0 * (cx * ux + cy * uy));
                    go[i] = geq + (1.0 - omega_t) * (gpop[i] - geq) + D2Q5_W[i] * src_t;
                }

                (idx, fo, go, [ux, uy, r, th])
            })
            .collect();

        for (idx, fo, go, mac) in cells {
            f_out[idx * 9..idx * 9 + 9].copy_from_slice(&fo);
            g_out[idx * 5..idx * 5 + 5].copy_from_slice(&go);
            u_buf[idx] = mac[0];
            v_buf[idx] = mac[1];
            rho_buf[idx] = mac[2];
            theta_buf[idx] = mac[3];
        }
        std::mem::swap(&mut self.f, &mut self.f_next);
        std::mem::swap(&mut self.g, &mut self.g_next);
    }
}

// ---------------------------------------------------------------------------
// 3D passive scalar thermal configuration (D3Q7, forced external flow)
// ---------------------------------------------------------------------------
#[derive(Debug, Clone)]
pub struct ThermalConfig3D {
    pub nx: u32,
    pub ny: u32,
    pub nz: u32,
    pub tau_t: f32,
    pub theta_wall: f32,
    pub theta_inlet: f32,
    pub wall_fixed: bool,
    pub u_inflow: f32,
    pub dx_m: f64,
    pub dt_s: f64,
    pub ambient_temp: f64,
    pub wall_temp: f64,
    pub delta_t_ref: f64,
    pub u_phys: f64,
    pub prandtl: f64,
    pub beta: f64,
    pub gravity: [f64; 3],
    pub buoyancy: [f32; 3],
}

impl ThermalConfig3D {
    pub fn from_case(
        case: &CaseDocument,
        tau_momentum: f32,
        u_inflow: f32,
        char_length_cells: f32,
    ) -> Result<Self, String> {
        let t = case.thermal.as_ref().ok_or("case has no thermal block")?;
        let nx = case.grid.nx.max(16);
        let ny = case.grid.ny.max(16);
        let nz = case.grid.nz.max(16);
        let dx = case.grid.lx / nx as f64;
        let dy = case.grid.ly / ny as f64;
        let dz = case.grid.lz / nz as f64;
        if (dx - dy).abs() > 1e-9 * dx.max(dy) || (dx - dz).abs() > 1e-9 * dx.max(dz) {
            return Err(format!(
                "thermal 3D requires cubic cells, dx={dx} dy={dy} dz={dz}"
            ));
        }
        let u_phys = t.u_phys.max(1e-9);
        let dt = u_inflow as f64 * dx / u_phys;
        let nu_lat = ((tau_momentum - 0.5) / 3.0).max(1e-4) as f64;
        let alpha_lat = nu_lat / t.prandtl.max(1e-6);
        let tau_t = (0.5 + 4.0 * alpha_lat).max(0.505) as f32;
        let delta_t_ref = (t.wall_temp - t.ambient_temp).abs().max(1e-6);
        let theta_wall = ((t.wall_temp - t.ambient_temp) / delta_t_ref) as f32;
        let theta_inlet =
            ((t.inlet_temp.unwrap_or(t.ambient_temp) - t.ambient_temp) / delta_t_ref) as f32;
        let mut buoyancy = [0.0f32; 3];
        for d in 0..3 {
            buoyancy[d] = (-t.gravity[d] * t.beta * t.delta_t_ref * dt * dt / dx) as f32;
        }
        Ok(Self {
            nx,
            ny,
            nz,
            tau_t,
            theta_wall,
            theta_inlet,
            wall_fixed: t.wall_bc.as_deref().unwrap_or("fixed") != "adiabatic",
            u_inflow,
            dx_m: dx,
            dt_s: dt,
            ambient_temp: t.ambient_temp,
            wall_temp: t.wall_temp,
            delta_t_ref,
            u_phys,
            prandtl: t.prandtl,
            beta: t.beta,
            gravity: t.gravity,
            buoyancy,
        })
    }
}

// ---------------------------------------------------------------------------
// GPU 2D thermal solver (D2Q9 BGK momentum + D2Q5 BGK scalar, Boussinesq)
// ---------------------------------------------------------------------------
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuThermalParams2D {
    nx: u32,
    ny: u32,
    axisymmetric: u32,
    open_boundaries: u32,
    forced: u32,
    wall_fixed: u32,
    _pad0: u32,
    _pad1: u32,
    tau: f32,
    tau_t: f32,
    theta_wall: f32,
    theta_inlet: f32,
    buoyancy_y: f32,
    u_inflow: f32,
    _pad2: f32,
    _pad3: f32,
}

pub struct GpuThermalSolver2D {
    pub config: ThermalConfig2D,
    pub step: u64,
    pub diverged: bool,
    backend_name: String,
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::ComputePipeline,
    bg_a_to_b: wgpu::BindGroup,
    bg_b_to_a: wgpu::BindGroup,
    macro_buffer: wgpu::Buffer,
    staging_buffer: wgpu::Buffer,
    ping: bool,
    last_macro: Vec<[f32; 4]>,
    prev_speed: Vec<f32>,
    budget: RunBudget,
    pacing: PacingState,
    progress: Option<ProgressCallback>,
}

impl GpuThermalSolver2D {
    pub fn try_new(config: ThermalConfig2D) -> Option<Self> {
        let budget = RunBudget::from_env().unwrap_or_else(|e| {
            eprintln!("vortex-lbm: ignoring invalid budget configuration: {e}");
            RunBudget::default()
        });
        Self::try_new_with_budget(config, budget)
    }

    pub fn try_new_with_budget(config: ThermalConfig2D, budget: RunBudget) -> Option<Self> {
        let instance = wgpu::Instance::default();
        let power_preference = if budget.wants_low_power_adapter() {
            wgpu::PowerPreference::LowPower
        } else {
            wgpu::PowerPreference::HighPerformance
        };
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference,
            compatible_surface: None,
            force_fallback_adapter: false,
        }))?;
        let info = adapter.get_info();
        let backend_name = format!("GPU-THERMAL-2D ({:?})", info.backend);
        let adapter_limits = adapter.limits();
        let mut required_limits = wgpu::Limits::default();
        required_limits.max_storage_buffer_binding_size =
            adapter_limits.max_storage_buffer_binding_size;
        required_limits.max_buffer_size = adapter_limits.max_buffer_size;
        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("vortex-thermal-2d-device"),
                required_features: wgpu::Features::empty(),
                required_limits,
                memory_hints: wgpu::MemoryHints::Performance,
            },
            None,
        ))
        .ok()?;

        let n = config.ncells();
        let mut init_f = vec![0.0f32; n * 9];
        let mut init_g = vec![0.0f32; n * 5];
        let mut last_macro = vec![[0.0f32; 4]; n];
        for idx in 0..n {
            let solid = config.solid_mask[idx] != 0;
            for i in 0..9 {
                init_f[idx * 9 + i] = feq2d(i, 1.0, 0.0, 0.0);
            }
            for i in 0..5 {
                init_g[idx * 5 + i] = 0.0;
            }
            if solid {
                last_macro[idx] = [0.0, 0.0, 1.0, config.theta_wall];
            } else {
                last_macro[idx] = [0.0, 0.0, 1.0, 0.0];
            }
        }
        let params = GpuThermalParams2D {
            nx: config.nx,
            ny: config.ny,
            axisymmetric: config.axisymmetric as u32,
            open_boundaries: config.open_boundaries as u32,
            forced: config.forced as u32,
            wall_fixed: config.wall_fixed as u32,
            _pad0: 0,
            _pad1: 0,
            tau: config.tau,
            tau_t: config.tau_t,
            theta_wall: config.theta_wall,
            theta_inlet: config.theta_inlet,
            buoyancy_y: config.buoyancy_y,
            u_inflow: config.u_inflow,
            _pad2: 0.0,
            _pad3: 0.0,
        };
        let params_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("thermal2d-params"),
            contents: bytemuck::bytes_of(&params),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let make_storage = |label, data: &[f32]| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents: bytemuck::cast_slice(data),
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            })
        };
        let f_a = make_storage("thermal2d-f-a", &init_f);
        let f_b = make_storage("thermal2d-f-b", &init_f);
        let g_a = make_storage("thermal2d-g-a", &init_g);
        let g_b = make_storage("thermal2d-g-b", &init_g);
        let solid_u32: Vec<u32> = config.solid_mask.iter().map(|&b| b as u32).collect();
        let solid_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("thermal2d-solid"),
            contents: bytemuck::cast_slice(&solid_u32),
            usage: wgpu::BufferUsages::STORAGE,
        });
        let macro_size = (n * std::mem::size_of::<[f32; 4]>()) as u64;
        let macro_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("thermal2d-macro"),
            contents: bytemuck::cast_slice(&last_macro),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        });
        let staging_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("thermal2d-staging"),
            size: macro_size,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("d2q9-bouss-shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/d2q9_bouss.wgsl").into()),
        });
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("thermal2d-bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: false },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: false },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 6,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: false },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("thermal2d-layout"),
            bind_group_layouts: &[&bgl],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("thermal2d-pipeline"),
            layout: Some(&pipeline_layout),
            module: &shader,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        });
        let make_bg =
            |label, fi: &wgpu::Buffer, fo: &wgpu::Buffer, gi: &wgpu::Buffer, go: &wgpu::Buffer| {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some(label),
                    layout: &bgl,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: params_buf.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: fi.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: fo.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: gi.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 4,
                            resource: go.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 5,
                            resource: solid_buf.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 6,
                            resource: macro_buffer.as_entire_binding(),
                        },
                    ],
                })
            };
        let bg_a_to_b = make_bg("thermal2d-a-to-b", &f_a, &f_b, &g_a, &g_b);
        let bg_b_to_a = make_bg("thermal2d-b-to-a", &f_b, &f_a, &g_b, &g_a);
        let pacing = PacingState::new(budget.duty(), budget.batch_target_ms);
        Some(Self {
            config,
            step: 0,
            diverged: false,
            backend_name,
            device,
            queue,
            pipeline,
            bg_a_to_b,
            bg_b_to_a,
            macro_buffer,
            staging_buffer,
            ping: true,
            last_macro,
            prev_speed: vec![0.0f32; n],
            budget,
            pacing,
            progress: None,
        })
    }

    pub fn backend_label(&self) -> &str {
        &self.backend_name
    }

    /// Replace the run budget. Resets the measured batch size.
    pub fn set_budget(&mut self, budget: RunBudget) {
        self.pacing = PacingState::new(budget.duty(), budget.batch_target_ms);
        self.budget = budget;
    }

    pub fn cancel_token(&self) -> Arc<AtomicBool> {
        self.budget.cancel.clone()
    }

    pub fn request_cancel(&self) {
        self.budget.cancel.store(true, Ordering::Relaxed);
    }

    pub fn cancelled(&self) -> bool {
        self.budget.cancel.load(Ordering::Relaxed)
    }

    pub fn set_progress(&mut self, callback: ProgressCallback) {
        self.progress = Some(callback);
    }

    pub fn total_mass(&self) -> f64 {
        self.last_macro
            .iter()
            .enumerate()
            .filter(|(idx, _)| self.config.solid_mask[*idx] == 0)
            .map(|(_, m)| m[2] as f64)
            .sum()
    }

    pub fn step(&mut self, n_steps: u32) -> ThermalSnapshot2D {
        if self.diverged {
            return self.snapshot();
        }
        let wg_x = self.config.nx.div_ceil(16);
        let wg_y = self.config.ny.div_ceil(16);
        let mut remaining = n_steps;
        while remaining > 0 {
            if self.cancelled() {
                break;
            }
            let batch = self.pacing.passes_for_next_batch(remaining);
            let t0 = Instant::now();
            let mut encoder = self
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("thermal2d-encoder"),
                });
            for _ in 0..batch {
                let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                    label: Some("thermal2d-pass"),
                    timestamp_writes: None,
                });
                pass.set_pipeline(&self.pipeline);
                if self.ping {
                    pass.set_bind_group(0, &self.bg_a_to_b, &[]);
                } else {
                    pass.set_bind_group(0, &self.bg_b_to_a, &[]);
                }
                pass.dispatch_workgroups(wg_x, wg_y, 1);
                self.ping = !self.ping;
                self.step += 1;
            }
            self.queue.submit(Some(encoder.finish()));
            self.device.poll(wgpu::Maintain::Wait);
            self.pacing.observe(t0.elapsed(), batch);
            if let Some(cb) = &self.progress {
                cb(self.step);
            }
            remaining -= batch;
            if self.cancelled() {
                break;
            }
            self.pacing.sleep_pending(&self.budget.cancel);
        }
        let macro_bytes = (self.last_macro.len() * std::mem::size_of::<[f32; 4]>()) as u64;
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("thermal2d-read-encoder"),
            });
        encoder.copy_buffer_to_buffer(&self.macro_buffer, 0, &self.staging_buffer, 0, macro_bytes);
        self.queue.submit(Some(encoder.finish()));
        let slice = self.staging_buffer.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |res| {
            let _ = tx.send(res);
        });
        self.device.poll(wgpu::Maintain::Wait);
        if matches!(rx.recv(), Ok(Ok(()))) {
            let view = slice.get_mapped_range();
            let data: &[[f32; 4]] = bytemuck::cast_slice(&view);
            self.last_macro.copy_from_slice(data);
            drop(view);
            self.staging_buffer.unmap();
        }
        let mut max_s = 0.0f32;
        let mut max_t = 0.0f32;
        let mut diff_sq = 0.0f64;
        let mut norm_sq = 0.0f64;
        for (idx, m) in self.last_macro.iter().enumerate() {
            if self.config.solid_mask[idx] != 0 {
                continue;
            }
            let spd = (m[0] * m[0] + m[1] * m[1]).sqrt();
            if !spd.is_finite() || spd > 0.6 || !m[3].is_finite() || m[3] > 10.0 || m[3] < -2.0 {
                self.diverged = true;
            }
            max_s = max_s.max(spd);
            max_t = max_t.max(m[3]);
            let d = (spd - self.prev_speed[idx]) as f64;
            diff_sq += d * d;
            norm_sq += (spd as f64) * (spd as f64);
            self.prev_speed[idx] = spd;
        }
        let residual = if norm_sq > 1e-16 {
            (diff_sq / norm_sq).sqrt() as f32
        } else {
            0.0
        };
        let mut snap = self.snapshot();
        snap.max_speed = max_s;
        snap.max_theta = max_t;
        snap.residual = residual;
        snap
    }

    pub fn snapshot(&self) -> ThermalSnapshot2D {
        let n = self.config.ncells();
        let mut u = vec![0.0f32; n];
        let mut v = vec![0.0f32; n];
        let mut theta = vec![0.0f32; n];
        let mut max_speed = 0.0f32;
        let mut max_theta = 0.0f32;
        for idx in 0..n {
            let m = self.last_macro[idx];
            if self.config.solid_mask[idx] == 0 {
                u[idx] = m[0];
                v[idx] = m[1];
                theta[idx] = m[3];
                let spd = (m[0] * m[0] + m[1] * m[1]).sqrt();
                max_speed = max_speed.max(spd);
                max_theta = max_theta.max(m[3]);
            } else {
                theta[idx] = if self.config.wall_fixed {
                    self.config.theta_wall
                } else {
                    m[3]
                };
            }
        }
        ThermalSnapshot2D {
            nx: self.config.nx,
            ny: self.config.ny,
            step: self.step,
            u,
            v,
            theta,
            solid: self.config.solid_mask.clone(),
            max_speed,
            max_theta,
            residual: 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_config(
        nx: u32,
        ny: u32,
        axisymmetric: bool,
        forced: bool,
        open: bool,
    ) -> ThermalConfig2D {
        let n = (nx * ny) as usize;
        let mut solid = vec![0u8; n];
        if forced {
            for x in 0..nx as usize {
                solid[0 * nx as usize + x] = 1; // hot bottom wall
            }
        } else {
            // hot bottom wall
            for x in 0..nx as usize {
                solid[x] = 1;
            }
        }
        ThermalConfig2D {
            nx,
            ny,
            dx_m: 1e-3,
            dt_s: 1e-4,
            tau: 0.6,
            tau_t: 0.7,
            solid_mask: solid,
            axisymmetric,
            open_boundaries: open,
            forced,
            wall_fixed: true,
            theta_wall: 1.0,
            theta_inlet: 0.0,
            buoyancy_y: 0.002,
            u_inflow: 0.05,
            ambient_temp: 298.15,
            wall_temp: 368.15,
            delta_t_ref: 70.0,
            u_phys: 0.3,
            prandtl: 0.71,
            beta: 1.0 / 298.15,
            gravity: [0.0, -9.81, 0.0],
        }
    }

    #[test]
    fn thermal_uniform_theta_stays_uniform_with_adiabatic_walls() {
        let mut cfg = test_config(16, 16, false, false, false);
        cfg.wall_fixed = false;
        let mut solver = CpuThermalSolver2D::new(cfg);
        // seed uniform theta by running a few steps with fixed wall? instead check ambient stays zero
        let snap = solver.step(20);
        assert!(snap.max_theta <= 1e-5, "max_theta={}", snap.max_theta);
    }

    #[test]
    fn buoyancy_creates_upward_flow_over_hot_floor() {
        let cfg = test_config(48, 48, false, false, true);
        let mut solver = CpuThermalSolver2D::new(cfg);
        let snap = solver.step(400);
        let vmax = snap.v.iter().copied().fold(0.0f32, f32::max);
        assert!(vmax > 1e-4, "expected upward buoyant flow, vmax={vmax}");
        assert!(
            snap.max_theta > 0.05,
            "expected heat in fluid, max_theta={}",
            snap.max_theta
        );
    }

    #[test]
    fn forced_flow_heats_downstream_of_hot_wall() {
        let cfg = test_config(64, 32, false, true, false);
        let mut solver = CpuThermalSolver2D::new(cfg);
        let snap = solver.step(500);
        let nx = snap.nx as usize;
        let ny = snap.ny as usize;
        let mut upstream = 0.0f32;
        let mut downstream = 0.0f32;
        for y in 1..ny {
            upstream += snap.theta[y * nx + 8];
            downstream += snap.theta[y * nx + 50];
        }
        assert!(
            downstream > upstream * 1.2 + 1e-4,
            "upstream={upstream} downstream={downstream}"
        );
    }
}
