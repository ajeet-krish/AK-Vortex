//! One reviewable input: `job.json` wraps a case, run limits and budget, and
//! is diffable and reusable by a human. Legacy case JSON files are accepted
//! anywhere a job is accepted.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use vortex_ir::{CaseDocument, CheckOverrides, Dimension, GeometryKind, SolverBackend};
use vortex_lbm::RunBackend;
use vortex_lbm::RunBudget;

use crate::contract::CliError;

pub const JOB_SCHEMA_VERSION: &str = "1";

/// Either a path to a case JSON (relative to the job file) or an inline case.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum CaseRef {
    Path(String),
    Inline(Box<CaseDocument>),
}

/// Budget overrides carried by a job file.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JobBudget {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backend: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gpu_duty: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub batch_target_ms: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_threads: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_memory_fraction: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_memory_bytes: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unthrottled: Option<bool>,
}

impl JobBudget {
    pub fn from_run_budget(budget: &RunBudget) -> Self {
        Self {
            backend: Some(budget.backend.label().to_string()),
            gpu_duty: Some(budget.duty()),
            batch_target_ms: Some(budget.batch_target_ms),
            max_threads: if budget.max_threads > 0 {
                Some(budget.max_threads)
            } else {
                None
            },
            max_memory_fraction: Some(budget.max_memory_fraction),
            max_memory_bytes: budget.max_memory_bytes,
            unthrottled: Some(budget.unthrottled),
        }
    }
}

/// A single reviewable job description.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JobDocument {
    pub schema_version: String,
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub case: CaseRef,
    /// "lbm" (default) or "thermal" (2D thermal solver entry point).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub analysis: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steps: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_secs: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avg_from: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget: Option<JobBudget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub objective: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deliverables: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checks: Option<CheckOverrides>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub allow_outside_envelope: bool,
}

/// Loaded input, resolved into a case plus effective run metadata.
#[derive(Debug, Clone)]
pub struct Input {
    pub input_path: PathBuf,
    pub kind: String,
    pub job_id: Option<String>,
    pub case: CaseDocument,
    pub analysis: String,
    pub steps: Option<u32>,
    pub timeout_secs: Option<u64>,
    pub avg_from: Option<u32>,
    pub job_budget: Option<JobBudget>,
    pub objective: Option<String>,
    pub deliverables: Vec<String>,
    pub checks: Option<CheckOverrides>,
    pub allow_outside_envelope: bool,
}

fn extract_field(message: &str) -> Option<String> {
    // serde messages like: unknown field `foo`, expected one of ...
    let marker = "unknown field `";
    if let Some(rest) = message.split(marker).nth(1) {
        if let Some(field) = rest.split('`').next() {
            if !field.is_empty() {
                return Some(field.to_string());
            }
        }
    }
    None
}

fn parse_json<T: for<'de> Deserialize<'de>>(raw: &str, what: &str) -> Result<T, CliError> {
    serde_json::from_str(raw).map_err(|e| {
        let message = e.to_string();
        let field = extract_field(&message);
        CliError::invalid_with(
            "parse_error",
            format!("failed to parse {what}: {message}"),
            field.as_deref(),
            Some("compare against schema/job-v1.schema.json".to_string()),
        )
    })
}

fn load_case_file(path: &Path) -> Result<CaseDocument, CliError> {
    let raw = fs::read_to_string(path).map_err(|e| {
        CliError::invalid_with(
            "unreadable_input",
            format!("failed to read {}: {e}", path.display()),
            Some("case"),
            Some("check the path and permissions".to_string()),
        )
    })?;
    parse_json::<CaseDocument>(&raw, &format!("case {}", path.display()))
}

/// Resolve a path from a job file: relative paths are relative to the job
/// file's directory.
fn resolve_relative(base_dir: &Path, candidate: &str) -> PathBuf {
    let path = Path::new(candidate);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        base_dir.join(path)
    }
}

