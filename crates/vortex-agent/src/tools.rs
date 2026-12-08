use std::path::Path;

use vortex_ir::{
    CaseDocument, FieldSnapshot, GeometryEntity, GeometryKind, Point2, SolverBackend,
    SolverTelemetry,
};
use vortex_lbm::LbmEngine;

#[derive(Debug, Clone)]
pub enum CfdToolCall {
    SetReynolds(f64),
    SetMach(f64),
    AddNacaAirfoil { digits: String, aoa_deg: f64 },
    SwitchBackend(SolverBackend),
    RunLbmPreview { steps: u32 },
    RunPinnSurrogate,
    ExportOpenFoam { out_dir: String },
    DiagnoseCase,
}

#[derive(Debug, Clone)]
pub struct ExecutedTool {
    pub label: String,
    pub detail: String,
}

pub struct ToolExecutionResult {
    pub executed: ExecutedTool,
    pub snapshot: Option<FieldSnapshot>,
    pub telemetry: Option<SolverTelemetry>,
    pub metrics: Vec<(String, String)>,
    pub note: String,
}

pub fn execute_tool(tool: CfdToolCall, case: &mut CaseDocument) -> ToolExecutionResult {
    match tool {
        CfdToolCall::SetReynolds(re) => {
            let clamped = re.clamp(10.0, 2_000_000.0);
            case.fluid.reynolds = clamped;
            ToolExecutionResult {
                executed: ExecutedTool {
                    label: "Edit case/fluid.json".to_string(),
                    detail: format!("Re = {clamped:.0}"),
                },
                snapshot: None,
                telemetry: None,
                metrics: vec![("Reynolds".to_string(), format!("{clamped:.0}"))],
                note: format!("Updated Reynolds number to {clamped:.0}."),
            }
        }
        CfdToolCall::SetMach(ma) => {
            let clamped = ma.clamp(0.01, 4.0);
            case.fluid.mach = clamped;
            ToolExecutionResult {
                executed: ExecutedTool {
                    label: "Edit case/fluid.json".to_string(),
                    detail: format!("Ma = {clamped:.2}"),
                },
                snapshot: None,
                telemetry: None,
                metrics: vec![("Mach".to_string(), format!("{clamped:.2}"))],
                note: format!("Updated Mach number to {clamped:.2}."),
            }
        }
        CfdToolCall::AddNacaAirfoil { digits, aoa_deg } => {
            let idx = case.geometry.len() + 1;
            case.geometry.push(GeometryEntity {
                id: format!("geo-agent-naca-{idx}"),
                name: format!("NACA {digits} ({aoa_deg:.0} deg)"),
                visible: true,
                kind: GeometryKind::NacaAirfoil {
                    digits: digits.clone(),
                    chord: case.grid.lx * 0.22,
                    aoa_deg,
                    center: Point2::new(case.grid.lx * 0.32, case.grid.ly * 0.50),
                },
            });
            ToolExecutionResult {
                executed: ExecutedTool {
                    label: "Edit case/geometry.json".to_string(),
                    detail: format!("+ NACA {digits}"),
                },
                snapshot: None,
                telemetry: None,
                metrics: vec![
                    ("Airfoil".to_string(), format!("NACA {digits}")),
                    ("AoA".to_string(), format!("{aoa_deg:.1} deg")),
                ],
                note: format!("Inserted NACA {digits} at {aoa_deg:.1} deg angle of attack."),
            }
        }
        CfdToolCall::SwitchBackend(backend) => {
            case.backend = backend;
            ToolExecutionResult {
                executed: ExecutedTool {
                    label: "Set solver backend".to_string(),
                    detail: backend.label().to_string(),
                },
                snapshot: None,
                telemetry: None,
                metrics: vec![("Backend".to_string(), backend.label().to_string())],
                note: format!("Switched active backend to {}.", backend.label()),
            }
        }
        CfdToolCall::RunLbmPreview { steps } => {
            let mut engine = LbmEngine::from_case(case, true);
            let tel = engine.step(steps);
            let snap = engine.snapshot();
            ToolExecutionResult {
                executed: ExecutedTool {
                    label: "Run GPU-LBM".to_string(),
                    detail: format!("{steps} steps"),
                },
                snapshot: Some(snap),
                telemetry: Some(tel.clone()),
                metrics: vec![
                    ("Max |V|".to_string(), format!("{:.4}", tel.max_speed)),
                    ("Cd".to_string(), format!("{:.3}", tel.cd)),
                    ("Residual".to_string(), format!("{:.2e}", tel.residual)),
                ],
                note: format!(
                    "Ran {steps} LBM steps on {} (max |V|={:.4}, Cd={:.3}).",
                    tel.backend, tel.max_speed, tel.cd
                ),
            }
        }
        CfdToolCall::RunPinnSurrogate => {
            case.backend = SolverBackend::PinnSurrogate;
            let snap = vortex_pinn::predict_case_surrogate(case);
            let max_v = snap.speed.iter().copied().fold(0.0f32, f32::max);
            ToolExecutionResult {
                executed: ExecutedTool {
                    label: "Run PINN Surrogate".to_string(),
                    detail: format!("Re={:.0}", case.fluid.reynolds),
                },
                snapshot: Some(snap),
                telemetry: Some(SolverTelemetry {
                    step: 0,
                    max_speed: max_v,
                    residual: 0.0,
                    cd: 0.0,
                    cl: 0.0,
                    diverged: false,
                    backend: "PINN Surrogate".to_string(),
                }),
                metrics: vec![
                    ("Surrogate".to_string(), "Fourier-PINN".to_string()),
                    ("Max |V|".to_string(), format!("{max_v:.4}")),
                ],
                note: format!(
                    "Evaluated Fourier-PINN surrogate at Re={:.0} (max |V|={max_v:.4}).",
                    case.fluid.reynolds
                ),
            }
        }
        CfdToolCall::ExportOpenFoam { out_dir } => {
            match vortex_openfoam::generate_openfoam_case(case, Path::new(&out_dir)) {
                Ok(gen) => ToolExecutionResult {
                    executed: ExecutedTool {
                        label: "Export OpenFOAM".to_string(),
                        detail: gen.solver_name.clone(),
                    },
                    snapshot: None,
                    telemetry: None,
                    metrics: vec![
                        ("OpenFOAM Solver".to_string(), gen.solver_name),
                        ("Files".to_string(), gen.files_written.len().to_string()),
                    ],
                    note: format!("Generated OpenFOAM case at {out_dir}."),
                },
                Err(e) => ToolExecutionResult {
                    executed: ExecutedTool {
                        label: "Export OpenFOAM".to_string(),
                        detail: "failed".to_string(),
                    },
                    snapshot: None,
                    telemetry: None,
                    metrics: vec![],
                    note: format!("OpenFOAM export failed: {e}"),
                },
            }
        }
        CfdToolCall::DiagnoseCase => {
            let solver_rec = vortex_openfoam::select_openfoam_solver(case);
            let regime = if case.fluid.mach > 0.8 {
                "Transonic / Supersonic"
            } else if case.fluid.reynolds > 2000.0 {
                "Turbulent (LES/RANS recommended)"
            } else {
                "Laminar / Transitional"
            };
            ToolExecutionResult {
                executed: ExecutedTool {
                    label: "Inspect Case IR".to_string(),
                    detail: format!("{}x{}", case.grid.nx, case.grid.ny),
                },
                snapshot: None,
                telemetry: None,
                metrics: vec![
                    ("Regime".to_string(), regime.to_string()),
                    ("OpenFOAM Target".to_string(), solver_rec.to_string()),
                    ("Obstacles".to_string(), case.geometry.len().to_string()),
                ],
                note: format!(
                    "Case '{}' is in the {} regime; recommended OpenFOAM solver is {}.",
                    case.name, regime, solver_rec
                ),
            }
        }
    }
}
