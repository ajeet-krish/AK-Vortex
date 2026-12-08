use vortex_ir::{CaseDocument, FieldSnapshot, SolverTelemetry};

use crate::provider::LlmProvider;
use crate::tools::{execute_tool, CfdToolCall, ExecutedTool};

pub struct AgentTurnResponse {
    pub narrative: String,
    pub tool_calls: Vec<ExecutedTool>,
    pub metrics: Vec<(String, String)>,
    pub snapshot: Option<FieldSnapshot>,
    pub telemetry: Option<SolverTelemetry>,
}

#[derive(Debug, Clone)]
pub struct CfdAgent {
    pub provider: LlmProvider,
}

impl Default for CfdAgent {
    fn default() -> Self {
        Self {
            provider: LlmProvider::Local,
        }
    }
}

impl CfdAgent {
    pub fn new(provider: LlmProvider) -> Self {
        Self { provider }
    }

    pub fn handle_prompt(&self, prompt: &str, case: &mut CaseDocument) -> AgentTurnResponse {
        let lower = prompt.to_lowercase();
        let mut plan = Vec::new();

        if let Some(re) = extract_number_after(&lower, "re=")
            .or_else(|| extract_number_after(&lower, "re "))
            .or_else(|| extract_number_after(&lower, "reynolds "))
            .or_else(|| extract_number_after(&lower, "re to "))
        {
            plan.push(CfdToolCall::SetReynolds(re));
        }

        if let Some(ma) = extract_number_after(&lower, "mach ")
            .or_else(|| extract_number_after(&lower, "ma="))
        {
            plan.push(CfdToolCall::SetMach(ma));
        }

        if lower.contains("naca") {
            let digits = if lower.contains("4412") {
                "4412"
            } else {
                "0012"
            };
            let aoa = if lower.contains("4412") { 8.0 } else { 4.0 };
            plan.push(CfdToolCall::AddNacaAirfoil {
                digits: digits.to_string(),
                aoa_deg: aoa,
            });
        }

        if lower.contains("openfoam") {
            let token: String = case
                .id
                .chars()
                .map(|c| {
                    if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                        c
                    } else {
                        '_'
                    }
                })
                .collect();
            let token = token.trim_matches('_');
            let token = if token.is_empty() { "case" } else { token };
            let out_dir = format!("output/v2_exports/{token}_openfoam");
            plan.push(CfdToolCall::ExportOpenFoam { out_dir });
        }

        if lower.contains("pinn") || lower.contains("surrogate") {
            plan.push(CfdToolCall::RunPinnSurrogate);
        } else if lower.contains("solve") || lower.contains("run") || lower.contains("step") || lower.contains("lbm") {
            let steps = extract_number_after(&lower, "steps")
                .map(|v| v as u32)
                .unwrap_or(60);
            plan.push(CfdToolCall::RunLbmPreview { steps });
        }

        if lower.contains("diagnos") || plan.is_empty() {
            plan.push(CfdToolCall::DiagnoseCase);
        }

        let mut tool_calls = Vec::new();
        let mut metrics = Vec::new();
        let mut notes = Vec::new();
        let mut snapshot = None;
        let mut telemetry = None;

        for call in plan {
            let res = execute_tool(call, case);
            tool_calls.push(res.executed);
            metrics.extend(res.metrics);
            notes.push(res.note);
            if res.snapshot.is_some() {
                snapshot = res.snapshot;
            }
            if res.telemetry.is_some() {
                telemetry = res.telemetry;
            }
        }

        AgentTurnResponse {
            narrative: notes.join(" "),
            tool_calls,
            metrics,
            snapshot,
            telemetry,
        }
    }
}

fn extract_number_after(text: &str, needle: &str) -> Option<f64> {
    let pos = text.find(needle)?;
    let rest = text[pos + needle.len()..].trim_start();
    let token: String = rest
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    if token.is_empty() {
        None
    } else {
        token.parse::<f64>().ok()
    }
}