/// Load a job.json or a legacy case.json. Detection is by content: an object
/// with `schema_version` and `case` keys is a job document.
pub fn load_input(path: &Path) -> Result<Input, CliError> {
    let raw = fs::read_to_string(path).map_err(|e| {
        CliError::invalid_with(
            "unreadable_input",
            format!("failed to read {}: {e}", path.display()),
            None,
            Some("pass a readable job.json or case.json".to_string()),
        )
    })?;
    let value: serde_json::Value = serde_json::from_str(&raw).map_err(|e| {
        CliError::invalid_with(
            "parse_error",
            format!("failed to parse {}: {e}", path.display()),
            None,
            Some("input must be valid JSON".to_string()),
        )
    })?;
    let base_dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));

    let is_job = value
        .as_object()
        .map(|obj| obj.contains_key("schema_version") && obj.contains_key("case"))
        .unwrap_or(false);

    if is_job {
        let job: JobDocument = parse_json(&raw, &format!("job {}", path.display()))?;
        if job.schema_version != JOB_SCHEMA_VERSION {
            return Err(CliError::invalid_with(
                "unsupported_schema",
                format!(
                    "unsupported schema_version '{}' (supported: {})",
                    job.schema_version, JOB_SCHEMA_VERSION
                ),
                Some("schema_version"),
                Some("set schema_version to \"1\"".to_string()),
            ));
        }
        let case = match &job.case {
            CaseRef::Inline(case) => (**case).clone(),
            CaseRef::Path(rel) => {
                let resolved = resolve_relative(base_dir, rel);
                load_case_file(&resolved).map_err(|e| match e {
                    CliError::Invalid {
                        code,
                        message,
                        hint,
                        ..
                    } => CliError::invalid_with(&code, message, Some("case"), hint),
                    other => other,
                })?
            }
        };
        let analysis = job
            .analysis
            .clone()
            .unwrap_or_else(|| "lbm".to_string())
            .to_ascii_lowercase();
        let objective = job.objective.clone().or_else(|| case.objective.clone());
        let deliverables = if job.deliverables.is_empty() {
            case.deliverables.clone()
        } else {
            job.deliverables.clone()
        };
        let checks = job.checks.clone().or_else(|| case.checks.clone());
        let allow_outside_envelope =
            job.allow_outside_envelope || case.allow_outside_envelope;
        Ok(Input {
            input_path: path.to_path_buf(),
            kind: "job".to_string(),
            job_id: Some(job.id.clone()),
            case,
            analysis,
            steps: job.steps,
            timeout_secs: job.timeout_secs,
            avg_from: job.avg_from,
            job_budget: job.budget.clone(),
            objective,
            deliverables,
            checks,
            allow_outside_envelope,
        })
    } else {
        let case: CaseDocument = parse_json(&raw, &format!("case {}", path.display()))?;
        let objective = case.objective.clone();
        let deliverables = case.deliverables.clone();
        let checks = case.checks.clone();
        let allow_outside_envelope = case.allow_outside_envelope;
        Ok(Input {
            input_path: path.to_path_buf(),
            kind: "case".to_string(),
            job_id: None,
            case,
            analysis: "lbm".to_string(),
            steps: None,
            timeout_secs: None,
            avg_from: None,
            job_budget: None,
            objective,
            deliverables,
            checks,
            allow_outside_envelope,
        })
    }
}

/// Apply job-file budget overrides to a budget already resolved from
/// defaults, `vortex.toml` and environment.
pub fn apply_job_budget(budget: &mut RunBudget, overrides: &JobBudget) -> Result<(), CliError> {
    if let Some(backend) = &overrides.backend {
        budget.backend = RunBackend::parse(backend).ok_or_else(|| {
            CliError::invalid_with(
                "invalid_budget",
                format!("invalid backend '{backend}'"),
                Some("budget.backend"),
                Some("use auto, cpu, gpu or low-power".to_string()),
            )
        })?;
    }
    if let Some(duty) = overrides.gpu_duty {
        if !(0.05..=1.0).contains(&duty) {
            return Err(CliError::invalid_with(
                "invalid_budget",
                format!("gpu_duty {duty} out of range [0.05, 1.0]"),
                Some("budget.gpu_duty"),
                Some("use a value between 0.05 and 1.0".to_string()),
            ));
        }
        budget.gpu_duty = duty;
    }
    if let Some(ms) = overrides.batch_target_ms {
        if ms == 0 || ms > 1000 {
            return Err(CliError::invalid_with(
                "invalid_budget",
                format!("batch_target_ms {ms} out of range [1, 1000]"),
                Some("budget.batch_target_ms"),
                None,
            ));
        }
        budget.batch_target_ms = ms;
    }
    if let Some(threads) = overrides.max_threads {
        if threads == 0 {
            return Err(CliError::invalid_with(
                "invalid_budget",
                "max_threads must be at least 1",
                Some("budget.max_threads"),
                Some("omit it to use physical cores minus one".to_string()),
            ));
        }
        budget.max_threads = threads;
    }
    if let Some(fraction) = overrides.max_memory_fraction {
        if !(0.05..=1.0).contains(&fraction) {
            return Err(CliError::invalid_with(
                "invalid_budget",
                format!("max_memory_fraction {fraction} out of range [0.05, 1.0]"),
                Some("budget.max_memory_fraction"),
                None,
            ));
        }
        budget.max_memory_fraction = fraction;
        budget.max_memory_bytes = None;
    }
    if let Some(bytes) = overrides.max_memory_bytes {
        budget.max_memory_bytes = Some(bytes);
    }
    if let Some(unthrottled) = overrides.unthrottled {
        budget.unthrottled = unthrottled;
    }
    Ok(())
}

