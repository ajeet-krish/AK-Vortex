use serde::{Deserialize, Serialize};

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
            LlmProvider::Claude => "Claude (BYOK)",
            LlmProvider::Gemini => "Gemini (BYOK)",
            LlmProvider::OpenAi => "OpenAI (BYOK)",
            LlmProvider::Ollama => "Ollama (Local)",
        }
    }

    pub fn env_var(&self) -> Option<&'static str> {
        match self {
            LlmProvider::Local => None,
            LlmProvider::Claude => Some("ANTHROPIC_API_KEY"),
            LlmProvider::Gemini => Some("GEMINI_API_KEY"),
            LlmProvider::OpenAi => Some("OPENAI_API_KEY"),
            LlmProvider::Ollama => Some("OLLAMA_HOST"),
        }
    }

    pub fn has_credentials(&self) -> bool {
        match self.env_var() {
            None => true,
            Some(var) => std::env::var(var).map(|v| !v.is_empty()).unwrap_or(false),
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
