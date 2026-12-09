use serde::{Deserialize, Serialize};

/// Model provider the agent would use once live inference exists.
///
/// No network calls are made today: `CfdAgent` runs a local keyword
/// planner, so selecting a provider only records intent. The labels say
/// so explicitly rather than implying a working connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LlmProvider {
    Local,
    Claude,
    Gemini,
    OpenAi,
    Ollama,
}

impl LlmProvider {
    pub fn label(&self) -> &'static str {
        match self {
            LlmProvider::Local => "Local Planner",
            LlmProvider::Claude => "Claude (not connected)",
            LlmProvider::Gemini => "Gemini (not connected)",
            LlmProvider::OpenAi => "OpenAI (not connected)",
            LlmProvider::Ollama => "Ollama (not connected)",
        }
    }

    pub fn next(&self) -> Self {
        match self {
            LlmProvider::Local => LlmProvider::Claude,
            LlmProvider::Claude => LlmProvider::Gemini,
            LlmProvider::Gemini => LlmProvider::OpenAi,
            LlmProvider::OpenAi => LlmProvider::Ollama,
            LlmProvider::Ollama => LlmProvider::Local,
        }
    }
}
