use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

use bytemuck::{Pod, Zeroable};
use vortex_ir::{FieldSnapshot3D, SolverTelemetry};
use wgpu::util::DeviceExt;

use crate::budget::{PacingState, ProgressCallback, RunBudget};
use crate::config3d::{CaseMode3D, LbmConfig3D};
use crate::lattice3d::{feq3d, NUM_DIRS_3D};
use crate::thermal::ThermalConfig3D;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuParams3D {
    nx: u32,
    ny: u32,
    nz: u32,
    mode: u32,
    u_inflow: f32,
    tau: f32,
    use_les: u32,
    cs_smagorinsky: f32,
    free_slip_sides: u32,
    internal_flow: u32,
    omega_max: f32,
    trt: u32,
}

struct Thermal3DGpu {
    _params_buf: wgpu::Buffer,
    theta_buffer: wgpu::Buffer,
    theta_staging: wgpu::Buffer,
    pipeline: wgpu::ComputePipeline,
    bg_a_to_b: wgpu::BindGroup,
    bg_b_to_a: wgpu::BindGroup,
    g_ping: bool,
    cfg: ThermalConfig3D,
}

pub struct GpuLbmSolver3D {
    pub config: LbmConfig3D,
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
    thermal: Option<Thermal3DGpu>,
    budget: RunBudget,
    pacing: PacingState,
    progress: Option<ProgressCallback>,
}

impl GpuLbmSolver3D {
    pub fn try_new(config: LbmConfig3D) -> Option<Self> {
        let budget = RunBudget::from_env().unwrap_or_else(|e| {
            eprintln!("vortex-lbm: ignoring invalid budget configuration: {e}");
            RunBudget::default()
        });
        Self::try_new_with_budget(config, budget)
    }

