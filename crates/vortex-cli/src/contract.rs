//! Agent-facing CLI contract: exit codes, structured errors, run IDs, atomic
//! artifact writes and the result document.

use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use vortex_lbm::{BudgetSummary, RunSummary};

/// Stable exit codes. Agents branch on these instead of parsing messages.
pub const EXIT_OK: i32 = 0;
/// Unclassified failure (legacy commands, IO, validation benchmark failure).
pub const EXIT_ERROR: i32 = 1;
/// Invalid arguments, unreadable or invalid job/case, conflicting output dir.
pub const EXIT_INVALID_INPUT: i32 = 2;
/// Solver diverged.
pub const EXIT_DIVERGED: i32 = 3;
/// Refused before allocation: over memory budget, GPU lock busy, output owned
/// by a live job.
pub const EXIT_RESOURCE: i32 = 4;
/// Cancelled by signal or timeout.
pub const EXIT_CANCELLED: i32 = 5;

/// Maximum stdout size for control commands (`capabilities`, `inspect`,
/// `validate`, `plan`, `result --summary`) in compact JSON mode.
pub const CONTROL_STDOUT_MAX_BYTES: usize = 2048;

/// CLI error carrying a stable code, optional field and recovery hint.
/// `Diverged` and `Cancelled` are kept so library callers share the taxonomy;
/// `run` reports those outcomes through the result document and exit code.
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub enum CliError {
    Invalid {
        code: String,
        message: String,
        field: Option<String>,
        hint: Option<String>,
    },
    Resource {
        code: String,
        message: String,
        field: Option<String>,
        hint: Option<String>,
    },
    Diverged {
        message: String,
        hint: Option<String>,
    },
    Cancelled {
        message: String,
        hint: Option<String>,
    },
    Other(String),
}

impl CliError {
    pub fn invalid(message: impl Into<String>) -> Self {
        CliError::Invalid {
            code: "invalid_input".to_string(),
            message: message.into(),
            field: None,
            hint: None,
        }
    }

    pub fn invalid_with(
        code: &str,
        message: impl Into<String>,
        field: Option<&str>,
        hint: Option<String>,
    ) -> Self {
        CliError::Invalid {
            code: code.to_string(),
            message: message.into(),
            field: field.map(str::to_string),
            hint,
        }
    }

    pub fn resource(code: &str, message: impl Into<String>, hint: Option<String>) -> Self {
        CliError::Resource {
            code: code.to_string(),
            message: message.into(),
            field: None,
            hint,
        }
    }

    pub fn exit_code(&self) -> i32 {
        match self {
            CliError::Invalid { .. } => EXIT_INVALID_INPUT,
            CliError::Resource { .. } => EXIT_RESOURCE,
            CliError::Diverged { .. } => EXIT_DIVERGED,
            CliError::Cancelled { .. } => EXIT_CANCELLED,
            CliError::Other(_) => EXIT_ERROR,
        }
    }

    pub fn code(&self) -> &str {
        match self {
            CliError::Invalid { code, .. } | CliError::Resource { code, .. } => code,
            CliError::Diverged { .. } => "diverged",
            CliError::Cancelled { .. } => "cancelled",
            CliError::Other(_) => "error",
        }
    }

    pub fn message(&self) -> &str {
        match self {
            CliError::Invalid { message, .. }
            | CliError::Resource { message, .. }
            | CliError::Diverged { message, .. }
            | CliError::Cancelled { message, .. }
            | CliError::Other(message) => message,
        }
    }

    pub fn field(&self) -> Option<&str> {
        match self {
            CliError::Invalid { field, .. } | CliError::Resource { field, .. } => field.as_deref(),
            _ => None,
        }
    }

    pub fn hint(&self) -> Option<&str> {
        match self {
            CliError::Invalid { hint, .. }
            | CliError::Resource { hint, .. }
            | CliError::Diverged { hint, .. }
            | CliError::Cancelled { hint, .. } => hint.as_deref(),
            CliError::Other(_) => None,
        }
    }

    pub fn to_payload(&self) -> ErrorPayload {
        ErrorPayload {
            error: ErrorBody {
                code: self.code().to_string(),
                message: self.message().to_string(),
                field: self.field().map(str::to_string),
                hint: self.hint().map(str::to_string),
                exit_code: self.exit_code(),
            },
        }
    }
}

impl From<String> for CliError {
    fn from(message: String) -> Self {
        CliError::Other(message)
    }
}

impl From<&str> for CliError {
    fn from(message: &str) -> Self {
        CliError::Other(message.to_string())
    }
}

/// Structured error printed on stdout when `--json` is active.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErrorPayload {
    pub error: ErrorBody,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErrorBody {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    pub exit_code: i32,
}