/// Structured validation issue.
#[derive(Debug, Clone, Serialize)]
pub struct ValidationIssue {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ValidationReport {
    pub valid: bool,
    pub errors: Vec<ValidationIssue>,
    pub warnings: Vec<ValidationIssue>,
}

fn issue(
    code: &str,
    message: impl Into<String>,
    field: Option<&str>,
    hint: Option<&str>,
) -> ValidationIssue {
    ValidationIssue {
        code: code.to_string(),
        message: message.into(),
        field: field.map(str::to_string),
        hint: hint.map(str::to_string),
    }
}

/// Validate schema and references without allocating solver buffers.
pub fn validate_input(input: &Input) -> ValidationReport {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    let case = &input.case;

    if case.id.trim().is_empty() {
        errors.push(issue(
            "missing_id",
            "case id is empty",
            Some("case.id"),
            Some("set a non-empty id"),
        ));
    }
    if input.analysis != "lbm" && input.analysis != "thermal" && input.analysis != "fsi_export" {
        errors.push(issue(
            "unsupported_analysis",
            format!("unsupported analysis '{}'", input.analysis),
            Some("analysis"),
            Some("use \"lbm\", \"thermal\" or \"fsi_export\""),
        ));
    }
    if input.analysis == "fsi_export" {
        errors.push(issue(
            "fsi_export_unavailable",
            "FSI export is declared at the contract boundary but not executable in vortex-cli v3.0.0-alpha.1",
            Some("analysis"),
            Some("required inputs: surface mesh plus SI node fields u,v,w,p,cp; outputs: surface load mapping, force/moment balance; use scripts/map_fsi_to_crucible.py"),
        ));
    }
    if input.analysis == "thermal" && case.dimension == Dimension::D3 {
        errors.push(issue(
            "thermal_requires_2d",
            "analysis \"thermal\" supports 2D cases only",
            Some("analysis"),
            Some("for 3D thermal use analysis \"lbm\" with case.thermal"),
        ));
    }
    if !matches!(
        case.backend,
        SolverBackend::GpuLbm | SolverBackend::CompressibleFvm
    ) {
        warnings.push(issue(
            "backend_mapped_to_lbm",
            format!(
                "case backend {} has no dedicated CLI solver; running the LBM path from the case dimension",
                case.backend.label()
            ),
            Some("case.backend"),
            Some("set backend to GpuLbm to make the intent explicit"),
        ));
    }
    if case.backend == SolverBackend::CompressibleFvm && input.analysis == "thermal" {
        errors.push(issue(
            "thermal_requires_lbm",
            "analysis \"thermal\" is not supported with CompressibleFvm",
            Some("analysis"),
            Some("use analysis \"lbm\" or backend GpuLbm"),
        ));
    }

    let grid = &case.grid;
    let dim = case.dimension;
    if grid.nx == 0 || grid.ny == 0 || (dim == Dimension::D3 && grid.nz == 0) {
        errors.push(issue(
            "invalid_grid",
            format!(
                "grid {}x{}x{} has a zero dimension",
                grid.nx, grid.ny, grid.nz
            ),
            Some("case.grid"),
            None,
        ));
    }
    if grid.nx > 4096 || grid.ny > 4096 || grid.nz > 4096 {
        errors.push(issue(
            "grid_too_large",
            format!(
                "grid {}x{}x{} exceeds the 4096 per axis limit",
                grid.nx, grid.ny, grid.nz
            ),
            Some("case.grid"),
            Some("reduce the grid"),
        ));
    }
    let cells = (grid.nx as u64)
        * (grid.ny as u64)
        * if dim == Dimension::D3 {
            grid.nz as u64
        } else {
            1
        };
    if cells == 0 {
        errors.push(issue(
            "empty_grid",
            "grid has zero cells",
            Some("case.grid"),
            None,
        ));
    }
    if !(1..=1_000_000).contains(&input.steps.unwrap_or(1000)) {
        errors.push(issue(
            "steps_out_of_range",
            format!(
                "steps {} out of range [1, 1000000]",
                input.steps.unwrap_or(1000)
            ),
            Some("steps"),
            None,
        ));
    }
    if grid.nx < 32 || grid.ny < 32 {
        warnings.push(issue(
            "grid_below_minimum",
            "solver clamps dimensions to a minimum of 32 (2D) or 16 (3D)",
            Some("case.grid"),
            None,
        ));
    }

    let base_dir = input
        .input_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    for (i, ent) in case.geometry.iter().enumerate() {
        if !ent.visible {
            continue;
        }
        if let GeometryKind::MeshFile { path, .. } = &ent.kind {
            let direct = Path::new(path);
            let relative = base_dir.join(path);
            if !direct.exists() && !relative.exists() {
                errors.push(issue(
                    "missing_mesh",
                    format!("mesh file '{}' not found", path),
                    Some(&format!("case.geometry[{i}].path")),
                    Some("checked relative to the working directory and the input file directory"),
                ));
            }
        }
    }
    if case.boundaries.is_empty() {
        warnings.push(issue(
            "no_boundaries",
            "case has no boundary conditions; solver applies its default walls",
            Some("case.boundaries"),
            None,
        ));
    }

    // Validate job budget overrides against default budget.
    if let Some(jb) = &input.job_budget {
        let mut probe = RunBudget::default();
        if let Err(err) = apply_job_budget(&mut probe, jb) {
            errors.push(issue(
                &err.code().to_string(),
                err.message().to_string(),
                err.field(),
                err.hint(),
            ));
        }
    }

    ValidationReport {
        valid: errors.is_empty(),
        errors,
        warnings,
    }
}

/// Bounded inspection report with counts, names and ranges only.
#[derive(Debug, Clone, Serialize)]
pub struct InspectReport {
    pub kind: String,
    pub id: String,
    pub name: String,
    pub dimension: String,
    pub backend: String,
    pub grid: [u32; 3],
    pub cells: u64,
    pub geometry_count: usize,
    pub geometry_kinds: BTreeMap<String, usize>,
    pub boundary_count: usize,
    pub boundary_kinds: BTreeMap<String, usize>,
    pub thermal: bool,
    pub trt: bool,
    pub analysis: String,
    pub steps: u32,
    pub input: String,
}

pub fn inspect_input(input: &Input, steps: u32) -> InspectReport {
    let case = &input.case;
    let mut geometry_kinds = BTreeMap::new();
    for ent in &case.geometry {
        if ent.visible {
            *geometry_kinds
                .entry(ent.kind_label().to_string())
                .or_insert(0) += 1;
        }
    }
    let mut boundary_kinds = BTreeMap::new();
    for bc in &case.boundaries {
        *boundary_kinds
            .entry(bc.kind.short_badge().to_string())
            .or_insert(0) += 1;
    }
    let nz = if case.dimension == Dimension::D3 {
        case.grid.nz.max(1)
    } else {
        1
    };
    InspectReport {
        kind: input.kind.clone(),
        id: input.job_id.clone().unwrap_or_else(|| case.id.clone()),
        name: case.name.clone(),
        dimension: match case.dimension {
            Dimension::D2 => "2d".to_string(),
            Dimension::D3 => "3d".to_string(),
        },
        backend: case.backend.label().to_string(),
        grid: [case.grid.nx, case.grid.ny, nz],
        cells: (case.grid.nx as u64) * (case.grid.ny as u64) * (nz as u64),
        geometry_count: case.geometry.iter().filter(|g| g.visible).count(),
        geometry_kinds,
        boundary_count: case.boundaries.len(),
        boundary_kinds,
        thermal: case.thermal.is_some(),
        trt: case.trt,
        analysis: input.analysis.clone(),
        steps,
        input: input.input_path.display().to_string(),
    }
}

/// Resolved job document written into each run directory.
pub fn resolved_job(
    run_id: &str,
    input: &Input,
    steps: u32,
    timeout_secs: Option<u64>,
    budget: &RunBudget,
    avg_from: u32,
) -> JobDocument {
    JobDocument {
        schema_version: JOB_SCHEMA_VERSION.to_string(),
        id: run_id.to_string(),
        name: Some(input.case.name.clone()),
        case: CaseRef::Inline(Box::new(input.case.clone())),
        analysis: Some(input.analysis.clone()),
        steps: Some(steps),
        timeout_secs,
        avg_from: if avg_from > 0 { Some(avg_from) } else { None },
        budget: Some(JobBudget::from_run_budget(budget)),
        objective: input.objective.clone(),
        deliverables: input.deliverables.clone(),
        checks: input.checks.clone(),
        allow_outside_envelope: input.allow_outside_envelope,
    }
}

/// Batch manifest: a list of job files and optional shared budget overrides.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BatchManifest {
    pub schema_version: String,
    pub jobs: Vec<BatchJob>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget: Option<JobBudget>,
    /// Plan hashes approved by the engineer for the exact jobs in this batch.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub approvals: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum BatchJob {
    Path(String),
    Inline(Box<JobDocument>),
}