    pub fn try_new_with_budget(config: LbmConfig3D, budget: RunBudget) -> Option<Self> {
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
        let backend_name = format!("GPU-LBM-3D ({:?})", info.backend);

        let adapter_limits = adapter.limits();
        let mut required_limits = wgpu::Limits::default();
        required_limits.max_storage_buffer_binding_size =
            adapter_limits.max_storage_buffer_binding_size;
        required_limits.max_buffer_size = adapter_limits.max_buffer_size;

        let n_cells = (config.nx as usize) * (config.ny as usize) * (config.nz as usize);
        let f_bytes = (n_cells * NUM_DIRS_3D * std::mem::size_of::<f32>()) as u64;
        if f_bytes > required_limits.max_storage_buffer_binding_size as u64
            || f_bytes > required_limits.max_buffer_size
        {
            return None;
        }

        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("vortex-lbm-3d-gpu-device"),
                required_features: wgpu::Features::empty(),
                required_limits,
                memory_hints: wgpu::MemoryHints::Performance,
            },
            None,
        ))
        .ok()?;

        let mut init_f = vec![0.0f32; n_cells * NUM_DIRS_3D];
        let mut last_macro = vec![[0.0f32, 0.0, 0.0, 1.0]; n_cells];
        let mut prev_speed = vec![0.0f32; n_cells];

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
            last_macro[idx] = [ux, 0.0, 0.0, 1.0];
            prev_speed[idx] = ux.abs();
            for i in 0..NUM_DIRS_3D {
                init_f[i * n_cells + idx] = feq3d(i, 1.0, ux, 0.0, 0.0);
            }
        }

        let params = GpuParams3D {
            nx: config.nx,
            ny: config.ny,
            nz: config.nz,
            mode: if config.mode == CaseMode3D::LidCavity {
                0
            } else {
                1
            },
            u_inflow: config.u_inflow,
            tau: config.tau,
            use_les: if config.use_les { 1 } else { 0 },
            cs_smagorinsky: config.cs_smagorinsky,
            free_slip_sides: if config.quarter_symmetry {
                3
            } else if config.open_sides {
                2
            } else if config.free_slip_sides {
                1
            } else {
                0
            },
            internal_flow: if config.internal_flow { 1 } else { 0 },
            omega_max: config.omega_max,
            trt: if config.trt { 1 } else { 0 },
        };

        let params_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("lbm3d-params"),
            contents: bytemuck::bytes_of(&params),
            usage: wgpu::BufferUsages::UNIFORM,
        });

        let f_a = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("lbm3d-f-a"),
            contents: bytemuck::cast_slice(&init_f),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        });
        let f_b = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("lbm3d-f-b"),
            contents: bytemuck::cast_slice(&init_f),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        });

        let solid_u32: Vec<u32> = config.solid_mask.iter().map(|&b| b as u32).collect();
        let solid_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("lbm3d-solid"),
            contents: bytemuck::cast_slice(&solid_u32),
            usage: wgpu::BufferUsages::STORAGE,
        });

        let bouzidi_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("lbm3d-bouzidi-q"),
            contents: bytemuck::cast_slice(&config.bouzidi_q),
            usage: wgpu::BufferUsages::STORAGE,
        });

        let macro_size = (n_cells * std::mem::size_of::<[f32; 4]>()) as u64;
        let macro_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("lbm3d-macro"),
            contents: bytemuck::cast_slice(&last_macro),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        });
        let staging_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("lbm3d-macro-staging"),
            size: macro_size,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("d3q19-reg-shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/d3q19_reg.wgsl").into()),
        });

        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("lbm3d-bgl"),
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
            ],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("lbm3d-pipeline-layout"),
            bind_group_layouts: &[&bgl],
            push_constant_ranges: &[],
        });

        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("lbm3d-compute-pipeline"),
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
                    wgpu::BindGroupEntry {
                        binding: 5,
                        resource: bouzidi_buf.as_entire_binding(),
                    },
                ],
            })
        };

        let bind_group_a_to_b = make_bg("bg3d-a-to-b", &f_a, &f_b);
        let bind_group_b_to_a = make_bg("bg3d-b-to-a", &f_b, &f_a);

        let thermal = if let Some(tc) = config.thermal.clone() {
            let g_init = vec![0.0f32; n_cells * 7];
            let g_a = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("thermal3d-g-a"),
                contents: bytemuck::cast_slice(&g_init),
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            });
            let g_b = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("thermal3d-g-b"),
                contents: bytemuck::cast_slice(&g_init),
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            });
            let theta_zero = vec![0.0f32; n_cells];
            let theta_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("thermal3d-theta"),
                contents: bytemuck::cast_slice(&theta_zero),
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            });
            let theta_staging = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("thermal3d-theta-staging"),
                size: (n_cells * std::mem::size_of::<f32>()) as u64,
                usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            #[repr(C)]
            #[derive(Clone, Copy, Pod, Zeroable)]
            struct ThermalParams3D {
                nx: u32,
                ny: u32,
                nz: u32,
                wall_fixed: u32,
                forced_inlet: u32,
                _pad0: u32,
                _pad1: u32,
                _pad2: u32,
                tau_t: f32,
                u_inflow: f32,
                theta_wall: f32,
                theta_inlet: f32,
            }
            let tp = ThermalParams3D {
                nx: tc.nx,
                ny: tc.ny,
                nz: tc.nz,
                wall_fixed: tc.wall_fixed as u32,
                forced_inlet: 1,
                _pad0: if config.open_sides { 1 } else { 0 },
                _pad1: 0,
                _pad2: 0,
                tau_t: tc.tau_t,
                u_inflow: tc.u_inflow,
                theta_wall: tc.theta_wall,
                theta_inlet: tc.theta_inlet,
            };
            let params_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("thermal3d-params"),
                contents: bytemuck::bytes_of(&tp),
                usage: wgpu::BufferUsages::UNIFORM,
            });
            let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("d3q7-thermal-shader"),
                source: wgpu::ShaderSource::Wgsl(include_str!("shaders/d3q7_thermal.wgsl").into()),
            });
            let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("thermal3d-bgl"),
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
                            ty: wgpu::BufferBindingType::Storage { read_only: true },
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 3,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Storage { read_only: false },
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 4,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Storage { read_only: true },
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 5,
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
            let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("thermal3d-layout"),
                bind_group_layouts: &[&bgl],
                push_constant_ranges: &[],
            });
            let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("thermal3d-pipeline"),
                layout: Some(&pl),
                module: &shader,
                entry_point: Some("main"),
                compilation_options: Default::default(),
                cache: None,
            });
            let make_bg_t = |label, gi: &wgpu::Buffer, go: &wgpu::Buffer| {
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
                            resource: macro_buffer.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: gi.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: go.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 4,
                            resource: solid_buf.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 5,
                            resource: theta_buffer.as_entire_binding(),
                        },
                    ],
                })
            };
            let bg_a_to_b = make_bg_t("thermal3d-a-to-b", &g_a, &g_b);
            let bg_b_to_a = make_bg_t("thermal3d-b-to-a", &g_b, &g_a);
            Some(Thermal3DGpu {
                _params_buf: params_buf,
                theta_buffer,
                theta_staging,
                pipeline,
                bg_a_to_b,
                bg_b_to_a,
                g_ping: true,
                cfg: tc,
            })
        } else {
            None
        };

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
            prev_speed,
            last_macro,
            thermal,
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
        if self.diverged {
            return SolverTelemetry {
                step: self.step,
                max_speed: 0.0,
                residual: 0.0,
                cd: 0.0,
                cl: 0.0,
                diverged: true,
                backend: self.backend_name.clone(),
            };
        }

        let wg_x = self.config.nx.div_ceil(4);
        let wg_y = self.config.ny.div_ceil(4);
        let wg_z = self.config.nz.div_ceil(4);

        let mut remaining_passes = n_steps;
        while remaining_passes > 0 {
            if self.cancelled() {
                break;
            }
            let batch_passes = self.pacing.passes_for_next_batch(remaining_passes);
            let t0 = Instant::now();
            let mut encoder = self
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("lbm3d-step-encoder"),
                });
            for _ in 0..batch_passes {
                let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                    label: Some("lbm3d-pass"),
                    timestamp_writes: None,
                });
                pass.set_pipeline(&self.pipeline);
                if self.ping {
                    pass.set_bind_group(0, &self.bind_group_a_to_b, &[]);
                } else {
                    pass.set_bind_group(0, &self.bind_group_b_to_a, &[]);
                }
                pass.dispatch_workgroups(wg_x, wg_y, wg_z);
                drop(pass);
                if let Some(th) = self.thermal.as_mut() {
                    let mut tpass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                        label: Some("thermal3d-pass"),
                        timestamp_writes: None,
                    });
                    tpass.set_pipeline(&th.pipeline);
                    if th.g_ping {
                        tpass.set_bind_group(0, &th.bg_a_to_b, &[]);
                    } else {
                        tpass.set_bind_group(0, &th.bg_b_to_a, &[]);
                    }
                    tpass.dispatch_workgroups(wg_x, wg_y, wg_z);
                    th.g_ping = !th.g_ping;
                }
                self.ping = !self.ping;
                self.step += 1;
            }
            self.queue.submit(Some(encoder.finish()));
            self.device.poll(wgpu::Maintain::Wait);
            self.pacing.observe(t0.elapsed(), batch_passes);
            if let Some(cb) = &self.progress {
                cb(self.step);
            }
            remaining_passes -= batch_passes;
            if self.cancelled() {
                break;
            }
            self.pacing.sleep_pending(&self.budget.cancel);
        }

        let macro_bytes = (self.last_macro.len() * std::mem::size_of::<[f32; 4]>()) as u64;
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("lbm3d-read-encoder"),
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

        let mut max_speed = 0.0f32;
        let mut diff_sq = 0.0f64;
        let mut norm_sq = 0.0f64;

        for (idx, m) in self.last_macro.iter().enumerate() {
            let spd = (m[0] * m[0] + m[1] * m[1] + m[2] * m[2]).sqrt();
            if !spd.is_finite() || spd > 0.6 {
                self.diverged = true;
            }
            if spd > max_speed {
                max_speed = spd;
            }
            let d = (spd - self.prev_speed[idx]) as f64;
            diff_sq += d * d;
            norm_sq += (spd as f64) * (spd as f64);
            self.prev_speed[idx] = spd;
        }

        let residual = if norm_sq > 1e-12 {
            (diff_sq / norm_sq).sqrt() as f32
        } else {
            0.0
        };

        let (cd, cl) =
            if self.config.mode == CaseMode3D::ExternalFlow && self.config.thermal.is_none() {
                let snap = self.snapshot_3d();
                let surf = crate::surface3d::extract_surface_3d(
                    &snap,
                    self.config.nx as f64,
                    self.config.ny as f64,
                    self.config.nz as f64,
                    self.config.u_inflow,
                    self.config.ref_area,
                );
                (surf.cd, surf.cl)
            } else {
                (0.0, 0.0)
            };

        SolverTelemetry {
            step: self.step,
            max_speed,
            residual,
            cd,
            cl,
            diverged: self.diverged,
            backend: self.backend_name.clone(),
        }
    }

    pub fn read_temperature(&mut self) -> Option<Vec<f32>> {
        let th = self.thermal.as_mut()?;
        let n = (th.cfg.nx as usize) * (th.cfg.ny as usize) * (th.cfg.nz as usize);
        let bytes = (n * std::mem::size_of::<f32>()) as u64;
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("thermal3d-read-encoder"),
            });
        encoder.copy_buffer_to_buffer(&th.theta_buffer, 0, &th.theta_staging, 0, bytes);
        self.queue.submit(Some(encoder.finish()));
        let slice = th.theta_staging.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |res| {
            let _ = tx.send(res);
        });
        self.device.poll(wgpu::Maintain::Wait);
        if matches!(rx.recv(), Ok(Ok(()))) {
            let view = slice.get_mapped_range();
            let data: &[f32] = bytemuck::cast_slice(&view);
            let out = data.to_vec();
            drop(view);
            th.theta_staging.unmap();
            Some(out)
        } else {
            None
        }
    }

    pub fn total_mass(&self) -> f64 {
        self.last_macro
            .iter()
            .enumerate()
            .filter(|(idx, _)| self.config.solid_mask[*idx] == 0)
            .map(|(_, m)| m[3] as f64)
            .sum()
    }

    pub fn snapshot_3d(&self) -> FieldSnapshot3D {
        let n = self.last_macro.len();
        let mut u = Vec::with_capacity(n);
        let mut v = Vec::with_capacity(n);
        let mut w = Vec::with_capacity(n);
        let mut speed = Vec::with_capacity(n);
        let mut rho = Vec::with_capacity(n);
        let mut pressure = Vec::with_capacity(n);

        for m in &self.last_macro {
            u.push(m[0]);
            v.push(m[1]);
            w.push(m[2]);
            speed.push((m[0] * m[0] + m[1] * m[1] + m[2] * m[2]).sqrt());
            rho.push(m[3]);
            pressure.push((m[3] - 1.0) / 3.0);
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
}