/// One sample of the mandatory time-series history (`history.jsonl`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryRow {
    pub step: u64,
    pub residual: f32,
    pub max_speed: f32,
    pub mass: f64,
    pub cd: f32,
    pub cl: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Evidence {
    pub field: String,
    pub value: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub threshold: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SuggestedAction {
    pub action: String,
    pub rationale: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Diagnostic {
    pub code: String,
    pub severity: String,
    pub message: String,
    #[serde(default)]
    pub evidence: Vec<Evidence>,
    #[serde(default)]
    pub suggested_actions: Vec<SuggestedAction>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckResult {
    pub code: String,
    pub name: String,
    pub value: f64,
    pub threshold: f64,
    pub passed: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckPolicy {
    pub residual_tol: f32,
    pub mass_drift_tol: f32,
    pub force_drift_tol: f32,
    pub force_window_fraction: f32,
    pub oscillatory_amplitude_ratio: f32,
    pub min_force_samples: usize,
    pub overrides: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerificationReport {
    pub verdict: String,
    pub checks: Vec<CheckResult>,
    pub steady_or_oscillatory: String,
    pub averaging_window: Option<[u64; 2]>,
    pub criterion: String,
    pub policy: CheckPolicy,
}

impl Default for VerificationReport {
    fn default() -> Self {
        Self {
            verdict: "indeterminate".to_string(),
            checks: Vec::new(),
            steady_or_oscillatory: "not_applicable".to_string(),
            averaging_window: None,
            criterion: String::new(),
            policy: CheckPolicy {
                residual_tol: 1e-3,
                mass_drift_tol: 0.02,
                force_drift_tol: 0.02,
                force_window_fraction: 0.2,
                oscillatory_amplitude_ratio: 0.05,
                min_force_samples: 4,
                overrides: Vec::new(),
            },
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeliverableStatus {
    pub name: String,
    pub status: String,
    pub reason: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub artifact: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Conventions {
    pub dimension: String,
    pub units: String,
    pub grid: [u32; 3],
    pub domain: [f64; 3],
    pub reynolds: f64,
    pub u_ref_lattice: f64,
    pub char_length_lattice: Option<f64>,
    pub ref_area_lattice: Option<f64>,
    pub rho_ref: f64,
    pub cd_definition: String,
    pub cl_definition: String,
    pub force_sign: String,
    pub model: String,
    pub tau: Option<f32>,
    pub les: bool,
    pub les_cs: Option<f32>,
    pub dx_m: Option<f64>,
    pub time_step: Option<f64>,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ApprovalRecord {
    pub plan_hash: String,
    pub case_hash: String,
    pub approved_at_unix: u64,
    pub approval_method: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnvelopeReport {
    pub analysis: String,
    pub status: String,
    pub limits: String,
    pub reason: String,
    pub override_allowed: bool,
    pub override_used: bool,
}

impl Default for EnvelopeReport {
    fn default() -> Self {
        Self {
            analysis: String::new(),
            status: "indeterminate".to_string(),
            limits: String::new(),
            reason: String::new(),
            override_allowed: false,
            override_used: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Provenance {
    pub cli_version: String,
    pub schema_version: String,
    pub source_revision: Option<String>,
    pub case_hash: String,
    pub job_hash: String,
    pub analysis: String,
    pub backend_requested: String,
    pub backend_used: String,
    pub approval: Option<ApprovalRecord>,
    pub started_unix: u64,
    pub finished_unix: u64,
    pub elapsed_ms: u64,
    pub peak_rss_bytes: Option<u64>,
    pub duty_cycle: f32,
    pub unthrottled: bool,
    pub budget: BudgetSummary,
    pub history_file: String,
    pub determinism: String,
    pub envelope: EnvelopeReport,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlotArtifact {
    pub name: String,
    pub path: String,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Full result written to `<run>/result.json` and printed with `run --json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResultDocument {
    #[serde(flatten)]
    pub summary: RunSummary,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub peak_rss_bytes: Option<u64>,
    #[serde(default)]
    pub warnings: Vec<String>,
    #[serde(default)]
    pub outputs: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub log_file: Option<String>,
    #[serde(default)]
    pub timed_out: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub job_file: Option<String>,
    #[serde(default)]
    pub started_unix: u64,
    #[serde(default)]
    pub execution_outcome: String,
    #[serde(default)]
    pub verification: VerificationReport,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub history_file: Option<String>,
    #[serde(default)]
    pub conventions: Option<Conventions>,
    #[serde(default)]
    pub deliverables: Vec<DeliverableStatus>,
    #[serde(default)]
    pub diagnostics: Vec<Diagnostic>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provenance: Option<Provenance>,
    #[serde(default)]
    pub plots: Vec<PlotArtifact>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub objective: Option<String>,
    #[serde(default)]
    pub envelope: EnvelopeReport,
}

/// Bounded view used by `vortex result --summary`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResultSummaryView {
    pub job_id: String,
    pub case_id: String,
    pub status: String,
    pub exit_code: i32,
    pub backend: String,
    pub steps: u64,
    pub elapsed_ms: u64,
    pub steps_per_sec: f64,
    pub residual: f32,
    pub cd: f32,
    pub cl: f32,
    pub peak_rss_bytes: Option<u64>,
    pub output_dir: String,
    pub warnings: usize,
    #[serde(default)]
    pub verification_verdict: String,
    #[serde(default)]
    pub execution_outcome: String,
}

impl ResultDocument {
    pub fn summary_view(&self) -> ResultSummaryView {
        ResultSummaryView {
            job_id: self.summary.job_id.clone(),
            case_id: self.summary.case_id.clone(),
            status: self.summary.status.clone(),
            exit_code: self.summary.exit_code,
            backend: self.summary.backend.clone(),
            steps: self.summary.steps_completed,
            elapsed_ms: self.summary.elapsed_ms,
            steps_per_sec: self.summary.steps_per_sec,
            residual: self.summary.residual,
            cd: self.summary.cd,
            cl: self.summary.cl,
            peak_rss_bytes: self.peak_rss_bytes,
            output_dir: self.summary.output_dir.clone(),
            warnings: self.warnings.len(),
            verification_verdict: self.verification.verdict.clone(),
            execution_outcome: self.execution_outcome.clone(),
        }
    }
}

/// Manifest written when a job starts and updated when it ends. Used to
/// detect live ownership and conflicts in an output directory.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    pub schema_version: String,
    pub job_id: String,
    pub case_id: String,
    pub pid: u32,
    pub status: String,
    pub started_unix: u64,
    pub updated_unix: u64,
    pub output_dir: String,
    pub log_file: String,
    pub result_file: String,
    pub budget: BudgetSummary,
}

/// Generate a collision-free run id: `<case_token>-<unix_secs>-<pid>`.
pub fn new_run_id(case_token: &str) -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("{}-{}-{}", case_token, secs, std::process::id())
}

pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Validate a run id so it is a safe single path segment.
pub fn is_safe_run_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 96
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Write a file atomically: write to a sibling temp file, then rename.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), CliError> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|e| {
        CliError::Other(format!(
            "failed to create directory {}: {e}",
            parent.display()
        ))
    })?;
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("artifact");
    let tmp = parent.join(format!(".{name}.tmp-{}", std::process::id()));
    fs::write(&tmp, bytes)
        .map_err(|e| CliError::Other(format!("failed to write {}: {e}", tmp.display())))?;
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        CliError::Other(format!("failed to replace {}: {e}", path.display()))
    })?;
    Ok(())
}

/// Compact JSON string for stdout with stable key order (struct order).
pub fn compact_json<T: Serialize>(value: &T) -> Result<String, CliError> {
    serde_json::to_string(value)
        .map_err(|e| CliError::Other(format!("failed to serialize result: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exit_codes_are_stable() {
        assert_eq!(CliError::invalid("x").exit_code(), 2);
        assert_eq!(CliError::resource("over_budget", "x", None).exit_code(), 4);
        assert_eq!(
            CliError::Diverged {
                message: "x".to_string(),
                hint: None
            }
            .exit_code(),
            3
        );
        assert_eq!(
            CliError::Cancelled {
                message: "x".to_string(),
                hint: None
            }
            .exit_code(),
            5
        );
        assert_eq!(CliError::Other("x".to_string()).exit_code(), 1);
    }

    #[test]
    fn run_ids_are_safe_segments() {
        let id = new_run_id("cavity_re100");
        assert!(is_safe_run_id(&id), "{id}");
        assert!(id.starts_with("cavity_re100-"));
        assert!(!is_safe_run_id("../escape"));
        assert!(!is_safe_run_id("a/b"));
        assert!(!is_safe_run_id(""));
    }

    #[test]
    fn atomic_write_replaces_without_leaving_temp_files() {
        let dir =
            std::env::temp_dir().join(format!("ak-vortex-contract-test-{}", std::process::id()));
        let path = dir.join("result.json");
        atomic_write(&path, b"one").unwrap();
        atomic_write(&path, b"two").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "two");
        let entries: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        assert!(entries.iter().all(|n| !n.contains(".tmp-")), "{entries:?}");
        let _ = fs::remove_dir_all(&dir);
    }
}
