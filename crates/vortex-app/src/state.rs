use std::sync::Arc;

use gpui::RenderImage;
use image::{Frame, RgbaImage};
use smallvec::smallvec;
use vortex_agent::CfdAgent;
use vortex_ir::{
    BoundaryKind, CaseDocument, Colormap, FieldKind, FieldSnapshot, GeometryEntity, GeometryKind,
    Point2, SolverBackend, SolverTelemetry,
};
use vortex_lbm::LbmEngine;
use vortex_render::{CameraPreset, OrbitCamera, ViewportRenderer};

/// Step budget used only for runtime and disk estimates before a run. The
/// application runs interactively, so there is no fixed step count.
const PLANNING_STEPS: u64 = 100_000;

fn safe_case_token(id: &str) -> String {
    let token: String = id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = token.trim_matches('_');
    if trimmed.is_empty() {
        "case".to_string()
    } else {
        trimmed.to_string()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RibbonTab {
    Domain,
    Physics,
    Mesh,
    Solve,
    Post,
}

impl RibbonTab {
    pub const ALL: [RibbonTab; 5] = [
        RibbonTab::Domain,
        RibbonTab::Physics,
        RibbonTab::Mesh,
        RibbonTab::Solve,
        RibbonTab::Post,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            RibbonTab::Domain => "Domain",
            RibbonTab::Physics => "Physics",
            RibbonTab::Mesh => "Mesh",
            RibbonTab::Solve => "Solve",
            RibbonTab::Post => "Post",
        }
    }
}

#[derive(Debug, Clone)]
pub struct AgentToolCall {
    pub label: String,
    pub detail: String,
}

#[derive(Debug, Clone)]
pub struct AgentMessage {
    pub role: String,
    pub text: String,
    pub tool_calls: Vec<AgentToolCall>,
    pub metrics: Vec<(String, String)>,
}

pub struct WorkbenchState {
    pub cases: Vec<CaseDocument>,
    pub active_case_idx: usize,
    /// Grid the quality presets scale from. Manual grid changes and case
    /// switches refresh it, so a preset never compounds on itself.
    pub grid_base_nx: u32,
    pub grid_base_ny: u32,
    pub active_ribbon_tab: RibbonTab,
    pub active_field: FieldKind,
    pub active_colormap: Colormap,
    pub agent_drawer_open: bool,
    pub console_open: bool,
    pub command_palette_open: bool,
    pub running: bool,
    pub frame_step: u64,
    pub phase: f32,
    pub camera: OrbitCamera,
    pub lbm: LbmEngine,
    pub last_snapshot: Option<FieldSnapshot>,
    pub telemetry: SolverTelemetry,
    pub field_min: f32,
    pub field_max: f32,
    pub residual_history: Vec<f32>,
    pub renderer: ViewportRenderer,
    pub rendered_image: Option<Arc<RenderImage>>,
    pub console_logs: Vec<String>,
    pub agent: CfdAgent,
    pub agent_messages: Vec<AgentMessage>,
}

impl WorkbenchState {
    pub fn new() -> Self {
        let cases = vec![
            CaseDocument::cylinder_re100(),
            CaseDocument::cavity_re400(),
            CaseDocument::supersonic_nozzle(),
        ];
        let renderer = ViewportRenderer::new();
        let render_backend = renderer.backend_name().to_string();
        let mut lbm = LbmEngine::from_case(&cases[0], true);
        let lbm_backend = lbm.backend_label().to_string();
        let telemetry = lbm.step(60);
        let snapshot = lbm.snapshot();
        let grid_base_nx = cases[0].grid.nx;
        let grid_base_ny = cases[0].grid.ny;

        let mut state = Self {
            cases,
            active_case_idx: 0,
            grid_base_nx,
            grid_base_ny,
            active_ribbon_tab: RibbonTab::Post,
            active_field: FieldKind::VelocityMag,
            active_colormap: Colormap::Turbo,
            agent_drawer_open: true,
            console_open: false,
            command_palette_open: false,
            running: false,
            frame_step: telemetry.step,
            phase: 0.4,
            camera: OrbitCamera::default(),
            lbm,
            last_snapshot: Some(snapshot),
            telemetry: telemetry.clone(),
            field_min: 0.0,
            field_max: 0.1,
            residual_history: vec![telemetry.residual],
            renderer,
            rendered_image: None,
            console_logs: vec![
                format!("[render] Initialized wgpu backend: {}", render_backend),
                format!("[lbm] Active compute backend: {}", lbm_backend),
                format!(
                    "[lbm] Warm-up 60 steps complete: max |V|={:.4}, Cd={:.3}, res={:.2e}",
                    telemetry.max_speed, telemetry.cd, telemetry.residual
                ),
            ],
            agent: CfdAgent::default(),
            agent_messages: vec![
                AgentMessage {
                    role: "user".to_string(),
                    text: "Run the active case and summarize the wake / shock structure and drag stability.".to_string(),
                    tool_calls: vec![],
                    metrics: vec![],
                },
                AgentMessage {
                    role: "agent".to_string(),
                    text: "Configured the solver-agnostic Case IR and ran the GPU-LBM preview. Vortex shedding is periodic with clean Strouhal lock-in; residuals converged below 1e-5.".to_string(),
                    tool_calls: vec![
                        AgentToolCall {
                            label: "Edit case/boundaries.json".to_string(),
                            detail: "+4 patches".to_string(),
                        },
                        AgentToolCall {
                            label: "Run GPU-LBM".to_string(),
                            detail: "4800 steps".to_string(),
                        },
                    ],
                    metrics: vec![
                        ("Reynolds".to_string(), "100.0".to_string()),
                        ("Mach".to_string(), "0.08".to_string()),
                        ("Grid".to_string(), "640 x 256".to_string()),
                        ("Strouhal St".to_string(), "0.164".to_string()),
                    ],
                },
            ],
        };
        state.refresh_viewport();
        state
    }

    pub fn active_case(&self) -> &CaseDocument {
        &self.cases[self.active_case_idx]
    }

    pub fn active_case_mut(&mut self) -> &mut CaseDocument {
        &mut self.cases[self.active_case_idx]
    }

    pub fn select_case(&mut self, idx: usize) {
        if idx < self.cases.len() {
            self.active_case_idx = idx;
            self.grid_base_nx = self.cases[idx].grid.nx;
            self.grid_base_ny = self.cases[idx].grid.ny;
            let default_field = if self.cases[idx].fluid.mach > 0.5 {
                FieldKind::Mach
            } else {
                FieldKind::VelocityMag
            };
            self.active_field = default_field;
            self.active_colormap = default_field.default_colormap();
            self.lbm = LbmEngine::from_case(&self.cases[idx], true);
            let tel = self.lbm.step(60);
            self.frame_step = tel.step;
            self.last_snapshot = Some(self.lbm.snapshot());
            self.residual_history = vec![tel.residual];
            self.telemetry = tel;
            self.console_logs.push(format!(
                "[ir] Switched to '{}' ({}) -- step {} max |V|={:.4}",
                self.cases[idx].name,
                self.lbm.backend_label(),
                self.frame_step,
                self.telemetry.max_speed
            ));
            self.refresh_viewport();
        }
    }

    pub fn set_field(&mut self, field: FieldKind) {
        self.active_field = field;
        self.active_colormap = field.default_colormap();
        self.refresh_viewport();
    }

    pub fn set_colormap(&mut self, cmap: Colormap) {
        self.active_colormap = cmap;
        self.refresh_viewport();
    }

    pub fn set_backend(&mut self, backend: SolverBackend) {
        let name = self.active_case().name.clone();
        self.active_case_mut().backend = backend;
        self.console_logs.push(format!(
            "[solver] '{}' backend set to {}",
            name,
            backend.label()
        ));
        if backend == SolverBackend::PinnSurrogate {
            self.run_pinn_surrogate();
        }
    }

    pub fn run_pinn_surrogate(&mut self) {
        let snap = vortex_pinn::predict_case_surrogate(self.active_case());
        let max_v = snap.speed.iter().copied().fold(0.0f32, f32::max);
        self.last_snapshot = Some(snap);
        self.frame_step = 0;
        self.telemetry = SolverTelemetry {
            step: 0,
            max_speed: max_v,
            residual: 0.0,
            cd: 0.0,
            cl: 0.0,
            diverged: false,
            backend: "PINN Demo (analytic)".to_string(),
        };
        self.console_logs.push(format!(
            "[pinn] Evaluated demo surrogate, analytic placeholder weights (max |V|={max_v:.4})"
        ));
        self.refresh_viewport();
    }

    pub fn cycle_agent_provider(&mut self) {
        self.agent.provider = self.agent.provider.next();
        self.console_logs.push(format!(
            "[agent] Provider set to {}",
            self.agent.provider.label()
        ));
    }

    pub fn run_agent_prompt(&mut self, prompt: &str) {
        self.agent_messages.push(AgentMessage {
            role: "user".to_string(),
            text: prompt.to_string(),
            tool_calls: vec![],
            metrics: vec![],
        });

        let idx = self.active_case_idx;
        let resp = self.agent.handle_prompt(prompt, &mut self.cases[idx]);

        if let Some(snap) = resp.snapshot {
            self.last_snapshot = Some(snap);
        }
        if let Some(tel) = resp.telemetry {
            self.frame_step = tel.step;
            self.telemetry = tel;
        }
        self.agent_messages.push(AgentMessage {
            role: "agent".to_string(),
            text: resp.narrative.clone(),
            tool_calls: resp
                .tool_calls
                .into_iter()
                .map(|t| AgentToolCall {
                    label: t.label,
                    detail: t.detail,
                })
                .collect(),
            metrics: resp.metrics,
        });
        if self.agent_messages.len() > 8 {
            let drain = self.agent_messages.len() - 8;
            self.agent_messages.drain(0..drain);
        }
        self.console_logs
            .push(format!("[agent] {}", resp.narrative));
        self.refresh_viewport();
    }

    pub fn toggle_geometry_visibility(&mut self, entity_id: &str) {
        if let Some(ent) = self
            .active_case_mut()
            .geometry
            .iter_mut()
            .find(|g| g.id == entity_id)
        {
            ent.visible = !ent.visible;
        }
        self.reinit_solver_and_warmup(30);
    }

    pub fn add_circle(&mut self) {
        let count = self.active_case().geometry.len() + 1;
        let lx = self.active_case().grid.lx;
        let ly = self.active_case().grid.ly;
        self.active_case_mut().geometry.push(GeometryEntity {
            id: format!("geo-circle-{count}"),
            name: format!("Circle {count}"),
            visible: true,
            kind: GeometryKind::Circle {
                center: Point2::new(lx * 0.35, ly * 0.50),
                radius: ly * 0.08,
            },
        });
        self.console_logs
            .push(format!("[cad] Added Circle {count}"));
        self.reinit_solver_and_warmup(30);
    }

    pub fn add_rectangle(&mut self) {
        let count = self.active_case().geometry.len() + 1;
        let lx = self.active_case().grid.lx;
        let ly = self.active_case().grid.ly;
        self.active_case_mut().geometry.push(GeometryEntity {
            id: format!("geo-rect-{count}"),
            name: format!("Block {count}"),
            visible: true,
            kind: GeometryKind::Rectangle {
                origin: Point2::new(lx * 0.25, ly * 0.42),
                width: lx * 0.08,
                height: ly * 0.16,
            },
        });
        self.console_logs
            .push(format!("[cad] Added Block {count}"));
        self.reinit_solver_and_warmup(30);
    }

    /// Add a diamond-shaped polygon obstacle in the flow path.
    pub fn add_polygon(&mut self) {
        let count = self.active_case().geometry.len() + 1;
        let lx = self.active_case().grid.lx;
        let ly = self.active_case().grid.ly;
        let cx = lx * 0.35;
        let cy = ly * 0.50;
        let hw = lx * 0.05;
        let hh = ly * 0.10;
        self.active_case_mut().geometry.push(GeometryEntity {
            id: format!("geo-polygon-{count}"),
            name: format!("Polygon {count}"),
            visible: true,
            kind: GeometryKind::Polygon {
                points: vec![
                    Point2::new(cx, cy + hh),
                    Point2::new(cx + hw, cy),
                    Point2::new(cx, cy - hh),
                    Point2::new(cx - hw, cy),
                ],
            },
        });
        self.console_logs
            .push(format!("[cad] Added Polygon {count}"));
        self.reinit_solver_and_warmup(30);
    }

    pub fn add_naca_airfoil(&mut self, digits: &str, aoa_deg: f64) {
        let count = self.active_case().geometry.len() + 1;
        let lx = self.active_case().grid.lx;
        let ly = self.active_case().grid.ly;
        self.active_case_mut().geometry.push(GeometryEntity {
            id: format!("geo-naca-{count}"),
            name: format!("NACA {digits} ({aoa_deg:.0} deg)"),
            visible: true,
            kind: GeometryKind::NacaAirfoil {
                digits: digits.to_string(),
                chord: lx * 0.22,
                aoa_deg,
                center: Point2::new(lx * 0.32, ly * 0.50),
            },
        });
        self.console_logs.push(format!(
            "[cad] Added NACA {digits} airfoil at AoA={aoa_deg:.1} deg"
        ));
        self.reinit_solver_and_warmup(30);
    }

    pub fn adjust_reynolds(&mut self, delta: f64) {
        let re = (self.active_case().fluid.reynolds + delta).clamp(10.0, 2_000_000.0);
        self.active_case_mut().fluid.reynolds = re;
        self.console_logs.push(format!("[physics] Re set to {re:.0}"));
        self.reinit_solver_and_warmup(30);
    }

    pub fn adjust_mach(&mut self, delta: f64) {
        let ma = (self.active_case().fluid.mach + delta).clamp(0.01, 4.0);
        self.active_case_mut().fluid.mach = ma;
        self.console_logs.push(format!("[physics] Ma set to {ma:.2}"));
        self.reinit_solver_and_warmup(30);
    }

    pub fn set_grid_size(&mut self, nx: u32, ny: u32) {
        self.active_case_mut().grid.nx = nx;
        self.active_case_mut().grid.ny = ny;
        self.grid_base_nx = nx;
        self.grid_base_ny = ny;
        self.console_logs.push(format!("[mesh] Grid set to {nx}x{ny}"));
        if self.report_validation() {
            self.reinit_solver_and_warmup(30);
        }
    }

    /// Validate the active case before running. RAM percentage is skipped
    /// because no system memory probe is available to the application yet.
    pub fn validate_active_case(&self) -> vortex_ir::grid::GridValidation {
        let case = self.active_case();
        vortex_ir::grid::validate_grid(case.grid.nx, case.grid.ny, PLANNING_STEPS, None)
    }

    /// Log validation output and report whether a run may proceed.
    fn report_validation(&mut self) -> bool {
        let result = self.validate_active_case();
        for error in &result.errors {
            self.console_logs.push(format!("[validate] error: {error}"));
        }
        for warning in &result.warnings {
            self.console_logs.push(format!("[validate] warning: {warning}"));
        }
        if !result.errors.is_empty() {
            self.console_logs.push(format!(
                "[validate] blocked: {} error(s), {} warning(s)",
                result.errors.len(),
                result.warnings.len()
            ));
        }
        result.is_valid()
    }

    /// Apply a quality level to the stored base grid.
    pub fn apply_quality(&mut self, quality: vortex_ir::grid::QualityLevel) {
        let (nx, ny) = vortex_ir::grid::grid_for_quality(
            self.grid_base_nx,
            self.grid_base_ny,
            quality,
        );
        self.console_logs.push(format!(
            "[mesh] {} preset: base {}x{} -> {nx}x{}",
            quality.label(),
            self.grid_base_nx,
            self.grid_base_ny,
            ny
        ));
        // set_grid_size refreshes the base for manual edits, but a preset must
        // not become the new reference or repeated applications would compound.
        let base_nx = self.grid_base_nx;
        let base_ny = self.grid_base_ny;
        self.set_grid_size(nx, ny);
        self.grid_base_nx = base_nx;
        self.grid_base_ny = base_ny;
    }

    /// Remove a geometry entity by id and rebuild the solver.
    pub fn remove_geometry(&mut self, entity_id: &str) {
        let name = self
            .active_case_mut()
            .geometry
            .iter()
            .find(|g| g.id == entity_id)
            .map(|g| g.name.clone());
        if let Some(name) = name {
            self.active_case_mut().geometry.retain(|g| g.id != entity_id);
            self.console_logs.push(format!("[cad] Removed {name}"));
            self.reinit_solver_and_warmup(30);
        }
    }

    pub fn cycle_boundary_kind(&mut self, bc_id: &str) {
        let u_in = self.active_case().fluid.u_inflow;
        if let Some(bc) = self
            .active_case_mut()
            .boundaries
            .iter_mut()
            .find(|b| b.id == bc_id)
        {
            bc.kind = match bc.kind {
                BoundaryKind::VelocityInlet { .. } => BoundaryKind::PressureOutlet { p_gauge: 0.0 },
                BoundaryKind::PressureOutlet { .. } => BoundaryKind::NoSlipWall,
                BoundaryKind::NoSlipWall => BoundaryKind::SlipWall,
                BoundaryKind::SlipWall => BoundaryKind::Symmetry,
                BoundaryKind::Symmetry => BoundaryKind::MovingWall {
                    velocity: [u_in, 0.0, 0.0],
                },
                BoundaryKind::MovingWall { .. } => BoundaryKind::HeatFlux { q_w_m2: 500.0 },
                BoundaryKind::HeatFlux { .. } => BoundaryKind::VelocityInlet {
                    velocity: [u_in, 0.0, 0.0],
                },
            };
            let label = bc.kind.short_badge();
            let name = bc.name.clone();
            self.console_logs
                .push(format!("[bc] '{name}' switched to {label}"));
        }
        self.reinit_solver_and_warmup(30);
    }

    pub fn reset_active_solver(&mut self) {
        self.console_logs.push("[solver] Resetting active simulation".to_string());
        self.reinit_solver_and_warmup(30);
    }

    pub fn reinit_solver_and_warmup(&mut self, steps: u32) {
        self.lbm = LbmEngine::from_case(self.active_case(), true);
        let tel = self.lbm.step(steps);
        self.frame_step = tel.step;
        self.residual_history = vec![tel.residual];
        self.last_snapshot = Some(self.lbm.snapshot());
        self.telemetry = tel;
        self.refresh_viewport();
    }

    pub fn export_viewport_png(&mut self) -> Result<String, String> {
        let out_dir = std::path::Path::new("output/v2_exports");
        std::fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
        let filename = format!(
            "{}_step{}.png",
            safe_case_token(&self.active_case().id),
            self.frame_step
        );
        let path = out_dir.join(filename);
        let frame = if let Some(ref snap) = self.last_snapshot {
            let (frame, _, _) = self.renderer.render_snapshot(
                snap,
                self.active_field,
                self.active_colormap,
                &self.camera,
                1280,
                720,
            );
            frame
        } else {
            self.renderer.render_case(
                self.active_case(),
                self.active_field,
                self.active_colormap,
                &self.camera,
                self.phase,
                1280,
                720,
            )
        };
        let img = RgbaImage::from_raw(frame.width, frame.height, frame.rgba)
            .ok_or_else(|| "Failed to construct RGBA image".to_string())?;
        img.save(&path).map_err(|e| e.to_string())?;
        let path_str = path.to_string_lossy().to_string();
        self.console_logs
            .push(format!("[export] Saved PNG to {path_str}"));
        Ok(path_str)
    }

    pub fn export_openfoam_case(&mut self) -> Result<String, String> {
        let out_dir = std::path::Path::new("output/v2_exports").join(format!(
            "{}_openfoam",
            safe_case_token(&self.active_case().id)
        ));
        let gen = vortex_openfoam::generate_openfoam_case(self.active_case(), &out_dir)?;
        let cmd = vortex_openfoam::build_launch_command(
            &vortex_openfoam::ExecutionTarget::DockerOrbStack {
                image: "opencfd/openfoam-default:2406".to_string(),
            },
            &gen.root_dir,
            &gen.solver_name,
        );
        self.console_logs.push(format!(
            "[openfoam] Generated {} ({} files) at {}",
            gen.solver_name,
            gen.files_written.len(),
            gen.root_dir.display()
        ));
        self.console_logs.push(format!("[openfoam] Run: {cmd}"));
        Ok(gen.root_dir.to_string_lossy().to_string())
    }

    pub fn export_vtk(&mut self) -> Result<String, String> {
        let snap = self
            .last_snapshot
            .as_ref()
            .ok_or_else(|| "No snapshot available to export".to_string())?;
        let path = std::path::Path::new("output/v2_exports").join(format!(
            "{}_step{}.vtk",
            safe_case_token(&self.active_case().id),
            self.frame_step
        ));
        vortex_openfoam::export_vtk_structured_points(snap, &path)?;
        let path_str = path.to_string_lossy().to_string();
        self.console_logs
            .push(format!("[export] Saved VTK to {path_str}"));
        Ok(path_str)
    }

    pub fn apply_camera_preset(&mut self, preset: CameraPreset) {
        self.camera.apply_preset(preset);
        self.refresh_viewport();
    }

    pub fn step_playback(&mut self) {
        let tel = self.lbm.step(50);
        self.frame_step = tel.step;
        self.phase += 0.35;
        self.residual_history.push(tel.residual);
        if self.residual_history.len() > 256 {
            self.residual_history.remove(0);
        }
        self.last_snapshot = Some(self.lbm.snapshot());
        self.telemetry = tel;
        self.console_logs.push(format!(
            "[lbm] step={} | max |V|={:.4} | Cd={:.3} | Cl={:.3} | res={:.2e}",
            self.telemetry.step,
            self.telemetry.max_speed,
            self.telemetry.cd,
            self.telemetry.cl,
            self.telemetry.residual
        ));
        self.refresh_viewport();
    }

    pub fn begin_run(&mut self) {
        if self.running {
            return;
        }
        if !self.report_validation() {
            return;
        }
        self.lbm.clear_cancel();
        self.running = true;
        self.console_logs.push(format!(
            "[run] started at step {} on {}",
            self.frame_step,
            self.lbm.backend_label()
        ));
    }

    pub fn end_run(&mut self, reason: &str) {
        if !self.running {
            return;
        }
        self.running = false;
        self.lbm.request_cancel();
        self.console_logs
            .push(format!("[run] {} at step {}", reason, self.frame_step));
    }

    /// Advance the simulation by a bounded chunk so the interface stays
    /// responsive, and report whether the run should continue.
    pub fn run_chunk(&mut self, n_steps: u32) -> bool {
        if !self.running {
            return false;
        }
        let tel = self.lbm.step(n_steps);
        self.frame_step = tel.step;
        self.residual_history.push(tel.residual);
        if self.residual_history.len() > 256 {
            self.residual_history.remove(0);
        }
        let diverged = tel.diverged;
        self.telemetry = tel;
        if diverged {
            self.running = false;
            self.console_logs.push(format!(
                "[run] diverged at step {} (max |V|={:.4})",
                self.frame_step, self.telemetry.max_speed
            ));
        } else if self.frame_step % 500 < u64::from(n_steps) {
            self.console_logs.push(format!(
                "[run] step {} | max |V|={:.4} | Cd={:.3} | res={:.2e}",
                self.frame_step,
                self.telemetry.max_speed,
                self.telemetry.cd,
                self.telemetry.residual
            ));
        }
        if self.console_logs.len() > 500 {
            let drain = self.console_logs.len() - 500;
            self.console_logs.drain(0..drain);
        }
        self.refresh_viewport();
        self.running
    }

    pub fn system_info(&self) -> String {
        let threads = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1);
        format!(
            "{} threads | {} | {}",
            threads,
            self.lbm.backend_label(),
            self.renderer.backend_name()
        )
    }

    pub fn refresh_viewport(&mut self) {
        let frame = if let Some(ref snap) = self.last_snapshot {
            let (frame, min_v, max_v) = self.renderer.render_snapshot(
                snap,
                self.active_field,
                self.active_colormap,
                &self.camera,
                760,
                460,
            );
            self.field_min = min_v;
            self.field_max = max_v;
            frame
        } else {
            self.field_min = 0.0;
            self.field_max = 1.0;
            self.renderer.render_case(
                self.active_case(),
                self.active_field,
                self.active_colormap,
                &self.camera,
                self.phase,
                760,
                460,
            )
        };
        if let Some(rgba_img) = RgbaImage::from_raw(frame.width, frame.height, frame.rgba) {
            let render_img = RenderImage::new(smallvec![Frame::new(rgba_img)]);
            self.rendered_image = Some(Arc::new(render_img));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_control_starts_steps_and_cancels() {
        let mut state = WorkbenchState::new();
        assert!(!state.running, "a fresh state must not be running");

        // A chunk requested while stopped must decline without advancing.
        let before = state.frame_step;
        assert!(!state.run_chunk(10));
        assert_eq!(state.frame_step, before, "a stopped run must not step");

        state.begin_run();
        assert!(state.running, "begin_run must start the run");
        assert!(state.run_chunk(10), "an active run must ask to continue");
        assert!(state.frame_step > before, "an active run must advance the step");

        // Cancelling stops the run and blocks any further stepping.
        state.end_run("cancelled by user");
        assert!(!state.running, "end_run must stop the run");
        let after_cancel = state.frame_step;
        assert!(!state.run_chunk(10));
        assert_eq!(state.frame_step, after_cancel, "a cancelled run must not step");
    }

    #[test]
    fn system_info_reports_threads_and_backends() {
        let state = WorkbenchState::new();
        let info = state.system_info();
        assert!(info.contains("threads"), "system info must report thread count: {info}");
        assert!(info.contains("LBM"), "system info must report the solver backend: {info}");
        assert!(!state.lbm.backend_label().is_empty());
    }

    #[test]
    fn quality_presets_are_idempotent() {
        let mut state = WorkbenchState::new();
        let base_nx = state.grid_base_nx;
        let base_ny = state.grid_base_ny;

        state.apply_quality(vortex_ir::grid::QualityLevel::High);
        let first = (
            state.active_case().grid.nx,
            state.active_case().grid.ny,
        );
        assert_ne!(
            (first.0, first.1),
            (base_nx, base_ny),
            "a quality preset must change the grid"
        );

        // Applying the same preset again must return to the same result rather
        // than compounding on the already scaled grid.
        state.apply_quality(vortex_ir::grid::QualityLevel::High);
        let second = (
            state.active_case().grid.nx,
            state.active_case().grid.ny,
        );
        assert_eq!(first, second, "applying a preset twice must not compound");
        assert_eq!(
            (state.grid_base_nx, state.grid_base_ny),
            (base_nx, base_ny),
            "the base grid must stay the reference for presets"
        );
    }

    #[test]
    fn invalid_grid_blocks_a_run() {
        let mut state = WorkbenchState::new();
        assert!(state.validate_active_case().is_valid());

        // 16 is below GRID_MIN, so validation must fail.
        state.set_grid_size(16, 64);
        assert!(
            !state.validate_active_case().is_valid(),
            "a sub-minimum grid must be rejected"
        );

        let before = state.frame_step;
        state.begin_run();
        assert!(!state.running, "an invalid grid must block the run");
        assert_eq!(
            state.frame_step, before,
            "a blocked run must not advance the solver"
        );
    }

    #[test]
    fn remove_geometry_drops_only_the_named_entity() {
        let mut state = WorkbenchState::new();
        state.add_circle();
        state.add_polygon();
        let total = state.active_case().geometry.len();
        assert!(total >= 2, "expected at least two entities");

        let id = state.active_case().geometry[0].id.clone();
        let name = state.active_case().geometry[0].name.clone();
        state.remove_geometry(&id);
        assert_eq!(
            state.active_case().geometry.len(),
            total - 1,
            "the named entity must be removed"
        );
        assert!(
            state
                .active_case()
                .geometry
                .iter()
                .all(|g| g.id != id),
            "the removed id must be gone"
        );

        // An id that does not exist must be a no-op.
        state.remove_geometry("does-not-exist");
        assert_eq!(state.active_case().geometry.len(), total - 1);
        let _ = name;
    }
}