pub fn load_batch(path: &Path) -> Result<(BatchManifest, Vec<PathBuf>), CliError> {
    let raw = fs::read_to_string(path).map_err(|e| {
        CliError::invalid_with(
            "unreadable_input",
            format!("failed to read {}: {e}", path.display()),
            None,
            None,
        )
    })?;
    let manifest: BatchManifest =
        parse_json(&raw, &format!("batch {}", path.display())).map_err(|e| match e {
            CliError::Invalid {
                code,
                message,
                hint,
                ..
            } => CliError::invalid_with(&code, message, None, hint),
            other => other,
        })?;
    if manifest.schema_version != JOB_SCHEMA_VERSION {
        return Err(CliError::invalid_with(
            "unsupported_schema",
            format!(
                "unsupported batch schema_version '{}'",
                manifest.schema_version
            ),
            Some("schema_version"),
            Some("set schema_version to \"1\"".to_string()),
        ));
    }
    if manifest.jobs.is_empty() {
        return Err(CliError::invalid_with(
            "empty_batch",
            "batch has no jobs",
            Some("jobs"),
            None,
        ));
    }
    let base_dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let mut resolved_paths = Vec::new();
    for job in &manifest.jobs {
        match job {
            BatchJob::Path(rel) => match resolve_path(base_dir, rel) {
                Some(p) => resolved_paths.push(p),
                None => {
                    return Err(CliError::invalid_with(
                        "missing_job",
                        format!("batch job '{rel}' not found"),
                        Some("jobs"),
                        Some("paths are relative to the batch file directory".to_string()),
                    ));
                }
            },
            BatchJob::Inline(doc) => {
                // Write inline jobs to a stable temp file next to the batch.
                let dir = base_dir.join(".vortex-batch");
                std::fs::create_dir_all(&dir).map_err(|e| {
                    CliError::Other(format!("failed to create {}: {e}", dir.display()))
                })?;
                let safe = vortex_ir::safe_case_token(&doc.id);
                let out = dir.join(format!("{safe}.json"));
                let text = serde_json::to_string_pretty(doc)
                    .map_err(|e| CliError::Other(format!("failed to serialize job: {e}")))?;
                std::fs::write(&out, format!("{text}\n")).map_err(|e| {
                    CliError::Other(format!("failed to write {}: {e}", out.display()))
                })?;
                resolved_paths.push(out);
            }
        }
    }
    Ok((manifest, resolved_paths))
}

