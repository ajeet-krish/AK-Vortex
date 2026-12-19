//! Verification verdict, tolerances, diagnostics, deliverables, provenance
//! hashing, envelope declaration and default history plots.

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use vortex_ir::{BoundaryKind, CaseDocument, CheckOverrides};
use vortex_lbm::BudgetSummary;

use crate::contract::{
    atomic_write, CheckPolicy, CheckResult, CliError, Conventions, DeliverableStatus, Diagnostic,
    EnvelopeReport, Evidence, HistoryRow, PlotArtifact, SuggestedAction, VerificationReport,
};

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for b in digest {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

pub fn case_hash(case: &CaseDocument) -> String {
    match serde_json::to_string(case) {
        Ok(text) => sha256_hex(text.as_bytes()),
        Err(_) => String::new(),
    }
}

pub fn source_revision() -> Option<String> {
    let out = std::process::Command::new("git")
        .args(["rev-parse", "HEAD"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

/// Declared validated envelope for the current solvers.
pub fn resolve_envelope(analysis: &str, case: &CaseDocument) -> EnvelopeReport {
    if analysis == "fsi_export" {
        return EnvelopeReport {
            analysis: analysis.to_string(),
            status: "unsupported".to_string(),
            limits: "FSI export is declared as a contract boundary only in this release"
                .to_string(),
            reason: "vortex-cli v3.0.0-alpha.1 has no executable FSI export command".to_string(),
            override_allowed: false,
            override_used: false,
        };
    }
    let mach = case.fluid.mach;
    if case.backend == vortex_ir::SolverBackend::CompressibleFvm {
        let supported = (0.5..=5.0).contains(&mach);
        EnvelopeReport {
            analysis: "compressible".to_string(),
            status: if supported {
                "supported".to_string()
            } else {
                "outside_validated_envelope".to_string()
            },
            limits: "compressible FVM: Mach 0.5 to 5.0".to_string(),
            reason: if supported {
                format!("Mach {mach:.2} inside declared envelope")
            } else {
                format!("Mach {mach:.2} outside declared envelope 0.5 to 5.0")
            },
            override_allowed: true,
            override_used: false,
        }
    } else {
        let supported = mach <= 0.3;
        EnvelopeReport {
            analysis: analysis.to_string(),
            status: if supported {
                "supported".to_string()
            } else {
                "outside_validated_envelope".to_string()
            },
            limits: "incompressible LBM and thermal: Mach <= 0.3".to_string(),
            reason: if supported {
                format!("Mach {mach:.2} inside incompressible envelope")
            } else {
                format!(
                    "Mach {mach:.2} above the incompressible limit 0.3; use a compressible case"
                )
            },
            override_allowed: true,
            override_used: false,
        }
    }
}

fn apply_overrides(policy: &mut CheckPolicy, o: &CheckOverrides, prefix: &str) {
    if let Some(v) = o.residual_tol {
        if v > 0.0 {
            policy.residual_tol = v as f32;
            policy.overrides.push(format!("{prefix}residual_tol"));
        }
    }
    if let Some(v) = o.mass_drift_tol {
        if v > 0.0 {
            policy.mass_drift_tol = v as f32;
            policy.overrides.push(format!("{prefix}mass_drift_tol"));
        }
    }
    if let Some(v) = o.force_drift_tol {
        if v > 0.0 {
            policy.force_drift_tol = v as f32;
            policy.overrides.push(format!("{prefix}force_drift_tol"));
        }
    }
    if let Some(v) = o.force_window_fraction {
        if (0.0..=1.0).contains(&v) && v > 0.0 {
            policy.force_window_fraction = v as f32;
            policy
                .overrides
                .push(format!("{prefix}force_window_fraction"));
        }
    }
    if let Some(v) = o.oscillatory_amplitude_ratio {
        if v > 0.0 {
            policy.oscillatory_amplitude_ratio = v as f32;
            policy
                .overrides
                .push(format!("{prefix}oscillatory_amplitude_ratio"));
        }
    }
    if let Some(v) = o.min_force_samples {
        if v > 0 {
            policy.min_force_samples = v;
            policy.overrides.push(format!("{prefix}min_force_samples"));
        }
    }
}

/// Resolve default tolerances by case class, then case and job overrides.
pub fn resolve_policy(
    case: &CaseDocument,
    job_checks: Option<&CheckOverrides>,
    analysis: &str,
) -> CheckPolicy {
    let internal = case.internal_flow
        || case
            .boundaries
            .iter()
            .any(|b| matches!(b.kind, BoundaryKind::PressureOutlet { .. }));
    let format = case.backend == vortex_ir::SolverBackend::CompressibleFvm || analysis == "thermal";
    let mut policy = CheckPolicy {
        residual_tol: 0.001,
        mass_drift_tol: if internal && !format { 0.02 } else { 0.10 },
        force_drift_tol: 0.02,
        force_window_fraction: 0.2,
        oscillatory_amplitude_ratio: 0.05,
        min_force_samples: 4,
        overrides: Vec::new(),
    };
    if let Some(o) = &case.checks {
        apply_overrides(&mut policy, o, "case.checks.");
    }
    if let Some(o) = job_checks {
        apply_overrides(&mut policy, o, "job.checks.");
    }
    policy
}

pub struct VerificationInputs<'a> {
    pub analysis: &'a str,
    pub case: &'a CaseDocument,
    pub steps_requested: u32,
    pub steps_completed: u64,
    pub diverged: bool,
    pub cancelled: bool,
    pub max_speed: f32,
    pub residual: f32,
    pub history: &'a [HistoryRow],
    pub policy: CheckPolicy,
    pub backend_used: &'a str,
    pub backend_requested: &'a str,
}

/// Evaluate every trust check and produce the verdict plus diagnostics.
pub fn evaluate_verification(
    inp: &VerificationInputs<'_>,
) -> (VerificationReport, Vec<Diagnostic>) {
    let mut checks: Vec<CheckResult> = Vec::new();
    let mut diags: Vec<Diagnostic> = Vec::new();
    let p = &inp.policy;

    let residual = inp.residual;
    let residual_ok = residual.is_finite() && residual <= p.residual_tol;
    checks.push(CheckResult {
        code: "residual_convergence".to_string(),
        name: "final residual <= tolerance".to_string(),
        value: residual as f64,
        threshold: p.residual_tol as f64,
        passed: residual_ok,
        detail: if inp.steps_completed >= u64::from(inp.steps_requested) {
            "full step budget executed".to_string()
        } else {
            format!(
                "stopped at step {} of {}",
                inp.steps_completed, inp.steps_requested
            )
        },
    });

    let step_cap_ok = inp.steps_completed >= u64::from(inp.steps_requested);
    checks.push(CheckResult {
        code: "step_limit".to_string(),
        name: "requested steps executed".to_string(),
        value: inp.steps_completed as f64,
        threshold: inp.steps_requested as f64,
        passed: step_cap_ok,
        detail: if step_cap_ok {
            "all requested steps completed".to_string()
        } else {
            format!(
                "{} steps remaining",
                u64::from(inp.steps_requested) - inp.steps_completed
            )
        },
    });

    let (mass_first, mass_last) = match (inp.history.first(), inp.history.last()) {
        (Some(a), Some(b)) => (a.mass, b.mass),
        _ => (0.0, 0.0),
    };
    let mass_drift = if mass_first.abs() > 1e-12 {
        (mass_last - mass_first).abs() / mass_first.abs()
    } else {
        0.0
    };
    let mass_ok =
        mass_first.is_finite() && mass_last.is_finite() && mass_drift <= p.mass_drift_tol as f64;
    checks.push(CheckResult {
        code: "mass_balance".to_string(),
        name: "relative total mass drift <= tolerance".to_string(),
        value: mass_drift,
        threshold: p.mass_drift_tol as f64,
        passed: mass_ok,
        detail: format!("mass {} -> {}", mass_first, mass_last),
    });

    let force_rows: Vec<&HistoryRow> = inp
        .history
        .iter()
        .filter(|r| r.step > 0 && (r.cd.abs() > 1e-12 || r.cl.abs() > 1e-12))
        .collect();
    let has_forces = !force_rows.is_empty();
    let mut force_drift = 0.0f64;
    let mut amplitude_ratio = 0.0f64;
    let mut steady_or_oscillatory = "not_applicable".to_string();
    let mut force_ok = true;
    let mut force_detail = "no force-producing obstacle".to_string();
    let mut averaging_window: Option<[u64; 2]> = None;

    if has_forces {
        let n = force_rows.len();
        let window_n = ((n as f64 * p.force_window_fraction as f64).ceil() as usize)
            .max(p.min_force_samples)
            .min(n);
        let window = &force_rows[n - window_n..];
        let mean = |rows: &[&HistoryRow], f: fn(&HistoryRow) -> f32| -> f64 {
            rows.iter().map(|r| f(r) as f64).sum::<f64>() / rows.len().max(1) as f64
        };
        let mean_cd = mean(window, |r| r.cd);
        let mean_cl = mean(window, |r| r.cl);
        let half = (window.len() / 2).max(1);
        let first_half = &window[..half];
        let second_half = &window[half.min(window.len())..];
        let drift_for = |v1: f64, v2: f64| -> f64 {
            let scale = v1.abs().max(v2.abs()).max(1e-9);
            (v2 - v1).abs() / scale
        };
        let drift_cd = drift_for(mean(first_half, |r| r.cd), mean(second_half, |r| r.cd));
        let drift_cl = drift_for(mean(first_half, |r| r.cl), mean(second_half, |r| r.cl));
        force_drift = drift_cd.max(drift_cl);
        let span = |f: fn(&HistoryRow) -> f32, mean_v: f64| -> f64 {
            if mean_v.abs() < 1e-9 {
                return 0.0;
            }
            let max_v = window
                .iter()
                .map(|r| f(r) as f64)
                .fold(f64::NEG_INFINITY, f64::max);
            let min_v = window
                .iter()
                .map(|r| f(r) as f64)
                .fold(f64::INFINITY, f64::min);
            (max_v - min_v) / 2.0 / mean_v.abs()
        };
        amplitude_ratio = span(|r| r.cd, mean_cd).max(span(|r| r.cl, mean_cl));
        steady_or_oscillatory = if amplitude_ratio > p.oscillatory_amplitude_ratio as f64 {
            "oscillatory".to_string()
        } else {
            "steady".to_string()
        };
        averaging_window = Some([window.first().unwrap().step, window.last().unwrap().step]);
        let enough = window.len() >= p.min_force_samples;
        force_ok = enough && force_drift <= p.force_drift_tol as f64;
        force_detail = format!(
            "window {} samples steps {:?}, mean cd {:.4}, mean cl {:.4}, drift {:.4}, amplitude ratio {:.4}, {}",
            window.len(),
            averaging_window,
            mean_cd,
            mean_cl,
            force_drift,
            amplitude_ratio,
            steady_or_oscillatory
        );
        if !enough {
            force_detail = format!(
                "insufficient force samples in window ({n} total, need {})",
                p.min_force_samples
            );
        }
    }
    checks.push(CheckResult {
        code: "force_convergence".to_string(),
        name: "windowed force drift <= tolerance".to_string(),
        value: force_drift,
        threshold: p.force_drift_tol as f64,
        passed: force_ok,
        detail: force_detail.clone(),
    });

    let backend_disclosed = !inp.backend_used.is_empty();
    checks.push(CheckResult {
        code: "backend_disclosure".to_string(),
        name: "backend actually used is reported".to_string(),
        value: 1.0,
        threshold: 1.0,
        passed: backend_disclosed,
        detail: format!(
            "requested {}; used {}; 2D GPU parity gate is enabled for lid cavities and channel flow is declined with reason",
            inp.backend_requested, inp.backend_used
        ),
    });

    let verdict = if inp.diverged {
        "failed_checks".to_string()
    } else if inp.cancelled {
        "indeterminate".to_string()
    } else if !residual.is_finite() || !mass_ok || !backend_disclosed {
        "failed_checks".to_string()
    } else if !residual_ok || !step_cap_ok {
        "not_converged".to_string()
    } else if has_forces && !force_ok {
        if force_rows.len() < p.min_force_samples || steady_or_oscillatory == "oscillatory" {
            "indeterminate".to_string()
        } else {
            "not_converged".to_string()
        }
    } else {
        "converged".to_string()
    };

    let evidence = |field: &str, value: f64, threshold: Option<f64>| Evidence {
        field: field.to_string(),
        value,
        threshold,
    };
    if inp.diverged {
        diags.push(Diagnostic {
            code: "solver_diverged".to_string(),
            severity: "error".to_string(),
            message: format!(
                "solver diverged at step {} (max speed {:.4})",
                inp.steps_completed, inp.max_speed
            ),
            evidence: vec![evidence("max_speed", inp.max_speed as f64, Some(0.65))],
            suggested_actions: vec![SuggestedAction {
                action: "lower resolution or steps and approve a new run".to_string(),
                rationale: "divergence guard tripped".to_string(),
                command: Some("vortex plan <case.json> --json".to_string()),
            }],
        });
    } else if inp.cancelled {
        diags.push(Diagnostic {
            code: "run_cancelled".to_string(),
            severity: "warning".to_string(),
            message: format!(
                "run stopped before completion at step {}",
                inp.steps_completed
            ),
            evidence: vec![evidence(
                "steps_completed",
                inp.steps_completed as f64,
                Some(inp.steps_requested as f64),
            )],
            suggested_actions: vec![SuggestedAction {
                action: "start a new approved run with more time or fewer steps".to_string(),
                rationale: "resume from snapshot is unsupported".to_string(),
                command: Some("vortex plan <job.json> --json".to_string()),
            }],
        });
    } else if verdict != "converged" {
        if !residual_ok {
            diags.push(Diagnostic {
                code: "residual_above_tolerance".to_string(),
                severity: "error".to_string(),
                message: format!(
                    "final residual {:.3e} above tolerance {:.1e}",
                    residual, p.residual_tol
                ),
                evidence: vec![evidence(
                    "residual",
                    residual as f64,
                    Some(p.residual_tol as f64),
                )],
                suggested_actions: vec![SuggestedAction {
                    action: "increase steps and approve a new run".to_string(),
                    rationale: "residual still above tolerance at the step budget".to_string(),
                    command: Some(format!(
                        "vortex plan <input> --steps {} --json",
                        u64::from(inp.steps_requested) * 2
                    )),
                }],
            });
        }
        if !step_cap_ok {
            diags.push(Diagnostic {
                code: "step_limit_reached".to_string(),
                severity: "error".to_string(),
                message: format!(
                    "stopped at step {} of {}",
                    inp.steps_completed, inp.steps_requested
                ),
                evidence: vec![evidence(
                    "steps_completed",
                    inp.steps_completed as f64,
                    Some(inp.steps_requested as f64),
                )],
                suggested_actions: vec![SuggestedAction {
                    action: "plan a new run with a larger step budget".to_string(),
                    rationale: "step cap reached before the solver completed the requested steps"
                        .to_string(),
                    command: Some("vortex plan <input> --steps <2x> --json".to_string()),
                }],
            });
        }
        if !mass_ok {
            diags.push(Diagnostic {
                code: "mass_balance_failed".to_string(),
                severity: "error".to_string(),
                message: format!(
                    "mass drift {:.4} above tolerance {:.4}",
                    mass_drift, p.mass_drift_tol
                ),
                evidence: vec![evidence(
                    "mass_drift",
                    mass_drift,
                    Some(p.mass_drift_tol as f64),
                )],
                suggested_actions: vec![SuggestedAction {
                    action: "treat the run as untrusted; check boundaries or lower the step count"
                        .to_string(),
                    rationale: "conservation violation invalidates pressure and force metrics"
                        .to_string(),
                    command: None,
                }],
            });
        }
        if has_forces && !force_ok {
            let code = if steady_or_oscillatory == "oscillatory" {
                "oscillatory_forces"
            } else {
                "force_not_converged"
            };
            diags.push(Diagnostic {
                code: code.to_string(),
                severity: "warning".to_string(),
                message: format!(
                    "force window drift {:.4} (tolerance {:.4}), {}",
                    force_drift, p.force_drift_tol, force_detail
                ),
                evidence: vec![
                    evidence("force_drift", force_drift, Some(p.force_drift_tol as f64)),
                    evidence(
                        "amplitude_ratio",
                        amplitude_ratio,
                        Some(p.oscillatory_amplitude_ratio as f64),
                    ),
                ],
                suggested_actions: vec![SuggestedAction {
                    action: "extend the averaging window with more steps and approve a new run"
                        .to_string(),
                    rationale: "forces are still changing or oscillating across the sampled window"
                        .to_string(),
                    command: Some("vortex plan <input> --steps <2x> --json".to_string()),
                }],
            });
        }
    }

    let window_text = averaging_window
        .map(|w| format!("steps {} to {}", w[0], w[1]))
        .unwrap_or_else(|| "not applicable".to_string());
    let criterion = format!(
        "residual <= {:.1e}; mass drift <= {:.3}; force drift <= {:.3} over last {:.0}% (min {} samples); oscillatory if amplitude ratio > {:.3}; averaging window {}; overrides: {}",
        p.residual_tol,
        p.mass_drift_tol,
        p.force_drift_tol,
        p.force_window_fraction * 100.0,
        p.min_force_samples,
        p.oscillatory_amplitude_ratio,
        window_text,
        if p.overrides.is_empty() { "none".to_string() } else { p.overrides.join(", ") }
    );

    (
        VerificationReport {
            verdict,
            checks,
            steady_or_oscillatory,
            averaging_window,
            criterion,
            policy: p.clone(),
        },
        diags,
    )
}

/// Evaluate requested deliverables (or the default set) against produced artifacts.
pub fn evaluate_deliverables(
    requested: &[String],
    objective: Option<&str>,
    outputs: &[String],
    verification: &VerificationReport,
    plots: &[PlotArtifact],
    history: &[HistoryRow],
) -> Vec<DeliverableStatus> {
    let default_set = ["result_json", "field_snapshot", "history"];
    let names: Vec<String> = if requested.is_empty() {
        default_set.iter().map(|s| s.to_string()).collect()
    } else {
        requested
            .iter()
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty())
            .collect()
    };
    let has = |needle: &str| outputs.iter().any(|o| o.contains(needle));
    let mut out = Vec::new();
    for name in names {
        let (status, reason, artifact) = match name.as_str() {
            "result_json" => ("satisfied", "result.json written".to_string(), Some("result.json".to_string())),
            "field_snapshot" => {
                if has("snapshot") || has("thermal_2d.bin") {
                    ("satisfied", "field snapshot written".to_string(), outputs.iter().find(|o| o.contains("snapshot") || o.contains("thermal_2d")).cloned())
                } else {
                    ("not_satisfied", "no field snapshot artifact".to_string(), None)
                }
            }
            "vtk" => {
                if has(".vtk") {
                    ("satisfied", "VTK artifact written".to_string(), outputs.iter().find(|o| o.ends_with(".vtk")).cloned())
                } else {
                    ("not_satisfied", "no VTK artifact written".to_string(), None)
                }
            }
            "history" | "residual_history" => {
                if history.len() >= 1 {
                    ("satisfied", format!("{} history samples", history.len()), Some("history.jsonl".to_string()))
                } else {
                    ("not_satisfied", "history missing".to_string(), None)
                }
            }
            "force_history" => (
                "satisfied",
                "force coefficients recorded in history.jsonl".to_string(),
                Some("history.jsonl".to_string()),
            ),
            "time_averaged_cd" | "time_averaged_cl" | "cd" | "cl" => {
                if verification.averaging_window.is_some() {
                    ("satisfied", format!("{} check: {}", if name.contains("cd") { "force_convergence" } else { "force_convergence" }, verification.steady_or_oscillatory), Some("result.json".to_string()))
                } else if verification.checks.iter().any(|c| c.code == "force_convergence" && c.detail.contains("no force")) {
                    ("blocked", "case has no force-producing obstacle".to_string(), None)
                } else {
                    ("not_satisfied", "insufficient force averaging window".to_string(), None)
                }
            }
            "cp_distribution" => {
                if has("surface_cp") {
                    ("satisfied", "surface Cp artifact written".to_string(), outputs.iter().find(|o| o.contains("surface_cp")).cloned())
                } else {
                    ("not_satisfied", "surface_cp artifact missing".to_string(), None)
                }
            }
            "default_plots" | "plots" => {
                let ok = !plots.is_empty() && plots.iter().all(|p| p.status == "ok");
                if ok {
                    ("satisfied", format!("{} plots generated", plots.len()), plots.first().map(|p| p.path.clone()))
                } else {
                    ("not_satisfied", "default plots missing or failed".to_string(), None)
                }
            }
            "pressure_loss_k" => (
                "blocked",
                "pressure loss coefficient K is not computed by vortex-cli; derive it from the snapshot pressure field".to_string(),
                None,
            ),
            "reattachment_length" => (
                "blocked",
                "reattachment length is not computed by vortex-cli; derive it from the snapshot velocity field".to_string(),
                None,
            ),
            other => (
                "blocked",
                format!("unknown deliverable '{other}'; supported: result_json, field_snapshot, vtk, history, residual_history, force_history, time_averaged_cd, time_averaged_cl, cd, cl, cp_distribution, default_plots, plots"),
                None,
            ),
        };
        out.push(DeliverableStatus {
            name: name.clone(),
            status: status.to_string(),
            reason: reason.clone(),
            artifact,
        });
    }
    let _ = objective;
    out
}

/// Default structured conventions record. Solver-specific fields are filled by
/// the runner where the engine config is available.
pub fn base_conventions(case: &CaseDocument, analysis: &str) -> Conventions {
    let dim = if case.dimension == vortex_ir::Dimension::D2 {
        "2d"
    } else {
        "3d"
    };
    Conventions {
        dimension: dim.to_string(),
        units: "solver fields are in lattice units; case domain lengths and reference quantities are reported in the case units (SI by convention)".to_string(),
        grid: [
            case.grid.nx,
            case.grid.ny,
            if case.dimension == vortex_ir::Dimension::D3 { case.grid.nz } else { 1 },
        ],
        domain: [case.grid.lx, case.grid.ly, case.grid.lz],
        reynolds: case.fluid.reynolds,
        u_ref_lattice: case.fluid.u_inflow,
        char_length_lattice: None,
        ref_area_lattice: None,
        rho_ref: 1.0,
        cd_definition: "Cd = 2 Fx / (rho_ref * u_ref^2 * A_ref), drag along +x".to_string(),
        cl_definition: "Cl = 2 Fy / (rho_ref * u_ref^2 * A_ref), lift along +y".to_string(),
        force_sign: "forces are integrated on solid obstacles; positive x is downstream".to_string(),
        model: format!("analysis={analysis}"), // replaced by runner with solver details
        tau: None,
        les: false,
        les_cs: None,
        dx_m: None,
        time_step: None,
        notes: vec![
            "Re uses case.fluid.reynolds with case.ref_length when set, else the solver characteristic length".to_string(),
        ],
    }
}

fn svg_plot(title: &str, series: &[(String, Vec<(f64, f64)>, String)], y_log: bool) -> String {
    let w = 640.0f64;
    let h = 260.0f64;
    let pad = 36.0f64;
    let all_y: Vec<f64> = series
        .iter()
        .flat_map(|(_, pts, _)| pts.iter().map(|p| p.1))
        .filter(|v| v.is_finite())
        .collect();
    let (mut ymin, mut ymax) = (f64::INFINITY, f64::NEG_INFINITY);
    for v in &all_y {
        let t = if y_log { v.max(1e-12).log10() } else { *v };
        ymin = ymin.min(t);
        ymax = ymax.max(t);
    }
    if !ymin.is_finite() || !ymax.is_finite() {
        ymin = 0.0;
        ymax = 1.0;
    }
    if (ymax - ymin).abs() < 1e-12 {
        ymax = ymin + 1.0;
    }
    let xmax = series
        .iter()
        .flat_map(|(_, pts, _)| pts.iter().map(|p| p.0))
        .fold(1.0f64, f64::max);
    let sx = |x: f64| pad + (x / xmax.max(1.0)) * (w - 2.0 * pad);
    let sy = |y: f64| {
        let t = if y_log { y.max(1e-12).log10() } else { y };
        h - pad - ((t - ymin) / (ymax - ymin)) * (h - 2.0 * pad)
    };
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\"><rect width=\"100%\" height=\"100%\" fill=\"#ffffff\"/><text x=\"{pad}\" y=\"22\" font-family=\"sans-serif\" font-size=\"14\" fill=\"#111\">{title}</text><line x1=\"{pad}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"#999\"/><line x1=\"{pad}\" y1=\"{pad}\" x2=\"{pad}\" y2=\"{}\" stroke=\"#999\"/>",
        h - pad, w - pad, h - pad, h - pad
    );
    for (label, pts, color) in series {
        let poly: Vec<String> = pts
            .iter()
            .filter(|p| p.1.is_finite())
            .map(|p| format!("{:.1},{:.1}", sx(p.0), sy(p.1)))
            .collect();
        svg.push_str(&format!(
            "<polyline fill=\"none\" stroke=\"{color}\" stroke-width=\"1.5\" points=\"{}\"/>",
            poly.join(" ")
        ));
        svg.push_str(&format!(
            "<text x=\"{}\" y=\"{}\" font-family=\"sans-serif\" font-size=\"11\" fill=\"{color}\">{label}</text>",
            w - pad - 80.0,
            16.0 + series.iter().position(|s| s.0 == *label).unwrap_or(0) as f64 * 14.0
        ));
    }
    svg.push_str("</svg>\n");
    svg
}

/// Generate default history plots. Failures are non-blocking artifacts.
pub fn write_history_plots(history: &[HistoryRow], target_dir: &Path) -> Vec<PlotArtifact> {
    let mut out = Vec::new();
    let plot_dir = target_dir.join("plots");
    let residual_pts: Vec<(f64, f64)> = history
        .iter()
        .map(|r| (r.step as f64, r.residual as f64))
        .collect();
    let residual_svg = svg_plot(
        "Residual history (log10)",
        &[("residual".to_string(), residual_pts, "#1B4965".to_string())],
        true,
    );
    match fs::create_dir_all(&plot_dir).and_then(|_| {
        atomic_write(
            &plot_dir.join("residual_history.svg"),
            residual_svg.as_bytes(),
        )
        .map_err(|e| std::io::Error::other(e.message().to_string()))
    }) {
        Ok(()) => out.push(PlotArtifact {
            name: "residual_history".to_string(),
            path: "plots/residual_history.svg".to_string(),
            status: "ok".to_string(),
            error: None,
        }),
        Err(e) => out.push(PlotArtifact {
            name: "residual_history".to_string(),
            path: "plots/residual_history.svg".to_string(),
            status: "failed".to_string(),
            error: Some(e.to_string()),
        }),
    }
    let has_forces = history
        .iter()
        .any(|r| r.cd.abs() > 1e-12 || r.cl.abs() > 1e-12);
    if has_forces {
        let cd_pts: Vec<(f64, f64)> = history
            .iter()
            .map(|r| (r.step as f64, r.cd as f64))
            .collect();
        let cl_pts: Vec<(f64, f64)> = history
            .iter()
            .map(|r| (r.step as f64, r.cl as f64))
            .collect();
        let svg = svg_plot(
            "Force coefficients",
            &[
                ("Cd".to_string(), cd_pts, "#B83A2D".to_string()),
                ("Cl".to_string(), cl_pts, "#1B4965".to_string()),
            ],
            false,
        );
        match fs::create_dir_all(&plot_dir).and_then(|_| {
            atomic_write(&plot_dir.join("force_history.svg"), svg.as_bytes())
                .map_err(|e| std::io::Error::other(e.message().to_string()))
        }) {
            Ok(()) => out.push(PlotArtifact {
                name: "force_history".to_string(),
                path: "plots/force_history.svg".to_string(),
                status: "ok".to_string(),
                error: None,
            }),
            Err(e) => out.push(PlotArtifact {
                name: "force_history".to_string(),
                path: "plots/force_history.svg".to_string(),
                status: "failed".to_string(),
                error: Some(e.to_string()),
            }),
        }
    }
    out
}

/// Serializable launch spec hashed for the approval gate.
#[derive(Debug, Serialize)]
pub struct PlanSpec {
    pub schema_version: String,
    pub case_hash: String,
    pub analysis: String,
    pub steps: u32,
    pub avg_from: u32,
    pub timeout_secs: Option<u64>,
    pub output_dir: Option<String>,
    pub backend: String,
    pub gpu_duty: f32,
    pub batch_target_ms: u32,
    pub max_threads: usize,
    pub max_memory_fraction: f32,
    pub max_memory_bytes: Option<u64>,
    pub unthrottled: bool,
    pub allow_outside_envelope: bool,
}

pub fn build_plan_spec(
    case: &CaseDocument,
    analysis: &str,
    steps: u32,
    avg_from: u32,
    timeout_secs: Option<u64>,
    out_dir: Option<&Path>,
    budget: &vortex_lbm::RunBudget,
    allow_outside_envelope: bool,
) -> PlanSpec {
    PlanSpec {
        schema_version: "1".to_string(),
        case_hash: case_hash(case),
        analysis: analysis.to_string(),
        steps,
        avg_from,
        timeout_secs,
        output_dir: out_dir.map(|p| p.display().to_string()),
        backend: budget.backend.label().to_string(),
        gpu_duty: budget.duty(),
        batch_target_ms: budget.batch_target_ms,
        max_threads: budget.max_threads,
        max_memory_fraction: budget.max_memory_fraction,
        max_memory_bytes: budget.max_memory_bytes,
        unthrottled: budget.unthrottled,
        allow_outside_envelope,
    }
}

pub fn plan_hash(spec: &PlanSpec) -> Result<String, CliError> {
    let text = serde_json::to_string(spec)
        .map_err(|e| CliError::Other(format!("failed to serialize plan spec: {e}")))?;
    Ok(sha256_hex(text.as_bytes()))
}

pub fn empty_budget_summary() -> BudgetSummary {
    BudgetSummary {
        gpu_duty: 0.0,
        batch_target_ms: 0,
        max_threads: 0,
        effective_threads: 0,
        max_memory_fraction: 0.0,
        max_memory_bytes: 0,
        backend: vortex_lbm::RunBackend::Auto,
        unthrottled: false,
    }
}

pub fn history_to_jsonl(history: &[HistoryRow]) -> Result<String, CliError> {
    let mut out = String::new();
    for row in history {
        out.push_str(
            &serde_json::to_string(row)
                .map_err(|e| CliError::Other(format!("failed to serialize history: {e}")))?,
        );
        out.push('\n');
    }
    Ok(out)
}

pub fn parse_history_file(path: &Path) -> Vec<HistoryRow> {
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    text.lines()
        .filter_map(|line| serde_json::from_str::<HistoryRow>(line).ok())
        .collect()
}
