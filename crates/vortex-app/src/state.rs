use std::sync::Arc;

use gpui::RenderImage;
use image::{Frame, RgbaImage};
use smallvec::smallvec;
use vortex_ir::{CaseDocument, Colormap, FieldKind, SolverBackend};
use vortex_render::{CameraPreset, OrbitCamera, ViewportRenderer};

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
    pub active_ribbon_tab: RibbonTab,
    pub active_field: FieldKind,
    pub active_colormap: Colormap,
    pub agent_drawer_open: bool,
    pub console_open: bool,
    pub command_palette_open: bool,
    pub playing: bool,
    pub frame_step: u32,
    pub phase: f32,
    pub camera: OrbitCamera,
    pub renderer: ViewportRenderer,
    pub rendered_image: Option<Arc<RenderImage>>,
    pub console_logs: Vec<String>,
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
        let backend_name = renderer.backend_name().to_string();

        let mut state = Self {
            cases,
            active_case_idx: 0,
            active_ribbon_tab: RibbonTab::Post,
            active_field: FieldKind::VelocityMag,
            active_colormap: Colormap::Turbo,
            agent_drawer_open: true,
            console_open: false,
            command_palette_open: false,
            playing: false,
            frame_step: 4800,
            phase: 0.4,
            camera: OrbitCamera::default(),
            renderer,
            rendered_image: None,
            console_logs: vec![
                format!("[render] Initialized wgpu backend: {}", backend_name),
                "[ir] Loaded 3 preset CaseDocuments (Cylinder Re=100, Cavity Re=400, Supersonic Nozzle)".to_string(),
                "[solver] Ready -- GPU-LBM / OpenFOAM / PINN Surrogate IR active".to_string(),
            ],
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
            let default_field = if self.cases[idx].fluid.mach > 0.5 {
                FieldKind::Mach
            } else {
                FieldKind::VelocityMag
            };
            self.active_field = default_field;
            self.active_colormap = default_field.default_colormap();
            self.console_logs.push(format!(
                "[ir] Switched active document to '{}'",
                self.cases[idx].name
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
        self.refresh_viewport();
    }

    pub fn apply_camera_preset(&mut self, preset: CameraPreset) {
        self.camera.apply_preset(preset);
        self.refresh_viewport();
    }

    pub fn step_playback(&mut self) {
        self.frame_step += 50;
        self.phase += 0.35;
        self.refresh_viewport();
    }

    pub fn refresh_viewport(&mut self) {
        let frame = self.renderer.render_case(
            self.active_case(),
            self.active_field,
            self.active_colormap,
            &self.camera,
            self.phase,
            760,
            460,
        );
        if let Some(rgba_img) = RgbaImage::from_raw(frame.width, frame.height, frame.rgba) {
            let render_img = RenderImage::new(smallvec![Frame::new(rgba_img)]);
            self.rendered_image = Some(Arc::new(render_img));
        }
    }
}