/// Resolve a batch job path. Returns the path when it exists, else looks in
/// the current directory as a fallback for inline-generated paths.
fn resolve_path(base_dir: &Path, candidate: &str) -> Option<PathBuf> {
    let p = resolve_relative(base_dir, candidate);
    if p.exists() {
        Some(p)
    } else if Path::new(candidate).exists() {
        Some(PathBuf::from(candidate))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_job_field_names_the_field() {
        let raw = r#"{"schema_version":"1","id":"x","case":"missing.json","bogus":1}"#;
        let err = parse_json::<JobDocument>(raw, "job").unwrap_err();
        assert_eq!(err.code(), "parse_error");
        assert_eq!(err.field(), Some("bogus"));
    }

    #[test]
    fn budget_overrides_apply_and_validate() {
        let mut budget = RunBudget::default();
        let jb = JobBudget {
            backend: Some("cpu".to_string()),
            gpu_duty: Some(0.4),
            max_threads: Some(5),
            unthrottled: Some(false),
            ..Default::default()
        };
        apply_job_budget(&mut budget, &jb).unwrap();
        assert_eq!(budget.backend, RunBackend::Cpu);
        assert!((budget.duty() - 0.4).abs() < 1e-6);
        assert_eq!(budget.max_threads, 5);

        let bad = JobBudget {
            gpu_duty: Some(2.0),
            ..Default::default()
        };
        let err = apply_job_budget(&mut budget, &bad).unwrap_err();
        assert_eq!(err.exit_code(), 2);
        assert_eq!(err.field(), Some("budget.gpu_duty"));
    }
}
