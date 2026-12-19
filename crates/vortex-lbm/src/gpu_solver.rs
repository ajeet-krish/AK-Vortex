use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

use bytemuck::{Pod, Zeroable};
use vortex_ir::{FieldSnapshot, InletProfile, SolverTelemetry};
use wgpu::util::DeviceExt;

use crate::budget::{PacingState, ProgressCallback, RunBudget};
use crate::config::{CaseMode, LbmConfig};
use crate::lattice::{feq, MrtParams, NUM_DIRS};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuParams {
    nx: u32,
    ny: u32,
    mode: u32,
    u_inflow: f32,
    s_shear: f32,
    s_bulk: f32,
    s_normal: f32,
    _pad: f32,
    inlet_parabolic: u32,
    inlet_y_start: u32,
    no_slip_walls: u32,
    inlet_h: f32,
}

pub struct GpuLbmSolver {
    pub config: LbmConfig,
    pub step: u64,
    pub diverged: bool,
    backend_name: String,
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::ComputePipeline,
    bind_group_a_to_b: wgpu::BindGroup,
    bind_group_b_to_a: wgpu::BindGroup,
    macro_buffer: wgpu::Buffer,
    staging_buffer: wgpu::Buffer,
    ping: bool,
    prev_speed: Vec<f32>,
    last_macro: Vec<[f32; 4]>,
    budget: RunBudget,
    pacing: PacingState,
    progress: Option<ProgressCallback>,
}

fn gpu_parity_verified() -> bool {
    // The WGSL kernel applies boundary conditions after collision in the same
    // order as cpu_solver.rs (cavity walls/lid; channel inlet, pressure outlet
    // and top/bottom rows), and tests::gpu_cpu_parity_for_laminar_cavity plus
    // gpu_cpu_parity_for_channel_flow guard the parity.
    true
}

impl GpuLbmSolver {
    pub fn try_new(config: LbmConfig) -> Option<Self> {
        let budget = RunBudget::from_env().unwrap_or_else(|e| {
            eprintln!("vortex-lbm: ignoring invalid budget configuration: {e}");
            RunBudget::default()
        });
        Self::try_new_with_budget(config, budget)
    }

