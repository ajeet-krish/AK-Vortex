pub mod agent;
pub mod provider;
pub mod tools;

pub use agent::{AgentTurnResponse, CfdAgent};
pub use provider::LlmProvider;
pub use tools::{execute_tool, CfdToolCall, ExecutedTool, ToolExecutionResult};

#[cfg(test)]
mod tests {
    use super::*;
    use vortex_ir::{CaseDocument, SolverBackend};

    #[test]
    fn agent_executes_pinn_sweep_and_airfoil_prompts() {
        let agent = CfdAgent::default();

        let mut cav = CaseDocument::cavity_re400();
        let resp = agent.handle_prompt("set Re to 250 and run PINN surrogate", &mut cav);
        assert_eq!(cav.fluid.reynolds, 250.0);
        assert_eq!(cav.backend, SolverBackend::PinnSurrogate);
        assert!(resp.snapshot.is_some());
        assert!(resp.tool_calls.len() >= 2);

        let mut cyl = CaseDocument::cylinder_re100();
        let resp2 = agent.handle_prompt("add NACA 4412 airfoil and run LBM", &mut cyl);
        assert!(cyl.geometry.len() >= 2);
        assert!(resp2.snapshot.is_some());
        assert!(resp2.telemetry.is_some());
    }

    #[test]
    fn agent_exports_openfoam_case() {
        let agent = CfdAgent::default();
        let mut cyl = CaseDocument::cylinder_re100();
        let resp = agent.handle_prompt("export OpenFOAM case", &mut cyl);
        assert!(resp.tool_calls.iter().any(|t| t.label == "Export OpenFOAM"));
    }
}