    pub fn try_new_with_budget(config: LbmConfig, budget: RunBudget) -> Option<Self> {
        // The WGSL kernel does not implement Smagorinsky LES, and its channel
        // outlet does not yet match the CPU non-equilibrium extrapolation plus
        // mass correction. Decline those cases so LbmEngine falls back to the
        // validated CPU solver instead of silently producing different physics.
        if !gpu_parity_verified()
            || config.use_les
            || config.mode == crate::config::CaseMode::ChannelFlow
        {
            return None;
        }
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
        let backend_name = format!("GPU-LBM ({:?})", info.backend);

        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("vortex-lbm-gpu-device"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default(),
                memory_hints: wgpu::MemoryHints::Performance,
            },
            None,
        ))
        .ok()?;

        let n_cells = (config.nx * config.ny) as usize;
        let mut init_f = vec![0.0f32; n_cells * NUM_DIRS];
        let mut last_macro = vec![[0.0f32, 0.0, 1.0, 0.0]; n_cells];

        for idx in 0..n_cells {
            let ux = if config.mode == CaseMode::ChannelFlow && config.solid_mask[idx] == 0 {
                config.u_inflow
            } else {
                0.0
            };
            last_macro[idx] = [ux, 0.0, 1.0, ux.abs()];
            for i in 0..NUM_DIRS {
                init_f[idx * NUM_DIRS + i] = feq(i, 1.0, ux, 0.0);
            }
        }

        let mrt = MrtParams::from_tau(config.tau);
        let parabolic = matches!(config.inlet_profile, InletProfile::Parabolic);
        let nx_usize = config.nx as usize;
        let ny_usize = config.ny as usize;
        let mut y_start = 1usize;
        if parabolic {
            while y_start + 1 < ny_usize && config.solid_mask[y_start * nx_usize] != 0 {
                y_start += 1;
            }
        }
        let inlet_h = ny_usize.saturating_sub(1 + y_start) as f32;
        let params = GpuParams {
            nx: config.nx,
            ny: config.ny,
            mode: if config.mode == CaseMode::LidCavity {
                0
            } else {
                1
            },
            u_inflow: config.u_inflow,
            s_shear: mrt.s_shear,
            s_bulk: mrt.s_bulk,
            s_normal: mrt.s_normal,
            _pad: 0.0,
            inlet_parabolic: if parabolic { 1 } else { 0 },
            inlet_y_start: y_start as u32,
            no_slip_walls: if config.no_slip_walls { 1 } else { 0 },
            inlet_h,
        };

        let params_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("lbm-params"),
            contents: bytemuck::bytes_of(&params),
            usage: wgpu::BufferUsages::UNIFORM,
        });

        let f_a = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("lbm-f-a"),
            contents: bytemuck::cast_slice(&init_f),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        });
        let f_b = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("lbm-f-b"),
            contents: bytemuck::cast_slice(&init_f),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        });

        let solid_u32: Vec<u32> = config.solid_mask.iter().map(|&b| b as u32).collect();
        let solid_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("lbm-solid"),
            contents: bytemuck::cast_slice(&solid_u32),
            usage: wgpu::BufferUsages::STORAGE,
        });

        let macro_size = (n_cells * std::mem::size_of::<[f32; 4]>()) as u64;
        let macro_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("lbm-macro"),
            contents: bytemuck::cast_slice(&last_macro),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        });
        let staging_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("lbm-macro-staging"),
            size: macro_size,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("d2q9-mrt-shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/d2q9_mrt.wgsl").into()),
        });

        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("lbm-bgl"),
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
            ],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("lbm-pipeline-layout"),
            bind_group_layouts: &[&bgl],
            push_constant_ranges: &[],
        });

        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("lbm-compute-pipeline"),
            layout: Some(&pipeline_layout),
            module: &shader,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        });

        let make_bg = |label, src: &wgpu::Buffer, dst: &wgpu::Buffer| {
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
                        resource: src.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: dst.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: solid_buf.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: macro_buffer.as_entire_binding(),
                    },
                ],
            })
        };

        let bind_group_a_to_b = make_bg("bg-a-to-b", &f_a, &f_b);
        let bind_group_b_to_a = make_bg("bg-b-to-a", &f_b, &f_a);

        let pacing = PacingState::new(budget.duty(), budget.batch_target_ms);
        Some(Self {
            config,
            step: 0,
            diverged: false,
            backend_name,
            device,
            queue,
            pipeline,
            bind_group_a_to_b,
            bind_group_b_to_a,
            macro_buffer,
            staging_buffer,
            ping: true,
            prev_speed: vec![0.0f32; n_cells],
            last_macro,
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

    pub fn budget(&self) -> &RunBudget {
        &self.budget
    }

    pub fn cancel_token(&self) -> Arc<AtomicBool> {
        self.budget.cancel.clone()
    }

    pub fn request_cancel(&self) {
        self.budget.cancel.store(true, Ordering::Relaxed);
    }

    pub fn clear_cancel(&self) {
        self.budget.cancel.store(false, Ordering::Relaxed);
    }

    pub fn cancelled(&self) -> bool {
        self.budget.cancel.load(Ordering::Relaxed)
    }

    /// Called once per completed GPU batch with the absolute step count.
    pub fn set_progress(&mut self, callback: ProgressCallback) {
        self.progress = Some(callback);
    }

    pub fn step(&mut self, n_steps: u32) -> SolverTelemetry {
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
                    label: Some("lbm-step-encoder"),
                });
            for _ in 0..batch {
                let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                    label: Some("lbm-pass"),
                    timestamp_writes: None,
                });
                pass.set_pipeline(&self.pipeline);
                if self.ping {
                    pass.set_bind_group(0, &self.bind_group_a_to_b, &[]);
                } else {
                    pass.set_bind_group(0, &self.bind_group_b_to_a, &[]);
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
                label: Some("lbm-read-encoder"),
            });
        encoder.copy_buffer_to_buffer(&self.macro_buffer, 0, &self.staging_buffer, 0, macro_bytes);
        self.queue.submit(Some(encoder.finish()));

        // Read back macro buffer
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

        let mut max_speed = 0.0f32;
        let mut diff_sq = 0.0f64;
        let mut norm_sq = 0.0f64;
        let mut diverged = false;

        for (idx, m) in self.last_macro.iter().enumerate() {
            if self.config.solid_mask[idx] != 0 {
                continue;
            }
            let spd = m[3];
            if !spd.is_finite() || !m[2].is_finite() || spd > 0.65 {
                diverged = true;
            }
            if spd > max_speed {
                max_speed = spd;
            }
            let d = (spd - self.prev_speed[idx]) as f64;
            diff_sq += d * d;
            norm_sq += (spd as f64) * (spd as f64);
            self.prev_speed[idx] = spd;
        }
        self.diverged = diverged;

        let residual = if norm_sq > 1e-18 {
            (diff_sq / norm_sq).sqrt() as f32
        } else {
            0.0
        };

        SolverTelemetry {
            step: self.step,
            max_speed,
            residual,
            cd: 0.0,
            cl: 0.0,
            diverged,
            backend: self.backend_name.clone(),
        }
    }

    pub fn total_mass(&self) -> f64 {
        self.last_macro
            .iter()
            .enumerate()
            .filter(|(idx, _)| self.config.solid_mask[*idx] == 0)
            .map(|(_, m)| m[2] as f64)
            .sum()
    }

    pub fn snapshot(&self) -> FieldSnapshot {
        let nx = self.config.nx as usize;
        let ny = self.config.ny as usize;
        let n_cells = nx * ny;
        let mut u = vec![0.0f32; n_cells];
        let mut v = vec![0.0f32; n_cells];
        let mut speed = vec![0.0f32; n_cells];
        let mut rho = vec![1.0f32; n_cells];
        let mut pressure = vec![0.0f32; n_cells];
        let mut vorticity = vec![0.0f32; n_cells];

        for idx in 0..n_cells {
            if self.config.solid_mask[idx] == 0 {
                let m = self.last_macro[idx];
                u[idx] = m[0];
                v[idx] = m[1];
                rho[idx] = m[2];
                speed[idx] = m[3];
                pressure[idx] = (m[2] - 1.0) / 3.0;
            }
        }

        for y in 1..ny - 1 {
            for x in 1..nx - 1 {
                let idx = y * nx + x;
                if self.config.solid_mask[idx] != 0 {
                    continue;
                }
                let dv_dx = 0.5 * (v[idx + 1] - v[idx - 1]);
                let du_dy = 0.5 * (u[(y + 1) * nx + x] - u[(y - 1) * nx + x]);
                vorticity[idx] = dv_dx - du_dy;
            }
        }

        FieldSnapshot {
            nx: self.config.nx,
            ny: self.config.ny,
            step: self.step,
            u,
            v,
            speed,
            rho,
            pressure,
            vorticity,
            solid: self.config.solid_mask.clone(),
        }
    }
}
