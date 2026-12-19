mod checks;
mod contract;
mod job;
mod resources;
mod runner;

use std::env;
use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use serde::{Deserialize, Serialize};
use vortex_compressible::{CompressibleBc, CompressibleConfig3D, CompressibleSolver3D};
use vortex_ir::grid::{fit_grid_to_budget, format_bytes, max_nx_with_shape};
use vortex_ir::{
    safe_case_token, CaseDocument, FieldSnapshot, FieldSnapshot3D, SolverTelemetry, SurfaceField3D,
};
use vortex_lbm::thermal::ThermalSnapshot2D;
use vortex_lbm::{
    extract_surface_3d, probe_adapter, BudgetSummary, CpuLbmSolver, CpuLbmSolver3D, LbmConfig,
    LbmConfig3D, LbmEngine3D, RunBackend, RunBudget,
};

use contract::{
    compact_json, is_safe_run_id, new_run_id, CliError, EnvelopeReport, Manifest, ResultDocument,
    EXIT_ERROR, EXIT_INVALID_INPUT, EXIT_OK, EXIT_RESOURCE,
};
use job::{inspect_input, load_batch, load_input, validate_input, Input, JobBudget};
use resources::{probe_system, process_alive, SystemResources};

#[derive(Debug, Clone, PartialEq)]
struct BudgetFlags {
    backend: Option<RunBackend>,
    gpu_duty: Option<f32>,
    batch_target_ms: Option<u32>,
    threads: Option<usize>,
    unthrottled: bool,
    max_mem_bytes: Option<u64>,
    max_mem_fraction: Option<f32>,
}

impl Default for BudgetFlags {
    fn default() -> Self {
        Self {
            backend: None,
            gpu_duty: None,
            batch_target_ms: None,
            threads: None,
            unthrottled: false,
            max_mem_bytes: None,
            max_mem_fraction: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct RunArgs {
    input: PathBuf,
    steps: Option<u32>,
    out_dir: Option<PathBuf>,
    avg_from: Option<u32>,
    json: bool,
    force: bool,
    detach: bool,
    wait_lock: bool,
    timeout_secs: Option<u64>,
    run_id: Option<String>,
    budget: BudgetFlags,
    analysis_override: Option<String>,
    approve: Option<String>,
    allow_outside_envelope: bool,
}

impl RunArgs {
    fn new(input: PathBuf) -> Self {
        Self {
            input,
            steps: None,
            out_dir: None,
            avg_from: None,
            json: false,
            force: false,
            detach: false,
            wait_lock: false,
            timeout_secs: None,
            run_id: None,
            budget: BudgetFlags::default(),
            analysis_override: None,
            approve: None,
            allow_outside_envelope: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct PlanArgs {
    input: PathBuf,
    steps: Option<u32>,
    avg_from: Option<u32>,
    timeout_secs: Option<u64>,
    out_dir: Option<PathBuf>,
    json: bool,
    budget: BudgetFlags,
    allow_outside_envelope: bool,
}

#[derive(Debug, PartialEq)]
enum Command {
    Help,
    Validate {
        input: Option<PathBuf>,
        json: bool,
    },
    Vv3D {
        prefer_gpu: bool,
        out_dir: PathBuf,
    },
    SodTube {
        out_dir: PathBuf,
    },
    InitCase {
        preset: String,
        out_path: PathBuf,
    },
    Run(RunArgs),
    Thermal {
        case_path: PathBuf,
        steps: u32,
        prefer_gpu: bool,
        out_dir: Option<PathBuf>,
        approve: Option<String>,
        allow_outside_envelope: bool,
    },
    Cht {
        config_path: PathBuf,
        out_dir: Option<PathBuf>,
    },
    Steady {
        config_path: PathBuf,
    },
    Info {
        json: bool,
    },
    Capabilities {
        json: bool,
    },
    Inspect {
        input: PathBuf,
        json: bool,
    },
    Plan(PlanArgs),
    Status {
        target: String,
        json: bool,
        verify: bool,
    },
    Benchmark {
        target: String,
        json: bool,
    },
    Result {
        target: String,
        json: bool,
        summary: bool,
        full: bool,
    },
    Batch {
        manifest: PathBuf,
        json: bool,
        out_root: Option<PathBuf>,
        wait_lock: bool,
        force: bool,
    },
    Clean {
        dir: Option<PathBuf>,
        keep: usize,
        yes: bool,
        json: bool,
    },
}

impl Command {
    fn json_requested(&self) -> bool {
        match self {
            Command::Validate { json, .. }
            | Command::Info { json }
            | Command::Capabilities { json }
            | Command::Inspect { json, .. }
            | Command::Result { json, .. }
            | Command::Status { json, .. }
            | Command::Benchmark { json, .. }
            | Command::Batch { json, .. }
            | Command::Clean { json, .. } => *json,
            Command::Run(args) => args.json,
            Command::Plan(args) => args.json,
            _ => false,
        }
    }
}

#[derive(Debug, Serialize)]
struct RunMeta {
    case_id: String,
    case_name: String,
    backend: String,
    nx: u32,
    ny: u32,
    nz: u32,
    reynolds: f64,
    steps_requested: u32,
    steps_completed: u64,
    max_speed: f32,
    residual: f32,
    cd: f32,
    cl: f32,
    diverged: bool,
    elapsed_ms: u128,
    flux_history: Vec<serde_json::Value>,
    force_history: Vec<serde_json::Value>,
}

fn print_help() {
    println!(
        "vortex 3.0.0-alpha.1 - AK-Vortex CFD solver CLI

AGENT WORKFLOW (control commands accept --json and stay under 2 KB on stdout):
  vortex capabilities              list commands, schemas and exit codes
  vortex inspect <input>           counts, ranges and names only
  vortex validate <input>          schema and reference checks
  vortex plan <input>              memory, budget and verdict before compute
  vortex run <job.json>            one job, artifacts in runs/<run_id>/
  vortex result <run_id|path>      bounded summary from result.json
  vortex batch <batch.json>        sequential jobs, JSONL events, final summary
  vortex clean --keep N --yes      remove old runs (dry run without --yes)

INPUT:
  job.json   one reviewable job: schema_version, id, case, steps, budget
  case.json  legacy case accepted anywhere a job is accepted

RUN FLAGS:
  --steps N --out DIR --avg-from N --json --force --detach --wait
  --timeout-secs N --backend auto|cpu|gpu|low-power --gpu-duty F
  --batch-target-ms N --threads N --unthrottled --max-mem BYTES|N%

EXIT CODES:
  0 ok, 1 error, 2 invalid input, 3 diverged, 4 resource refused, 5 cancelled

OTHER COMMANDS:
  vortex info [--json]             host RAM, CPU and GPU adapter
  vortex init-case <preset> <out.json>
  vortex validate                  benchmark smoke suite when no input is given
  vortex vv-3d [--cpu|--gpu] [--out <dir>]
  vortex sod-tube [--out <dir>]
  vortex steady <config.json>
  vortex cht <config.json> [--out <dir>]
  vortex thermal <case.json> [--steps N] [--cpu|--gpu] [--out <dir>]

PRESETS (for init-case):
  cavity, cylinder, step, orifice, nozzle, cavity3d, sphere3d"
    );
}

fn parse_budget_flag(
    flag: &str,
    iter: &mut impl Iterator<Item = String>,
    budget: &mut BudgetFlags,
) -> Result<bool, String> {
    match flag {
        "--cpu" => {
            budget.backend = Some(RunBackend::Cpu);
            Ok(true)
        }
        "--gpu" => {
            budget.backend = Some(RunBackend::Gpu);
            Ok(true)
        }
        "--backend" => {
            let value = iter
                .next()
                .ok_or_else(|| "--backend requires auto|cpu|gpu|low-power".to_string())?;
            budget.backend = Some(
                RunBackend::parse(&value)
                    .ok_or_else(|| format!("invalid --backend value: {value}"))?,
            );
            Ok(true)
        }
        "--gpu-duty" => {
            let value = iter
                .next()
                .ok_or_else(|| "--gpu-duty requires a value in [0.05, 1.0]".to_string())?;
            let duty: f32 = value
                .parse()
                .map_err(|_| format!("invalid --gpu-duty value: {value}"))?;
            if !(0.05..=1.0).contains(&duty) {
                return Err(format!("--gpu-duty {duty} out of range [0.05, 1.0]"));
            }
            budget.gpu_duty = Some(duty);
            Ok(true)
        }
        "--batch-target-ms" => {
            let value = iter
                .next()
                .ok_or_else(|| "--batch-target-ms requires an integer in [1, 1000]".to_string())?;
            let ms: u32 = value
                .parse()
                .map_err(|_| format!("invalid --batch-target-ms value: {value}"))?;
            if ms == 0 || ms > 1000 {
                return Err(format!("--batch-target-ms {ms} out of range [1, 1000]"));
            }
            budget.batch_target_ms = Some(ms);
            Ok(true)
        }
        "--threads" => {
            let value = iter
                .next()
                .ok_or_else(|| "--threads requires a positive integer".to_string())?;
            let n: usize = value
                .parse()
                .map_err(|_| format!("invalid --threads value: {value}"))?;
            if n == 0 {
                return Err("--threads must be at least 1".to_string());
            }
            budget.threads = Some(n);
            Ok(true)
        }
        "--unthrottled" => {
            budget.unthrottled = true;
            Ok(true)
        }
        "--max-mem" => {
            let value = iter
                .next()
                .ok_or_else(|| "--max-mem requires bytes or a percentage".to_string())?;
            let v = value.trim();
            if let Some(p) = v.strip_suffix('%') {
                let pct: f32 = p
                    .parse()
                    .map_err(|_| format!("invalid --max-mem percentage: {value}"))?;
                if !(1.0..=100.0).contains(&pct) {
                    return Err("--max-mem percentage must be in [1, 100]".to_string());
                }
                budget.max_mem_fraction = Some(pct / 100.0);
                budget.max_mem_bytes = None;
            } else {
                budget.max_mem_bytes = Some(parse_byte_size(v)?);
                budget.max_mem_fraction = None;
            }
            Ok(true)
        }
        _ => Ok(false),
    }
}

fn parse_steps(value: String) -> Result<u32, String> {
    let steps: u32 = value
        .parse()
        .map_err(|_| format!("invalid --steps value: {value}"))?;
    if steps == 0 {
        return Err("--steps must be greater than 0".to_string());
    }
    Ok(steps)
}

/// Parse a byte size: plain bytes, or a decimal value with K, M, G or T
/// suffix (powers of 1024, case-insensitive). Also accepts KB, MB, GB, TB.
fn parse_byte_size(value: &str) -> Result<u64, String> {
    let v = value.trim();
    let lower = v.to_ascii_lowercase();
    let (number, multiplier) = if let Some(num) = lower.strip_suffix("tb") {
        (num, 1024u64.pow(4))
    } else if let Some(num) = lower.strip_suffix('t') {
        (num, 1024u64.pow(4))
    } else if let Some(num) = lower.strip_suffix("gb") {
        (num, 1024u64.pow(3))
    } else if let Some(num) = lower.strip_suffix('g') {
        (num, 1024u64.pow(3))
    } else if let Some(num) = lower.strip_suffix("mb") {
        (num, 1024u64.pow(2))
    } else if let Some(num) = lower.strip_suffix('m') {
        (num, 1024u64.pow(2))
    } else if let Some(num) = lower.strip_suffix("kb") {
        (num, 1024u64)
    } else if let Some(num) = lower.strip_suffix('k') {
        (num, 1024u64)
    } else if let Some(num) = lower.strip_suffix('b') {
        (num, 1u64)
    } else {
        (lower.as_str(), 1u64)
    };
    if number.is_empty() || !number.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return Err(format!("invalid --max-mem value: {value}"));
    }
    let amount: f64 = number
        .parse()
        .map_err(|_| format!("invalid --max-mem value: {value}"))?;
    if !amount.is_finite() || amount < 0.0 {
        return Err(format!("invalid --max-mem value: {value}"));
    }
    Ok((amount * multiplier as f64) as u64)
}

fn parse_args<I>(args: I) -> Result<Command, String>
where
    I: IntoIterator<Item = String>,
{
    let mut iter = args.into_iter();
    let _bin = iter.next();
    let Some(sub) = iter.next() else {
        return Ok(Command::Help);
    };

    match sub.as_str() {
        "-h" | "--help" | "help" => Ok(Command::Help),
        "validate" => {
            let mut input: Option<PathBuf> = None;
            let mut json = false;
            while let Some(flag) = iter.next() {
                match flag.as_str() {
                    "--json" => json = true,
                    other if !other.starts_with("--") && input.is_none() => {
                        input = Some(PathBuf::from(other));
                    }
                    other => return Err(format!("unknown argument for validate: {other}")),
                }
            }
            Ok(Command::Validate { input, json })
        }
        "info" => {
            let mut json = false;
            while let Some(flag) = iter.next() {
                match flag.as_str() {
                    "--json" => json = true,
                    other => return Err(format!("unknown flag for info: {other}")),
                }
            }
            Ok(Command::Info { json })
        }
        "capabilities" => {
            let mut json = false;
            while let Some(flag) = iter.next() {
                match flag.as_str() {
                    "--json" => json = true,
                    other => return Err(format!("unknown flag for capabilities: {other}")),
                }
            }
            Ok(Command::Capabilities { json })
        }
        "inspect" => {
            let input = iter
                .next()
                .ok_or_else(|| "missing <job-or-case.json> for inspect".to_string())?;
            let mut json = false;
            while let Some(flag) = iter.next() {
                match flag.as_str() {
                    "--json" => json = true,
                    other => return Err(format!("unknown flag for inspect: {other}")),
                }
            }
            Ok(Command::Inspect {
                input: PathBuf::from(input),
                json,
            })
        }
        "plan" => {
            let input = iter
                .next()
                .ok_or_else(|| "missing <job-or-case.json> for plan".to_string())?;
            let mut json = false;
            let mut steps: Option<u32> = None;
            let mut avg_from: Option<u32> = None;
            let mut timeout_secs: Option<u64> = None;
            let mut out_dir: Option<PathBuf> = None;
            let mut budget = BudgetFlags::default();
            let mut allow_outside_envelope = false;
            while let Some(flag) = iter.next() {
                match flag.as_str() {
                    "--json" => json = true,
                    "--steps" => {
                        let val = iter
                            .next()
                            .ok_or_else(|| "--steps requires a positive integer".to_string())?;
                        steps = Some(parse_steps(val)?);
                    }
                    "--avg-from" => {
                        let val = iter
                            .next()
                            .ok_or_else(|| "--avg-from requires a non-negative integer".to_string())?;
                        let n = val
                            .parse::<u32>()
                            .map_err(|_| format!("invalid --avg-from value: {val}"))?;
                        avg_from = Some(n);
                    }
                    "--timeout-secs" => {
                        let val = iter
                            .next()
                            .ok_or_else(|| "--timeout-secs requires a positive integer".to_string())?;
                        let secs = val
                            .parse::<u64>()
                            .map_err(|_| format!("invalid --timeout-secs value: {val}"))?;
                        if secs == 0 {
                            return Err("--timeout-secs must be greater than 0".to_string());
                        }
                        timeout_secs = Some(secs);
                    }
                    "--out" => {
                        let dir = iter
                            .next()
                            .ok_or_else(|| "--out requires a directory path".to_string())?;
                        out_dir = Some(PathBuf::from(dir));
                    }
                    "--allow-outside-envelope" => allow_outside_envelope = true,
                    other => {
                        if !parse_budget_flag(other, &mut iter, &mut budget)? {
                            return Err(format!("unknown flag for plan: {other}"));
                        }
                    }
                }
            }
            Ok(Command::Plan(PlanArgs {
                input: PathBuf::from(input),
                steps,
                avg_from,
                timeout_secs,
                out_dir,
                json,
                budget,
                allow_outside_envelope,
            }))
        }
        "status" | "verify" | "benchmark" => {
            let target = iter
                .next()
                .ok_or_else(|| format!("missing <run_id|path> for {sub}"))?;
            let mut json = false;
            while let Some(flag) = iter.next() {
                match flag.as_str() {
                    "--json" => json = true,
                    other => return Err(format!("unknown flag for {sub}: {other}")),
                }
            }
            if sub == "benchmark" {
                Ok(Command::Benchmark {
                    target,
                    json,
                })
            } else {
                Ok(Command::Status {
                    target,
                    json,
                    verify: sub == "verify",
                })
            }
        }
        "result" => {
            let target = iter
                .next()
                .ok_or_else(|| "missing <run_id|path> for result".to_string())?;
            let mut json = false;
            let mut summary = false;
            let mut full = false;
            while let Some(flag) = iter.next() {
                match flag.as_str() {
                    "--json" => json = true,
                    "--summary" => summary = true,
                    "--detail" => {
                        let value = iter
                            .next()
                            .ok_or_else(|| "--detail requires full".to_string())?;
                        if value != "full" {
                            return Err(format!("invalid --detail value: {value} (expected full)"));
                        }
                        full = true;
                    }
                    other => return Err(format!("unknown flag for result: {other}")),
                }
            }
            Ok(Command::Result {
                target,
                json,
                summary,
                full,
            })
        }
        "batch" => {
            let manifest = iter
                .next()
                .ok_or_else(|| "missing <batch.json> for batch".to_string())?;
            let mut json = false;
            let mut out_root = None;
            let mut wait_lock = false;
            let mut force = false;
            while let Some(flag) = iter.next() {
                match flag.as_str() {
                    "--json" => json = true,
                    "--out-root" => {
                        let dir = iter
                            .next()
                            .ok_or_else(|| "--out-root requires a directory path".to_string())?;
                        out_root = Some(PathBuf::from(dir));
                    }
                    "--wait" => wait_lock = true,
                    "--force" => force = true,
                    other => return Err(format!("unknown flag for batch: {other}")),
                }
            }
            Ok(Command::Batch {
                manifest: PathBuf::from(manifest),
                json,
                out_root,
                wait_lock,
                force,
            })
        }
        "clean" => {
            let mut dir = None;
            let mut keep: usize = 10;
            let mut yes = false;
            let mut json = false;
            while let Some(flag) = iter.next() {
                match flag.as_str() {
                    "--dir" => {
                        let value = iter
                            .next()
                            .ok_or_else(|| "--dir requires a directory path".to_string())?;
                        dir = Some(PathBuf::from(value));
                    }
                    "--keep" => {
                        let value = iter
                            .next()
                            .ok_or_else(|| "--keep requires a non-negative integer".to_string())?;
                        keep = value
                            .parse::<usize>()
                            .map_err(|_| format!("invalid --keep value: {value}"))?;
                    }
                    "--yes" => yes = true,
                    "--json" => json = true,
                    other => return Err(format!("unknown flag for clean: {other}")),
                }
            }
            Ok(Command::Clean {
                dir,
                keep,
                yes,
                json,
            })
        }
        "vv-3d" => {
            let mut prefer_gpu = true;
            let mut out_dir = PathBuf::from("output/vv_3d");
            while let Some(flag) = iter.next() {
                match flag.as_str() {
                    "--cpu" => prefer_gpu = false,
                    "--gpu" => prefer_gpu = true,
                    "--out" => {
                        let dir = iter
                            .next()
                            .ok_or_else(|| "--out requires a directory path".to_string())?;
                        out_dir = PathBuf::from(dir);
                    }
                    other => return Err(format!("unknown flag for vv-3d: {other}")),
                }
            }
            Ok(Command::Vv3D {
                prefer_gpu,
                out_dir,
            })
        }
        "sod-tube" => {
            let mut out_dir = PathBuf::from("output/bench_sod_tube");
            while let Some(flag) = iter.next() {
                match flag.as_str() {
                    "--out" => {
                        let dir = iter
                            .next()
                            .ok_or_else(|| "--out requires a directory path".to_string())?;
                        out_dir = PathBuf::from(dir);
                    }
                    other => return Err(format!("unknown flag for sod-tube: {other}")),
                }
            }
            Ok(Command::SodTube { out_dir })
        }
        "init-case" => {
            let preset = iter
                .next()
                .ok_or_else(|| "missing <preset> for init-case".to_string())?;
            let out_path = iter
                .next()
                .ok_or_else(|| "missing <out.json> for init-case".to_string())?;
            if let Some(extra) = iter.next() {
                return Err(format!("unexpected argument for init-case: {extra}"));
            }
            Ok(Command::InitCase {
                preset,
                out_path: PathBuf::from(out_path),
            })
        }
        "run" => {
            let input = iter
                .next()
                .ok_or_else(|| "missing <job-or-case.json> for run".to_string())?;
            let mut args = RunArgs::new(PathBuf::from(input));
            while let Some(flag) = iter.next() {
                match flag.as_str() {
                    "--steps" => {
                        let val = iter
                            .next()
                            .ok_or_else(|| "--steps requires a positive integer".to_string())?;
                        args.steps = Some(parse_steps(val)?);
                    }
                    "--avg-from" => {
                        let val = iter.next().ok_or_else(|| {
                            "--avg-from requires a non-negative integer".to_string()
                        })?;
                        let n = val
                            .parse::<u32>()
                            .map_err(|_| format!("invalid --avg-from value: {val}"))?;
                        args.avg_from = Some(n);
                    }
                    "--out" => {
                        let dir = iter
                            .next()
                            .ok_or_else(|| "--out requires a directory path".to_string())?;
                        args.out_dir = Some(PathBuf::from(dir));
                    }
                    "--json" => args.json = true,
                    "--force" => args.force = true,
                    "--detach" => args.detach = true,
                    "--wait" => args.wait_lock = true,
                    "--approve" => {
                        let val = iter
                            .next()
                            .ok_or_else(|| "--approve requires a plan hash".to_string())?;
                        args.approve = Some(val);
                    }
                    "--allow-outside-envelope" => args.allow_outside_envelope = true,
                    "--timeout-secs" => {
                        let val = iter.next().ok_or_else(|| {
                            "--timeout-secs requires a positive integer".to_string()
                        })?;
                        let secs = val
                            .parse::<u64>()
                            .map_err(|_| format!("invalid --timeout-secs value: {val}"))?;
                        if secs == 0 {
                            return Err("--timeout-secs must be greater than 0".to_string());
                        }
                        args.timeout_secs = Some(secs);
                    }
                    "--run-id" => {
                        let val = iter
                            .next()
                            .ok_or_else(|| "--run-id requires a value".to_string())?;
                        if !is_safe_run_id(&val) {
                            return Err(format!("invalid --run-id value: {val}"));
                        }
                        args.run_id = Some(val);
                    }
                    other => {
                        if !parse_budget_flag(other, &mut iter, &mut args.budget)? {
                            return Err(format!("unknown flag for run: {other}"));
                        }
                    }
                }
            }
            Ok(Command::Run(args))
        }
        "thermal" => {
            let case_path = iter
                .next()
                .ok_or_else(|| "missing <case.json> for thermal".to_string())?;
            let mut steps: u32 = 1000;
            let mut prefer_gpu = true;
            let mut out_dir: Option<PathBuf> = None;
            let mut approve: Option<String> = None;
            let mut allow_outside_envelope = false;
            while let Some(flag) = iter.next() {
                match flag.as_str() {
                    "--steps" => {
                        let val = iter
                            .next()
                            .ok_or_else(|| "--steps requires a positive integer".to_string())?;
                        steps = parse_steps(val)?;
                    }
                    "--cpu" => prefer_gpu = false,
                    "--gpu" => prefer_gpu = true,
                    "--approve" => {
                        let val = iter
                            .next()
                            .ok_or_else(|| "--approve requires a plan hash".to_string())?;
                        approve = Some(val);
                    }
                    "--allow-outside-envelope" => allow_outside_envelope = true,
                    "--out" => {
                        let dir = iter
                            .next()
                            .ok_or_else(|| "--out requires a directory path".to_string())?;
                        out_dir = Some(PathBuf::from(dir));
                    }
                    other => return Err(format!("unknown flag for thermal: {other}")),
                }
            }
            Ok(Command::Thermal {
                case_path: PathBuf::from(case_path),
                steps,
                prefer_gpu,
                out_dir,
                approve,
                allow_outside_envelope,
            })
        }
        "steady" => {
            let config_path = iter
                .next()
                .ok_or_else(|| "missing <config.json> for steady".to_string())?;
            if let Some(extra) = iter.next() {
                return Err(format!("unexpected argument for steady: {extra}"));
            }
            Ok(Command::Steady {
                config_path: PathBuf::from(config_path),
            })
        }
        "cht" => {
            let config_path = iter
                .next()
                .ok_or_else(|| "missing <config.json> for cht".to_string())?;
            let mut out_dir: Option<PathBuf> = None;
            while let Some(flag) = iter.next() {
                match flag.as_str() {
                    "--out" => {
                        let dir = iter
                            .next()
                            .ok_or_else(|| "--out requires a directory path".to_string())?;
                        out_dir = Some(PathBuf::from(dir));
                    }
                    other => return Err(format!("unknown flag for cht: {other}")),
                }
            }
            Ok(Command::Cht {
                config_path: PathBuf::from(config_path),
                out_dir,
            })
        }
        other => Err(format!("unknown subcommand: {other}")),
    }
}

fn preset_case(name: &str) -> Result<CaseDocument, String> {
    match name {
        "cavity" => {
            let mut c = CaseDocument::cavity_re400();
            c.id = "2d_cavity_re100".to_string();
            c.name = "2D Lid-Driven Cavity (Re=100)".to_string();
            c.grid.nx = 64;
            c.grid.ny = 64;
            c.fluid.reynolds = 100.0;
            Ok(c)
        }
        "cylinder" => Ok(CaseDocument::cylinder_re100()),
        "step" => Ok(CaseDocument::step_re100()),
        "orifice" => Ok(CaseDocument::orifice_1p1h()),
        "nozzle" => Ok(CaseDocument::supersonic_nozzle()),
        "cavity3d" => Ok(CaseDocument::cavity_3d_re100()),
        "sphere3d" => Ok(CaseDocument::sphere_3d_re100()),
        other => Err(format!(
            "unknown preset '{other}' (expected: cavity, cylinder, step, orifice, nozzle, cavity3d, sphere3d)"
        )),
    }
}

fn format_vtk_structured_points(snap: &FieldSnapshot) -> String {
    let nx = snap.nx;
    let ny = snap.ny;
    let n_points = (nx as usize) * (ny as usize);
    let mut out = String::with_capacity(n_points * 48);

    let _ = writeln!(out, "# vtk DataFile Version 3.0");
    let _ = writeln!(out, "AK-Vortex FieldSnapshot step {}", snap.step);
    let _ = writeln!(out, "ASCII");
    let _ = writeln!(out, "DATASET STRUCTURED_POINTS");
    let _ = writeln!(out, "DIMENSIONS {nx} {ny} 1");
    let _ = writeln!(out, "ORIGIN 0 0 0");
    let _ = writeln!(out, "SPACING 1 1 1");
    let _ = writeln!(out, "POINT_DATA {n_points}");

    let _ = writeln!(out, "VECTORS velocity float");
    for i in 0..n_points {
        let u = snap.u.get(i).copied().unwrap_or(0.0);
        let v = snap.v.get(i).copied().unwrap_or(0.0);
        let _ = writeln!(out, "{u:.6e} {v:.6e} 0.0");
    }

    write_vtk_scalar(&mut out, "speed", &snap.speed, n_points);
    write_vtk_scalar(&mut out, "pressure", &snap.pressure, n_points);
    write_vtk_scalar(&mut out, "vorticity", &snap.vorticity, n_points);

    let _ = writeln!(out, "SCALARS solid int 1");
    let _ = writeln!(out, "LOOKUP_TABLE default");
    for i in 0..n_points {
        let s = snap.solid.get(i).copied().unwrap_or(0);
        let _ = writeln!(out, "{s}");
    }

    out
}

fn format_vtk_structured_points_3d(snap: &FieldSnapshot3D) -> String {
    let nx = snap.nx;
    let ny = snap.ny;
    let nz = snap.nz;
    let n_points = (nx as usize) * (ny as usize) * (nz as usize);
    let mut out = String::with_capacity(n_points * 48);

    let _ = writeln!(out, "# vtk DataFile Version 3.0");
    let _ = writeln!(out, "AK-Vortex FieldSnapshot3D step {}", snap.step);
    let _ = writeln!(out, "ASCII");
    let _ = writeln!(out, "DATASET STRUCTURED_POINTS");
    let _ = writeln!(out, "DIMENSIONS {nx} {ny} {nz}");
    let _ = writeln!(out, "ORIGIN 0 0 0");
    let _ = writeln!(out, "SPACING 1 1 1");
    let _ = writeln!(out, "POINT_DATA {n_points}");

    let _ = writeln!(out, "VECTORS velocity float");
    for i in 0..n_points {
        let u = snap.u.get(i).copied().unwrap_or(0.0);
        let v = snap.v.get(i).copied().unwrap_or(0.0);
        let w = snap.w.get(i).copied().unwrap_or(0.0);
        let _ = writeln!(out, "{u:.6e} {v:.6e} {w:.6e}");
    }

    write_vtk_scalar(&mut out, "speed", &snap.speed, n_points);
    write_vtk_scalar(&mut out, "pressure", &snap.pressure, n_points);

    let _ = writeln!(out, "SCALARS solid int 1");
    let _ = writeln!(out, "LOOKUP_TABLE default");
    for i in 0..n_points {
        let s = snap.solid.get(i).copied().unwrap_or(0);
        let _ = writeln!(out, "{s}");
    }

    out
}

fn format_surface_vtk_3d(surf: &SurfaceField3D) -> String {
    let n = surf.samples.len();
    let mut out = String::with_capacity(n * 80);
    let _ = writeln!(out, "# vtk DataFile Version 3.0");
    let _ = writeln!(out, "AK-Vortex SurfaceField3D step {}", surf.step);
    let _ = writeln!(out, "ASCII");
    let _ = writeln!(out, "DATASET POLYDATA");
    let _ = writeln!(out, "POINTS {n} float");
    for s in &surf.samples {
        let _ = writeln!(out, "{:.6e} {:.6e} {:.6e}", s.x, s.y, s.z);
    }
    let _ = writeln!(out, "VERTICES {n} {}", n * 2);
    for i in 0..n {
        let _ = writeln!(out, "1 {i}");
    }
    let _ = writeln!(out, "POINT_DATA {n}");
    let _ = writeln!(out, "VECTORS normal float");
    for s in &surf.samples {
        let _ = writeln!(out, "{:.6e} {:.6e} {:.6e}", s.nx, s.ny, s.nz);
    }
    let _ = writeln!(out, "SCALARS cp float 1");
    let _ = writeln!(out, "LOOKUP_TABLE default");
    for s in &surf.samples {
        let _ = writeln!(out, "{:.6e}", s.cp);
    }
    let _ = writeln!(out, "SCALARS pressure float 1");
    let _ = writeln!(out, "LOOKUP_TABLE default");
    for s in &surf.samples {
        let _ = writeln!(out, "{:.6e}", s.pressure);
    }
    out
}

fn write_snapshot_3d_bin(path: &Path, snap: &FieldSnapshot3D) -> Result<(), String> {
    use std::io::Write;
    let file =
        fs::File::create(path).map_err(|e| format!("failed to create {}: {e}", path.display()))?;
    let mut w = std::io::BufWriter::new(file);
    w.write_all(b"V3D1").map_err(|e| e.to_string())?;
    w.write_all(&snap.nx.to_le_bytes())
        .map_err(|e| e.to_string())?;
    w.write_all(&snap.ny.to_le_bytes())
        .map_err(|e| e.to_string())?;
    w.write_all(&snap.nz.to_le_bytes())
        .map_err(|e| e.to_string())?;
    w.write_all(&snap.step.to_le_bytes())
        .map_err(|e| e.to_string())?;
    for slice in [
        &snap.u,
        &snap.v,
        &snap.w,
        &snap.speed,
        &snap.rho,
        &snap.pressure,
    ] {
        for &val in slice {
            w.write_all(&val.to_le_bytes()).map_err(|e| e.to_string())?;
        }
    }
    w.write_all(&snap.solid).map_err(|e| e.to_string())?;
    w.flush().map_err(|e| e.to_string())?;
    Ok(())
}

fn write_f32_bin(path: &Path, data: &[f32]) -> Result<(), String> {
    use std::io::Write;
    let file =
        fs::File::create(path).map_err(|e| format!("failed to create {}: {e}", path.display()))?;
    let mut w = std::io::BufWriter::new(file);
    for &val in data {
        w.write_all(&val.to_le_bytes()).map_err(|e| e.to_string())?;
    }
    w.flush().map_err(|e| e.to_string())?;
    Ok(())
}

fn write_temperature_3d_bin(
    path: &Path,
    nx: u32,
    ny: u32,
    nz: u32,
    data: &[f32],
) -> Result<(), String> {
    use std::io::Write;
    let file =
        fs::File::create(path).map_err(|e| format!("failed to create {}: {e}", path.display()))?;
    let mut w = std::io::BufWriter::new(file);
    w.write_all(b"T3D1").map_err(|e| e.to_string())?;
    w.write_all(&nx.to_le_bytes()).map_err(|e| e.to_string())?;
    w.write_all(&ny.to_le_bytes()).map_err(|e| e.to_string())?;
    w.write_all(&nz.to_le_bytes()).map_err(|e| e.to_string())?;
    for &val in data {
        w.write_all(&val.to_le_bytes()).map_err(|e| e.to_string())?;
    }
    w.flush().map_err(|e| e.to_string())?;
    Ok(())
}

fn write_vtk_scalar(out: &mut String, name: &str, data: &[f32], n_points: usize) {
    let _ = writeln!(out, "SCALARS {name} float 1");
    let _ = writeln!(out, "LOOKUP_TABLE default");
    for i in 0..n_points {
        let val = data.get(i).copied().unwrap_or(0.0);
        let _ = writeln!(out, "{val:.6e}");
    }
}

fn write_parent_dir(path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("failed to create directory {}: {e}", parent.display()))?;
        }
    }
    Ok(())
}

fn cmd_init_case(preset: &str, out_path: &Path) -> Result<(), String> {
    let case = preset_case(preset)?;
    write_parent_dir(out_path)?;
    let json = serde_json::to_string_pretty(&case)
        .map_err(|e| format!("failed to serialize case: {e}"))?;
    fs::write(out_path, format!("{json}\n"))
        .map_err(|e| format!("failed to write {}: {e}", out_path.display()))?;
    println!("Wrote preset '{preset}' to {}", out_path.display());
    Ok(())
}

#[derive(Debug, Serialize)]
struct PlanEstimate {
    bytes_per_node: u64,
    fixed_overhead_bytes: u64,
    estimated_bytes: u64,
    estimated_human: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct BenchmarkEntry {
    case_id: String,
    metric: String,
    reference: f64,
    tolerance: f64,
    #[serde(default)]
    note: Option<String>,
}

#[derive(Debug, Deserialize)]
struct BenchmarkFile {
    schema_version: String,
    benchmarks: Vec<BenchmarkEntry>,
}

const BENCHMARKS_JSON: &str = include_str!("../../../benchmarks/matrix.json");

fn load_benchmarks() -> Vec<BenchmarkEntry> {
    serde_json::from_str::<BenchmarkFile>(BENCHMARKS_JSON)
        .map(|f| if f.schema_version == "1" { f.benchmarks } else { Vec::new() })
        .unwrap_or_default()
}

#[derive(Debug, Serialize)]
struct PlanReport {
    verdict: String,
    hint: String,
    plan_hash: String,
    case_id: String,
    analysis: String,
    backend_policy: String,
    solver: String,
    dimension: String,
    grid: [u32; 3],
    cells: u64,
    steps: u32,
    estimate: PlanEstimate,
    budget: BudgetSummary,
    available_ram_bytes: u64,
    largest_nx_same_shape: Option<u32>,
    suggested_grid: Option<[u32; 3]>,
    envelope: EnvelopeReport,
    benchmark: Option<BenchmarkEntry>,
}

fn plan_report(
    input: &Input,
    steps: u32,
    avg_from: u32,
    timeout_secs: Option<u64>,
    out_dir: Option<&Path>,
    budget: &RunBudget,
    system: &SystemResources,
    allow_outside_envelope: bool,
) -> (PlanReport, i32) {
    let kind = runner::solver_kind(input);
    let est = runner::estimate_for_input(input, kind, budget);
    let budget_summary = budget.summary(system.physical_cpus, system.available_ram_bytes);
    let validation = validate_input(input);
    let allow = allow_outside_envelope || input.allow_outside_envelope;
    let mut envelope = checks::resolve_envelope(&input.analysis, &input.case);
    envelope.override_used = allow && envelope.status == "outside_validated_envelope";
    let spec = checks::build_plan_spec(
        &input.case,
        &input.analysis,
        steps,
        avg_from,
        timeout_secs,
        out_dir,
        budget,
        allow,
    );
    let hash = checks::plan_hash(&spec).unwrap_or_default();
    let benchmark = load_benchmarks()
        .into_iter()
        .find(|b| b.case_id == input.case.id);
    let grid = [est.nx, est.ny, est.nz];
    let dimension = if est.dimension == 2 { "2d" } else { "3d" }.to_string();
    let base = PlanReport {
        verdict: "fits".to_string(),
        hint: String::new(),
        plan_hash: hash,
        case_id: input.case.id.clone(),
        analysis: input.analysis.clone(),
        backend_policy: budget.backend.label().to_string(),
        solver: est.backend.label().to_string(),
        dimension,
        grid,
        cells: est.cells,
        steps,
        estimate: PlanEstimate {
            bytes_per_node: est.bytes_per_node,
            fixed_overhead_bytes: est.fixed_overhead_bytes,
            estimated_bytes: est.estimated_bytes,
            estimated_human: format_bytes(est.estimated_bytes),
        },
        budget: budget_summary,
        available_ram_bytes: system.available_ram_bytes,
        largest_nx_same_shape: None,
        suggested_grid: None,
        envelope: envelope.clone(),
        benchmark,
    };
    if !validation.valid {
        let first = &validation.errors[0];
        let mut hint = format!("{}: {}", first.code, first.message);
        if let Some(h) = &first.hint {
            hint.push_str("; ");
            hint.push_str(h);
        }
        return (
            PlanReport {
                verdict: "unsupported".to_string(),
                hint,
                ..base
            },
            EXIT_INVALID_INPUT,
        );
    }
    if envelope.status == "outside_validated_envelope" && !allow {
        return (
            PlanReport {
                verdict: "outside_validated_envelope".to_string(),
                hint: format!(
                    "{}; to proceed, set allow_outside_envelope true in the job or pass --allow-outside-envelope, then re-run plan",
                    envelope.reason
                ),
                ..base
            },
            EXIT_RESOURCE,
        );
    }
    match runner::memory_check(&est, budget, system) {
        Ok(_) => (
            PlanReport {
                hint: format!(
                    "fits the budget; approve this exact plan with --approve {}",
                    base.plan_hash
                ),
                ..base
            },
            EXIT_OK,
        ),
        Err(err) => {
            let cap = budget.memory_cap(system.available_ram_bytes);
            let suggested = fit_grid_to_budget(&est, cap).map(|(x, y, z)| [x, y, z]);
            let largest = max_nx_with_shape(&est, cap);
            let mut hint = err.message().to_string();
            if let Some(h) = err.hint() {
                hint.push_str("; ");
                hint.push_str(h);
            }
            (
                PlanReport {
                    verdict: "over_budget".to_string(),
                    hint,
                    largest_nx_same_shape: largest,
                    suggested_grid: suggested,
                    ..base
                },
                EXIT_RESOURCE,
            )
        }
    }
}

fn cmd_plan(args: &PlanArgs) -> Result<i32, CliError> {
    let input = load_input(&args.input)?;
    let budget = runner::resolve_budget(&input, &args.budget)?;
    let system = probe_system();
    let steps = args.steps.or(input.steps).unwrap_or(1000);
    if steps == 0 || steps > 1_000_000 {
        return Err(CliError::invalid_with(
            "steps_out_of_range",
            format!("steps {steps} out of range [1, 1000000]"),
            Some("steps"),
            None,
        ));
    }
    let avg_from = args.avg_from.or(input.avg_from).unwrap_or(0);
    let timeout_secs = args.timeout_secs.or(input.timeout_secs);
    let (report, code) = plan_report(
        &input,
        steps,
        avg_from,
        timeout_secs,
        args.out_dir.as_deref(),
        &budget,
        &system,
        args.allow_outside_envelope,
    );
    if args.json {
        println!("{}", compact_json(&report)?);
    } else {
        println!("verdict: {}", report.verdict);
        println!("hint: {}", report.hint);
        println!("plan_hash: {}", report.plan_hash);
        println!(
            "case: {} ({}), solver {}, grid {}x{}x{}, cells {}",
            report.case_id,
            report.dimension,
            report.solver,
            report.grid[0],
            report.grid[1],
            report.grid[2],
            report.cells
        );
        println!(
            "estimate: {} ({} bytes/node + {} fixed)",
            report.estimate.estimated_human,
            report.estimate.bytes_per_node,
            format_bytes(report.estimate.fixed_overhead_bytes)
        );
        println!(
            "budget: cap {}, gpu_duty {:.2}, threads {}, backend {}",
            format_bytes(report.budget.max_memory_bytes),
            report.budget.gpu_duty,
            report.budget.effective_threads,
            report.backend_policy
        );
        println!(
            "envelope: {} ({}); benchmark: {}",
            report.envelope.status,
            report.envelope.reason,
            report
                .benchmark
                .as_ref()
                .map(|b| format!("{} ref {:.3} +/- {:.0}%", b.metric, b.reference, b.tolerance * 100.0))
                .unwrap_or_else(|| "none".to_string())
        );
    }
    Ok(code)
}

fn cmd_inspect(input_path: &Path, json: bool) -> Result<i32, CliError> {
    let input = load_input(input_path)?;
    let steps = input.steps.unwrap_or(1000);
    let report = inspect_input(&input, steps);
    if json {
        println!("{}", compact_json(&report)?);
    } else {
        println!("{}: {} ({})", report.kind, report.id, report.name);
        println!(
            "dimension {} grid {}x{}x{} cells {} backend {} analysis {} steps {}",
            report.dimension,
            report.grid[0],
            report.grid[1],
            report.grid[2],
            report.cells,
            report.backend,
            report.analysis,
            report.steps
        );
        println!(
            "geometry {} {:?} boundaries {} {:?} thermal {} trt {}",
            report.geometry_count,
            report.geometry_kinds,
            report.boundary_count,
            report.boundary_kinds,
            report.thermal,
            report.trt
        );
    }
    Ok(EXIT_OK)
}

fn cmd_validate_input(input_path: &Path, json: bool) -> Result<i32, CliError> {
    let input = load_input(input_path)?;
    let report = validate_input(&input);
    let code = if report.valid {
        EXIT_OK
    } else {
        EXIT_INVALID_INPUT
    };
    if json {
        println!("{}", compact_json(&report)?);
    } else {
        println!(
            "{}: {}",
            input.input_path.display(),
            if report.valid { "valid" } else { "invalid" }
        );
        for e in &report.errors {
            println!(
                "ERROR {}: {}{}",
                e.code,
                e.message,
                e.field
                    .as_ref()
                    .map(|f| format!(" (field {f})"))
                    .unwrap_or_default()
            );
            if let Some(h) = &e.hint {
                println!("  hint: {h}");
            }
        }
        for w in &report.warnings {
            println!("WARN {}: {}", w.code, w.message);
        }
    }
    Ok(code)
}

fn cmd_capabilities() -> Result<i32, CliError> {
    let payload = serde_json::json!({
        "schema_version": "1",
        "cli_version": env!("CARGO_PKG_VERSION"),
        "schemas": {
            "job": "schema/job-v1.schema.json",
            "result": "schema/result-v1.schema.json",
            "diagnostics": "schema/diagnostics-v1.json",
            "benchmarks": "benchmarks/matrix.json",
            "plots": "schema/plot-catalog-v1.json"
        },
        "commands": [
            "capabilities --json", "info --json", "inspect <input> --json",
            "validate <input> --json", "plan <input> --json",
            "run <input> --approve <plan_hash> --json", "status <run_id> --json",
            "verify <run_id> --json", "result <run_id> --json", "benchmark <run_id> --json",
            "batch <batch.json> --json", "clean --keep N --yes --json", "init-case <preset> <out.json>"
        ],
        "control_stdout_max_bytes": contract::CONTROL_STDOUT_MAX_BYTES,
        "exit_codes": {"0": "ok", "1": "error", "2": "invalid_input", "3": "diverged", "4": "refused", "5": "cancelled"},
        "analyses": ["lbm", "thermal", "compressible", "fsi_export"],
        "backends": ["auto", "cpu", "gpu", "low-power"],
        "envelope": {
            "lbm": "incompressible Mach <= 0.3",
            "thermal": "Mach <= 0.3",
            "compressible": "Mach 0.5 to 5.0",
            "fsi_export": "contract boundary only, not executable in this release"
        },
        "approval": {"required": true, "plan_hash_field": "plan_hash", "flag": "--approve", "outside_override_flag": "--allow-outside-envelope"},
        "artifacts": "runs/<run_id>/{job.json,result.json,manifest.json,history.jsonl,logs/solver.log,plots/}",
        "budget_defaults": {"gpu_duty": 0.6, "batch_target_ms": 30, "cpu_threads": "quarter of cores clamped 1..4", "max_memory_fraction": 0.6},
        "runtime_limits": {"resume_supported": false, "eta": "best effort or unknown", "steps_max": 1000000}
    });
    println!("{}", compact_json(&payload)?);
    Ok(EXIT_OK)
}

fn cmd_info(json: bool) -> Result<i32, CliError> {
    let system = probe_system();
    let budget = RunBudget::from_env()
        .map_err(|e| CliError::invalid_with("invalid_budget", e, None, None))?;
    let summary = budget.summary(system.physical_cpus, system.available_ram_bytes);
    let adapter = probe_adapter(budget.wants_low_power_adapter());
    let payload = serde_json::json!({
        "cli_version": env!("CARGO_PKG_VERSION"),
        "system": system,
        "adapter": adapter,
        "budget_default": summary,
    });
    if json {
        println!("{}", compact_json(&payload)?);
    } else {
        println!("vortex {}", env!("CARGO_PKG_VERSION"));
        println!(
            "ram: {} total, {} available",
            format_bytes(system.total_ram_bytes),
            format_bytes(system.available_ram_bytes)
        );
        println!(
            "cpus: {} logical, {} physical",
            system.logical_cpus,
            system
                .physical_cpus
                .map(|c| c.to_string())
                .unwrap_or_else(|| "unknown".to_string())
        );
        match &adapter {
            Some(a) => println!(
                "gpu: {} ({}, {}{})",
                a.name,
                a.backend,
                a.device_type,
                if a.low_power { ", low power" } else { "" }
            ),
            None => println!("gpu: no adapter found (CPU fallback)"),
        }
        println!(
            "budget: gpu_duty {:.2}, batch {} ms, threads {}, memory cap {} ({:.0}% of available), backend {}",
            summary.gpu_duty,
            summary.batch_target_ms,
            summary.effective_threads,
            format_bytes(summary.max_memory_bytes),
            summary.max_memory_fraction * 100.0,
            summary.backend.label()
        );
    }
    Ok(EXIT_OK)
}

fn read_result_file(path: &Path) -> Result<ResultDocument, CliError> {
    let raw = fs::read_to_string(path)
        .map_err(|e| CliError::Other(format!("failed to read {}: {e}", path.display())))?;
    serde_json::from_str(&raw)
        .map_err(|e| CliError::Other(format!("failed to parse {}: {e}", path.display())))
}

fn find_result(target: &str) -> Result<ResultDocument, CliError> {
    let p = Path::new(target);
    if p.is_file() {
        return read_result_file(p);
    }
    if p.is_dir() && p.join("result.json").exists() {
        return read_result_file(&p.join("result.json"));
    }
    for root in ["runs", "output"] {
        let candidate = Path::new(root).join(target).join("result.json");
        if candidate.exists() {
            return read_result_file(&candidate);
        }
    }
    // Match by job_id across recent run directories, bounded to 500 entries.
    let mut checked = 0usize;
    for root in ["runs", "output"] {
        let Ok(read_dir) = fs::read_dir(root) else {
            continue;
        };
        for entry in read_dir.flatten() {
            checked += 1;
            if checked > 500 {
                break;
            }
            let candidate = entry.path().join("result.json");
            if !candidate.exists() {
                continue;
            }
            if let Ok(doc) = read_result_file(&candidate) {
                if doc.summary.job_id == target {
                    return Ok(doc);
                }
            }
        }
    }
    Err(CliError::invalid_with(
        "result_not_found",
        format!("no result found for '{target}'"),
        Some("target"),
        Some("pass a run id, a run directory, or a path to result.json".to_string()),
    ))
}

fn cmd_result(target: &str, json: bool, full: bool) -> Result<i32, CliError> {
    let doc = find_result(target)?;
    if full {
        let text = serde_json::to_string_pretty(&doc)
            .map_err(|e| CliError::Other(format!("failed to serialize result: {e}")))?;
        println!("{text}");
        return Ok(EXIT_OK);
    }
    let view = doc.summary_view();
    if json {
        println!("{}", compact_json(&view)?);
    } else {
        println!("job: {} ({})", view.job_id, view.status);
        println!(
            "case: {} backend: {} exit: {}",
            view.case_id, view.backend, view.exit_code
        );
        println!(
            "steps: {} in {} ms ({:.1} steps/s) residual {:.4} cd {:.4} cl {:.4}",
            view.steps, view.elapsed_ms, view.steps_per_sec, view.residual, view.cd, view.cl
        );
        if let Some(rss) = view.peak_rss_bytes {
            println!("peak_rss: {}", format_bytes(rss));
        }
        println!("output: {} warnings: {}", view.output_dir, view.warnings);
    }
    Ok(EXIT_OK)
}

fn append_job_budget_args(cmd: &mut process::Command, budget: &JobBudget) {
    if let Some(backend) = &budget.backend {
        cmd.args(["--backend", backend]);
    }
    if let Some(duty) = budget.gpu_duty {
        cmd.args(["--gpu-duty", &duty.to_string()]);
    }
    if let Some(ms) = budget.batch_target_ms {
        cmd.args(["--batch-target-ms", &ms.to_string()]);
    }
    if let Some(threads) = budget.max_threads {
        cmd.args(["--threads", &threads.to_string()]);
    }
    if let Some(unthrottled) = budget.unthrottled {
        if unthrottled {
            cmd.arg("--unthrottled");
        }
    }
    if let Some(bytes) = budget.max_memory_bytes {
        cmd.args(["--max-mem", &bytes.to_string()]);
    }
    if let Some(fraction) = budget.max_memory_fraction {
        cmd.args(["--max-mem", &format!("{}%", (fraction * 100.0).round())]);
    }
}

fn budget_flags_from_job_budget(b: &JobBudget) -> BudgetFlags {
    BudgetFlags {
        backend: b.backend.as_deref().and_then(RunBackend::parse),
        gpu_duty: b.gpu_duty,
        batch_target_ms: b.batch_target_ms,
        threads: b.max_threads,
        unthrottled: b.unthrottled.unwrap_or(false),
        max_mem_bytes: b.max_memory_bytes,
        max_mem_fraction: b.max_memory_fraction,
    }
}

fn cmd_batch(
    manifest_path: &Path,
    json: bool,
    out_root: Option<PathBuf>,
    wait_lock: bool,
    force: bool,
) -> Result<i32, CliError> {
    let (manifest, job_paths) = load_batch(manifest_path)?;
    let out_root = out_root.unwrap_or_else(|| PathBuf::from("runs"));
    fs::create_dir_all(&out_root)
        .map_err(|e| CliError::Other(format!("failed to create {}: {e}", out_root.display())))?;
    let batch_id = new_run_id("batch");
    let events_path = out_root.join(format!("{batch_id}-events.jsonl"));
    let events_file = Arc::new(Mutex::new(
        fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&events_path)
            .map_err(|e| CliError::Other(format!("failed to create events file: {e}")))?,
    ));
    let emit_event = |event: &serde_json::Value| -> Result<(), CliError> {
        let line = compact_json(event)?;
        if let Ok(mut f) = events_file.lock() {
            let _ = writeln!(f, "{line}");
            let _ = f.flush();
        }
        if !json {
            println!("{line}");
        }
        Ok(())
    };
    let exe = std::env::current_exe()
        .map_err(|e| CliError::Other(format!("failed to locate vortex binary: {e}")))?;
    emit_event(
        &serde_json::json!({"type": "batch_started", "batch_id": batch_id, "jobs": job_paths.len()}),
    )?;

    let mut results: Vec<serde_json::Value> = Vec::new();
    let mut ok_count = 0usize;
    let mut failed_count = 0usize;
    let mut skipped_count = 0usize;
    let mut first_failure_code = 0i32;
    let approvals: std::collections::HashSet<String> = manifest.approvals.iter().cloned().collect();
    for (index, job_path) in job_paths.iter().enumerate() {
        let stem = job_path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| format!("job{index}"));
        let batch_suffix = batch_id.trim_start_matches("batch-");
        let job_run_id = format!("{}-{}-{}", safe_case_token(&stem), batch_suffix, index);
        let job_out = out_root.join(&job_run_id);
        let input = load_input(job_path)?;
        let batch_flags = manifest
            .budget
            .as_ref()
            .map(budget_flags_from_job_budget)
            .unwrap_or_default();
        let budget = runner::resolve_budget(&input, &batch_flags)?;
        let steps = input.steps.unwrap_or(1000);
        let avg_from = input.avg_from.unwrap_or(0);
        let allow_outside = input.allow_outside_envelope;
        let spec = checks::build_plan_spec(
            &input.case,
            &input.analysis,
            steps,
            avg_from,
            input.timeout_secs,
            Some(&job_out),
            &budget,
            allow_outside,
        );
        let hash = checks::plan_hash(&spec)?;
        if !approvals.contains(&hash) {
            skipped_count += 1;
            if first_failure_code == 0 {
                first_failure_code = EXIT_RESOURCE;
            }
            let event = serde_json::json!({
                "type": "job_skipped",
                "batch_id": batch_id,
                "index": index,
                "job": job_path.display().to_string(),
                "reason": "approval_required",
                "plan_hash": hash,
                "hint": "review vortex plan for this job and add its plan_hash to batch.approvals",
            });
            emit_event(&event)?;
            results.push(event);
            continue;
        }
        emit_event(&serde_json::json!({
            "type": "job_started",
            "batch_id": batch_id,
            "index": index,
            "job": job_path.display().to_string(),
            "approved": true,
            "plan_hash": hash,
        }))?;
        let mut cmd = process::Command::new(&exe);
        cmd.arg("run").arg(job_path).arg("--json");
        cmd.args(["--out", &job_out.to_string_lossy()]);
        cmd.args(["--run-id", &job_run_id]);
        cmd.args(["--approve", &hash]);
        if wait_lock {
            cmd.arg("--wait");
        }
        if force {
            cmd.arg("--force");
        }
        if let Some(budget) = &manifest.budget {
            append_job_budget_args(&mut cmd, budget);
        }
        let output = cmd
            .output()
            .map_err(|e| CliError::Other(format!("failed to run job {index}: {e}")))?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        let exit_code = output.status.code().unwrap_or(EXIT_ERROR);
        let result_path = job_out.join("result.json");
        let parsed = if result_path.exists() {
            read_result_file(&result_path).ok()
        } else {
            None
        };
        let (job_id, status, error_code, verification_verdict) = match &parsed {
            Some(doc) => (
                doc.summary.job_id.clone(),
                doc.execution_outcome.clone(),
                None,
                doc.verification.verdict.clone(),
            ),
            None => {
                let err_payload =
                    serde_json::from_str::<contract::ErrorPayload>(stdout.trim()).ok();
                let code = err_payload
                    .as_ref()
                    .map(|p| p.error.code.clone())
                    .unwrap_or_else(|| "error".to_string());
                (
                    job_run_id.clone(),
                    "error".to_string(),
                    Some(code),
                    "indeterminate".to_string(),
                )
            }
        };
        if exit_code == 0 {
            ok_count += 1;
        } else {
            failed_count += 1;
            if first_failure_code == 0 {
                first_failure_code = exit_code;
            }
        }
        let event = serde_json::json!({
            "type": "job_finished",
            "batch_id": batch_id,
            "index": index,
            "job_id": job_id,
            "status": status,
            "verification_verdict": verification_verdict,
            "exit_code": exit_code,
            "error": error_code,
            "approved": true,
        });
        emit_event(&event)?;
        results.push(event);
    }
    let exit_code = if failed_count == 0 && skipped_count == 0 {
        EXIT_OK
    } else {
        first_failure_code
    };
    let summary = serde_json::json!({
        "type": "batch_summary",
        "batch_id": batch_id,
        "jobs": results.len(),
        "ok": ok_count,
        "failed": failed_count,
        "skipped": skipped_count,
        "skipped_indices": results.iter().filter(|r| r["type"] == "job_skipped").filter_map(|r| r["index"].as_u64()).collect::<Vec<_>>(),
        "exit_code": exit_code,
        "events_file": events_path.display().to_string(),
    });
    emit_event(&summary)?;
    if json {
        println!("{}", compact_json(&summary)?);
    }
    Ok(exit_code)
}

fn cmd_clean(dir: Option<PathBuf>, keep: usize, yes: bool, json: bool) -> Result<i32, CliError> {
    let root = dir.unwrap_or_else(|| PathBuf::from("runs"));
    if !root.exists() {
        return Err(CliError::invalid_with(
            "missing_dir",
            format!("{} does not exist", root.display()),
            Some("dir"),
            Some("pass --dir to point at the runs directory".to_string()),
        ));
    }
    let mut runs: Vec<(PathBuf, std::time::SystemTime)> = Vec::new();
    for entry in fs::read_dir(&root)
        .map_err(|e| CliError::Other(format!("failed to read {}: {e}", root.display())))?
        .flatten()
    {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let is_run = path.join("manifest.json").exists()
            || path.join("result.json").exists()
            || path.join("job.json").exists();
        if !is_run {
            continue;
        }
        let modified = entry
            .metadata()
            .and_then(|m| m.modified())
            .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
        runs.push((path, modified));
    }
    runs.sort_by(|a, b| b.1.cmp(&a.1));
    let mut removed: Vec<String> = Vec::new();
    let mut skipped: Vec<String> = Vec::new();
    for (idx, (path, _)) in runs.iter().enumerate() {
        if idx < keep {
            continue;
        }
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let manifest_path = path.join("manifest.json");
        if let Ok(text) = fs::read_to_string(&manifest_path) {
            if let Ok(m) = serde_json::from_str::<Manifest>(&text) {
                if m.status == "running" && m.pid != process::id() && process_alive(m.pid) {
                    skipped.push(format!("{name} (live PID {})", m.pid));
                    continue;
                }
            }
        }
        if yes {
            fs::remove_dir_all(path).map_err(|e| {
                CliError::Other(format!("failed to remove {}: {e}", path.display()))
            })?;
            removed.push(name);
        } else {
            removed.push(name);
        }
    }
    let removed = removed.into_iter().take(50).collect::<Vec<_>>();
    let report = serde_json::json!({
        "dir": root.display().to_string(),
        "dry_run": !yes,
        "keep": keep,
        "candidates": removed,
        "skipped_live": skipped,
    });
    if json {
        println!("{}", compact_json(&report)?);
    } else {
        println!(
            "{} {} candidates from {} (keep {})",
            if yes { "Removed" } else { "Would remove" },
            removed.len(),
            root.display(),
            keep
        );
        for name in &removed {
            println!("  {name}");
        }
        for name in &skipped {
            println!("  skipped live: {name}");
        }
        if !yes {
            println!("dry run only; pass --yes to delete");
        }
    }
    Ok(EXIT_OK)
}

fn cmd_validate() -> Result<(), String> {
    println!("| Benchmark | Grid | Steps | Max Speed | Cd | Status |");
    println!("| :--- | :--- | ---: | ---: | ---: | :--- |");

    // 1. 2D Cavity Re=100 smoke verification (matches vortex-lbm unit test)
    let mut cavity = CaseDocument::cavity_re400();
    cavity.grid.nx = 64;
    cavity.grid.ny = 64;
    cavity.fluid.reynolds = 100.0;
    let mut cav_solver = CpuLbmSolver::new(LbmConfig::from_case(&cavity));
    let cav_tel = cav_solver.step(300);
    let cav_snap = cav_solver.snapshot();
    let nx = cav_snap.nx as usize;
    let ny = cav_snap.ny as usize;
    let upper_u = cav_snap.u[(ny - 3) * nx + nx / 2];
    let lower_u = cav_snap.u[(ny / 3) * nx + nx / 2];
    let cav_ok = !cav_tel.diverged && upper_u > 0.0 && lower_u < 0.0;
    println!(
        "| 2D Cavity (Re=100) | 64x64 | {} | {:.4} | n/a | {} |",
        cav_tel.step,
        cav_tel.max_speed,
        if cav_ok { "PASS" } else { "FAIL" }
    );

    // 2. 2D Cylinder Re=100 smoke verification
    let mut cyl = CaseDocument::cylinder_re100();
    cyl.grid.nx = 128;
    cyl.grid.ny = 64;
    let mut cyl_solver = CpuLbmSolver::new(LbmConfig::from_case(&cyl));
    let cyl_tel = cyl_solver.step(150);
    let cyl_ok = !cyl_tel.diverged && cyl_tel.max_speed > 0.01 && cyl_tel.cd > 0.0;
    println!(
        "| 2D Cylinder (Re=100) | 128x64 | {} | {:.4} | {:.4} | {} |",
        cyl_tel.step,
        cyl_tel.max_speed,
        cyl_tel.cd,
        if cyl_ok { "PASS" } else { "FAIL" }
    );

    // 3. 3D Cavity Re=100 smoke verification
    let mut cav3d = CaseDocument::cavity_3d_re100();
    cav3d.grid.nx = 20;
    cav3d.grid.ny = 20;
    cav3d.grid.nz = 20;
    let mut cav3d_solver = CpuLbmSolver3D::new(LbmConfig3D::from_case(&cav3d));
    let cav3d_tel = cav3d_solver.step(100);
    let cav3d_snap = cav3d_solver.snapshot_3d();
    let nx3 = cav3d_snap.nx as usize;
    let ny3 = cav3d_snap.ny as usize;
    let nz3 = cav3d_snap.nz as usize;
    let upper_u3 = cav3d_snap.u[((nz3 / 2) * ny3 + (ny3 - 2)) * nx3 + (nx3 / 2)];
    let cav3d_ok = !cav3d_tel.diverged && upper_u3 > 0.0;
    println!(
        "| 3D Cavity (Re=100) | 20x20x20 | {} | {:.4} | n/a | {} |",
        cav3d_tel.step,
        cav3d_tel.max_speed,
        if cav3d_ok { "PASS" } else { "FAIL" }
    );

    if cav_ok && cyl_ok && cav3d_ok {
        Ok(())
    } else {
        Err("one or more validation smoke benchmarks failed".to_string())
    }
}

#[derive(Debug, Serialize)]
struct VvBenchmarkResult {
    name: String,
    grid: String,
    backend: String,
    steps: u64,
    metric_name: String,
    measured: f32,
    reference: f32,
    passed: bool,
    elapsed_ms: u128,
}

fn run_engine_3d_steps(
    case: &CaseDocument,
    steps: u32,
    prefer_gpu: bool,
) -> (LbmEngine3D, SolverTelemetry) {
    let mut engine = LbmEngine3D::from_case(case, prefer_gpu);
    let chunk = 250u32;
    let mut rem = steps;
    let mut tel = SolverTelemetry::default();
    while rem > 0 {
        let batch = rem.min(chunk);
        tel = engine.step(batch);
        rem -= batch;
        if tel.diverged {
            break;
        }
    }
    (engine, tel)
}

fn cmd_vv_3d(prefer_gpu: bool, out_dir: &Path) -> Result<(), String> {
    fs::create_dir_all(out_dir)
        .map_err(|e| format!("failed to create {}: {e}", out_dir.display()))?;

    let mut results = Vec::new();
    println!("| 3D Benchmark | Grid | Backend | Steps | Metric | Measured | Reference | Status |");
    println!("| :--- | :--- | :--- | ---: | :--- | ---: | ---: | :--- |");

    // 1. 3D Cubic Cavity (Re=100)
    {
        let t0 = Instant::now();
        let case = CaseDocument::cavity_3d_re100();
        let (engine, tel) = run_engine_3d_steps(&case, 800, prefer_gpu);
        let snap = engine.snapshot_3d();
        let nx = snap.nx as usize;
        let ny = snap.ny as usize;
        let nz = snap.nz as usize;
        let upper_u = snap.u[((nz / 2) * ny + (ny - 2)) * nx + (nx / 2)];
        let lower_u = snap.u[((nz / 2) * ny + (ny / 3)) * nx + (nx / 2)];
        let ok = !tel.diverged && upper_u > 0.0 && lower_u < 0.0;
        let rec = VvBenchmarkResult {
            name: "3D Cubic Cavity (Re=100)".to_string(),
            grid: format!("{}x{}x{}", case.grid.nx, case.grid.ny, case.grid.nz),
            backend: engine.backend_label().to_string(),
            steps: tel.step,
            metric_name: "Upper/Lower u sign".to_string(),
            measured: upper_u,
            reference: case.fluid.u_inflow as f32,
            passed: ok,
            elapsed_ms: t0.elapsed().as_millis(),
        };
        println!(
            "| {} | {} | {} | {} | {} | {:.4} | {:.4} | {} |",
            rec.name,
            rec.grid,
            rec.backend,
            rec.steps,
            rec.metric_name,
            rec.measured,
            rec.reference,
            if rec.passed { "PASS" } else { "FAIL" }
        );
        results.push(rec);
    }

    // 2. 3D Sphere Analytic (Re=100)
    {
        let t0 = Instant::now();
        let case = CaseDocument::sphere_3d_re100();
        let (engine, tel) = run_engine_3d_steps(&case, 800, prefer_gpu);
        let snap = engine.snapshot_3d();
        let cfg = LbmConfig3D::from_case(&case);
        let cell_area = (case.grid.ly / case.grid.ny as f64) * (case.grid.lz / case.grid.nz as f64);
        let surf = extract_surface_3d(
            &snap,
            case.grid.lx,
            case.grid.ly,
            case.grid.lz,
            cfg.u_inflow,
            (cfg.ref_area as f64 * cell_area) as f32,
        );
        let ok = !tel.diverged && surf.cd > 0.3 && surf.cd < 3.0;
        let rec = VvBenchmarkResult {
            name: "3D Sphere Analytic (Re=100)".to_string(),
            grid: format!("{}x{}x{}", case.grid.nx, case.grid.ny, case.grid.nz),
            backend: engine.backend_label().to_string(),
            steps: tel.step,
            metric_name: "Cd".to_string(),
            measured: surf.cd,
            reference: 1.09,
            passed: ok,
            elapsed_ms: t0.elapsed().as_millis(),
        };
        println!(
            "| {} | {} | {} | {} | {} | {:.4} | {:.4} | {} |",
            rec.name,
            rec.grid,
            rec.backend,
            rec.steps,
            rec.metric_name,
            rec.measured,
            rec.reference,
            if rec.passed { "PASS" } else { "FAIL" }
        );
        results.push(rec);
    }

    // 3. 3D Sphere STL (Re=100)
    {
        let t0 = Instant::now();
        let raw = fs::read_to_string("cases/3d_sphere_stl_re100.json")
            .map_err(|e| format!("failed to read cases/3d_sphere_stl_re100.json: {e}"))?;
        let case: CaseDocument = serde_json::from_str(&raw)
            .map_err(|e| format!("failed to parse cases/3d_sphere_stl_re100.json: {e}"))?;
        let (engine, tel) = run_engine_3d_steps(&case, 600, prefer_gpu);
        let snap = engine.snapshot_3d();
        let cfg = LbmConfig3D::from_case(&case);
        let cell_area = (case.grid.ly / case.grid.ny as f64) * (case.grid.lz / case.grid.nz as f64);
        let surf = extract_surface_3d(
            &snap,
            case.grid.lx,
            case.grid.ly,
            case.grid.lz,
            cfg.u_inflow,
            (cfg.ref_area as f64 * cell_area) as f32,
        );
        let solid_cnt = snap.solid.iter().filter(|&&s| s != 0).count();
        let ok = !tel.diverged && solid_cnt > 100 && surf.cd > 0.3 && surf.cd < 3.0;
        let rec = VvBenchmarkResult {
            name: "3D Sphere STL (Re=100)".to_string(),
            grid: format!("{}x{}x{}", case.grid.nx, case.grid.ny, case.grid.nz),
            backend: engine.backend_label().to_string(),
            steps: tel.step,
            metric_name: "Cd".to_string(),
            measured: surf.cd,
            reference: 1.09,
            passed: ok,
            elapsed_ms: t0.elapsed().as_millis(),
        };
        println!(
            "| {} | {} | {} | {} | {} | {:.4} | {:.4} | {} |",
            rec.name,
            rec.grid,
            rec.backend,
            rec.steps,
            rec.metric_name,
            rec.measured,
            rec.reference,
            if rec.passed { "PASS" } else { "FAIL" }
        );
        results.push(rec);
    }

    // 4. 3D Ahmed Body 25 deg (STL)
    {
        let t0 = Instant::now();
        let raw = fs::read_to_string("cases/3d_ahmed_25deg.json")
            .map_err(|e| format!("failed to read cases/3d_ahmed_25deg.json: {e}"))?;
        let case: CaseDocument = serde_json::from_str(&raw)
            .map_err(|e| format!("failed to parse cases/3d_ahmed_25deg.json: {e}"))?;
        let (engine, tel) = run_engine_3d_steps(&case, 600, prefer_gpu);
        let snap = engine.snapshot_3d();
        let cfg = LbmConfig3D::from_case(&case);
        let cell_area = (case.grid.ly / case.grid.ny as f64) * (case.grid.lz / case.grid.nz as f64);
        let surf = extract_surface_3d(
            &snap,
            case.grid.lx,
            case.grid.ly,
            case.grid.lz,
            cfg.u_inflow,
            (cfg.ref_area as f64 * cell_area) as f32,
        );
        let solid_cnt = snap.solid.iter().filter(|&&s| s != 0).count();
        let nx = snap.nx as usize;
        let ny = snap.ny as usize;
        let nz = snap.nz as usize;
        let wake_idx = ((nz / 2) * ny + (ny / 6)) * nx + ((nx * 2) / 3);
        let u_wake = snap.u[wake_idx];
        let ok = !tel.diverged && solid_cnt > 200 && surf.cd > 0.1 && u_wake < cfg.u_inflow;
        let rec = VvBenchmarkResult {
            name: "3D Ahmed Body 25 deg (STL)".to_string(),
            grid: format!("{}x{}x{}", case.grid.nx, case.grid.ny, case.grid.nz),
            backend: engine.backend_label().to_string(),
            steps: tel.step,
            metric_name: "Cd".to_string(),
            measured: surf.cd,
            reference: 0.285,
            passed: ok,
            elapsed_ms: t0.elapsed().as_millis(),
        };
        println!(
            "| {} | {} | {} | {} | {} | {:.4} | {:.4} | {} |",
            rec.name,
            rec.grid,
            rec.backend,
            rec.steps,
            rec.metric_name,
            rec.measured,
            rec.reference,
            if rec.passed { "PASS" } else { "FAIL" }
        );
        results.push(rec);
    }

    let out_json = serde_json::to_string_pretty(&results)
        .map_err(|e| format!("failed to serialize vv_results_3d.json: {e}"))?;
    fs::write(out_dir.join("vv_results_3d.json"), format!("{out_json}\n"))
        .map_err(|e| format!("failed to write vv_results_3d.json: {e}"))?;

    if results.iter().all(|r| r.passed) {
        Ok(())
    } else {
        Err("one or more 3D V&V benchmarks failed".to_string())
    }
}

#[derive(Debug, Serialize)]
struct SodProfile {
    nx: u32,
    time: f64,
    steps: u64,
    x: Vec<f32>,
    rho: Vec<f32>,
    u: Vec<f32>,
    p: Vec<f32>,
}

fn cmd_sod_tube(out_dir: &Path) -> Result<(), String> {
    fs::create_dir_all(out_dir)
        .map_err(|e| format!("failed to create {}: {e}", out_dir.display()))?;
    let nx = 128u32;
    let ny = 4u32;
    let nz = 4u32;
    let cfg = CompressibleConfig3D {
        nx,
        ny,
        nz,
        lx: 1.0,
        ly: 0.1,
        lz: 0.1,
        mach: 1.0,
        gamma: 1.4,
        cfl: 0.4,
        bc: CompressibleBc::ShockTube,
        solid_mask: vec![0; (nx * ny * nz) as usize],
        ref_area_phys: 0.01,
    };
    let mut solver = CompressibleSolver3D::new(cfg);
    solver.init_sod_shock_tube();
    while solver.time < 0.20 && !solver.diverged {
        let dt = solver.compute_dt().min((0.20 - solver.time) as f32 + 1e-6);
        solver.step_dt(dt);
    }
    if solver.diverged {
        return Err("sod shock tube diverged".to_string());
    }
    let snap = solver.snapshot_3d();
    let y_mid = (ny / 2) as usize;
    let z_mid = (nz / 2) as usize;
    let mut x_vec = Vec::with_capacity(nx as usize);
    let mut rho_vec = Vec::with_capacity(nx as usize);
    let mut u_vec = Vec::with_capacity(nx as usize);
    let mut p_vec = Vec::with_capacity(nx as usize);
    for xi in 0..nx as usize {
        let idx = (z_mid * ny as usize + y_mid) * nx as usize + xi;
        x_vec.push((xi as f32 + 0.5) / nx as f32);
        rho_vec.push(snap.rho[idx]);
        u_vec.push(snap.u[idx]);
        p_vec.push(snap.pressure[idx]);
    }
    let profile = SodProfile {
        nx,
        time: solver.time,
        steps: solver.step,
        x: x_vec,
        rho: rho_vec,
        u: u_vec,
        p: p_vec,
    };
    let json = serde_json::to_string_pretty(&profile)
        .map_err(|e| format!("failed to serialize sod_profile.json: {e}"))?;
    fs::write(out_dir.join("sod_profile.json"), format!("{json}\n"))
        .map_err(|e| format!("failed to write sod_profile.json: {e}"))?;
    println!(
        "Completed Sod shock tube (nx={}, steps={}, t={:.4}) -> {}",
        nx,
        solver.step,
        solver.time,
        out_dir.display()
    );
    Ok(())
}

fn list_run_artifacts(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    for name in ["result.json", "job.json", "manifest.json", "history.jsonl", "logs/solver.log"] {
        if dir.join(name).exists() {
            out.push(name.to_string());
        }
    }
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if matches!(name.as_str(), "result.json" | "job.json" | "manifest.json" | "history.jsonl" | "logs") {
                continue;
            }
            if entry.path().is_file() && out.len() < 24 {
                out.push(name);
            }
        }
    }
    out
}

fn find_run_dir(target: &str) -> Result<PathBuf, CliError> {
    let p = Path::new(target);
    if p.is_dir() && (p.join("result.json").exists() || p.join("manifest.json").exists()) {
        return Ok(p.to_path_buf());
    }
    if p.is_file() && p.file_name().and_then(|n| n.to_str()) == Some("result.json") {
        if let Some(parent) = p.parent() {
            return Ok(parent.to_path_buf());
        }
    }
    for root in ["runs", "output"] {
        let candidate = Path::new(root).join(target);
        if candidate.is_dir()
            && (candidate.join("result.json").exists() || candidate.join("manifest.json").exists())
        {
            return Ok(candidate);
        }
    }
    let mut checked = 0usize;
    for root in ["runs", "output"] {
        let Ok(read_dir) = fs::read_dir(root) else {
            continue;
        };
        for entry in read_dir.flatten() {
            checked += 1;
            if checked > 500 {
                break;
            }
            let dir = entry.path();
            if !dir.is_dir() {
                continue;
            }
            for name in ["manifest.json", "result.json"] {
                let path = dir.join(name);
                if let Ok(text) = fs::read_to_string(&path) {
                    if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
                        if v.get("job_id").and_then(|x| x.as_str()) == Some(target) {
                            return Ok(dir);
                        }
                    }
                }
            }
        }
    }
    Err(CliError::invalid_with(
        "result_not_found",
        format!("no run found for '{target}'"),
        Some("target"),
        Some("pass a run id, a run directory, or a path to result.json".to_string()),
    ))
}

fn latest_progress_step(log_path: &Path) -> Option<u64> {
    let text = fs::read_to_string(log_path).ok()?;
    let mut last = None;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("progress step=") {
            if let Ok(step) = rest.split_whitespace().next()?.parse::<u64>() {
                last = Some(step);
            }
        }
    }
    last
}

fn cmd_status(target: &str, json: bool, verify: bool) -> Result<i32, CliError> {
    let dir = find_run_dir(target)?;
    let result_path = dir.join("result.json");
    let manifest_path = dir.join("manifest.json");
    let phase;
    let mut steps_completed = 0u64;
    let mut steps_requested = 0u64;
    let mut latest_residual: Option<f32> = None;
    let mut warnings_count = 0usize;
    let mut verification_verdict = "indeterminate".to_string();
    let mut diagnostics: Vec<serde_json::Value> = Vec::new();
    let mut actions: Vec<String> = Vec::new();
    let mut artifacts = list_run_artifacts(&dir);
    let mut eta: Option<f64> = None;
    let mut approved = false;
    let mut plan_hash_value: Option<String> = None;
    let mut case_id = String::new();
    let mut run_id = target.to_string();
    if result_path.exists() {
        let doc = read_result_file(&result_path)?;
        run_id = doc.summary.job_id.clone();
        case_id = doc.summary.case_id.clone();
        steps_completed = doc.summary.steps_completed;
        steps_requested = u64::from(doc.summary.steps_requested);
        latest_residual = Some(doc.summary.residual);
        warnings_count = doc.warnings.len();
        verification_verdict = doc.verification.verdict.clone();
        phase = if doc.execution_outcome.is_empty() {
            match doc.summary.status.as_str() {
                "ok" => "completed".to_string(),
                other => other.to_string(),
            }
        } else {
            doc.execution_outcome.clone()
        };
        for d in doc.diagnostics.iter().take(4) {
            diagnostics.push(serde_json::json!({"code": d.code, "severity": d.severity, "message": d.message}));
        }
        for d in &doc.diagnostics {
            for a in &d.suggested_actions {
                if actions.len() < 5 {
                    actions.push(a.action.clone());
                }
            }
        }
        if let Some(p) = &doc.provenance {
            approved = p.approval.is_some();
            plan_hash_value = p.approval.as_ref().map(|a| a.plan_hash.clone());
        }
        if !doc.outputs.is_empty() {
            let mut all = artifacts.clone();
            for o in &doc.outputs {
                if !all.contains(o) {
                    all.push(o.clone());
                }
            }
            artifacts = all.into_iter().take(24).collect();
        }
    } else if manifest_path.exists() {
        let raw = fs::read_to_string(&manifest_path)
            .map_err(|e| CliError::Other(format!("failed to read manifest: {e}")))?;
        let m: Manifest = serde_json::from_str(&raw)
            .map_err(|e| CliError::Other(format!("failed to parse manifest: {e}")))?;
        run_id = m.job_id.clone();
        case_id = m.case_id.clone();
        let alive = m.status == "running" && process_alive(m.pid);
        phase = if alive {
            "running".to_string()
        } else if m.status == "running" {
            "stale".to_string()
        } else {
            m.status.clone()
        };
        steps_completed = latest_progress_step(&dir.join("logs/solver.log")).unwrap_or(0);
        let history = checks::parse_history_file(&dir.join("history.jsonl"));
        latest_residual = history.last().map(|h| h.residual);
        steps_requested = history.last().map(|_| 0).unwrap_or(0);
        if phase == "stale" {
            diagnostics.push(serde_json::json!({"code": "run_interrupted", "severity": "warning", "message": "manifest says running but PID is not alive"}));
            actions.push("start a new approved run; resume from snapshot is unsupported".to_string());
        }
    } else {
        return Err(CliError::invalid_with(
            "result_not_found",
            format!("no manifest or result in {}", dir.display()),
            Some("target"),
            None,
        ));
    }
    let payload = serde_json::json!({
        "run_id": run_id,
        "case_id": case_id,
        "phase": phase,
        "steps_completed": steps_completed,
        "steps_requested": steps_requested,
        "latest_residual": latest_residual,
        "warnings_count": warnings_count,
        "verification_verdict": verification_verdict,
        "diagnostics": diagnostics,
        "suggested_actions": actions,
        "artifacts": artifacts,
        "eta": if eta.is_some() { serde_json::json!(eta) } else { serde_json::json!("unknown") },
        "approved": approved,
        "plan_hash": plan_hash_value,
        "query": if verify { "verify" } else { "status" },
    });
    if json {
        println!("{}", compact_json(&payload)?);
    } else {
        println!("job: {} phase: {}", run_id, phase);
        println!(
            "steps: {} / {} residual: {:?} warnings: {}",
            steps_completed, steps_requested, latest_residual, warnings_count
        );
        println!("verification: {}", verification_verdict);
        for d in &diagnostics {
            if let Some(code) = d.get("code").and_then(|v| v.as_str()) {
                println!("diagnostic: {code}");
            }
        }
        for a in &actions {
            println!("next: {a}");
        }
        println!("artifacts: {}", artifacts.join(", "));
    }
    Ok(EXIT_OK)
}

fn cmd_benchmark(target: &str, json: bool) -> Result<i32, CliError> {
    let doc = find_result(target)?;
    let entry = load_benchmarks()
        .into_iter()
        .find(|b| b.case_id == doc.summary.case_id);
    let Some(entry) = entry else {
        let payload = serde_json::json!({
            "found": false,
            "case_id": doc.summary.case_id,
            "hint": "no published benchmark entry for this case id in benchmarks/matrix.json",
        });
        if json {
            println!("{}", compact_json(&payload)?);
        } else {
            println!("no benchmark entry for case {}", doc.summary.case_id);
        }
        return Ok(EXIT_OK);
    };
    let measured = match entry.metric.as_str() {
        "cd" => Some(doc.summary.cd as f64),
        "cl" => Some(doc.summary.cl as f64),
        "residual" => Some(doc.summary.residual as f64),
        "max_speed" => Some(doc.summary.max_speed as f64),
        _ => None,
    };
    let Some(measured) = measured else {
        return Err(CliError::invalid(
            "unsupported benchmark metric in benchmarks/matrix.json",
        ));
    };
    let error = if entry.reference.abs() > 1e-12 {
        (measured - entry.reference).abs() / entry.reference.abs()
    } else {
        (measured - entry.reference).abs()
    };
    let passed = error <= entry.tolerance;
    let payload = serde_json::json!({
        "found": true,
        "case_id": doc.summary.case_id,
        "metric": entry.metric,
        "reference": entry.reference,
        "measured": measured,
        "error": error,
        "tolerance": entry.tolerance,
        "passed": passed,
        "note": entry.note,
        "verification_verdict": doc.verification.verdict,
        "run_id": doc.summary.job_id,
    });
    if json {
        println!("{}", compact_json(&payload)?);
    } else {
        println!(
            "{} {}: measured {:.4}, reference {:.4}, error {:.1}% (tolerance {:.0}%) -> {}",
            payload["case_id"], entry.metric, measured, entry.reference, error * 100.0, entry.tolerance * 100.0,
            if passed { "PASS" } else { "FAIL" }
        );
    }
    Ok(EXIT_OK)
}

fn emit_error(err: &CliError, json_mode: bool) {
    if json_mode {
        match compact_json(&err.to_payload()) {
            Ok(text) => println!("{text}"),
            Err(_) => println!(
                "{{\"error\":{{\"code\":\"{}\",\"message\":\"error\",\"exit_code\":{}}}}}",
                err.code(),
                err.exit_code()
            ),
        }
    } else {
        eprintln!("Error [{}]: {}", err.code(), err.message());
        if let Some(hint) = err.hint() {
            eprintln!("Hint: {hint}");
        }
    }
}

fn dispatch(cmd: Command) -> Result<i32, CliError> {
    match cmd {
        Command::Help => {
            print_help();
            Ok(EXIT_OK)
        }
        Command::Validate {
            input: Some(path),
            json,
        } => cmd_validate_input(&path, json),
        Command::Validate { input: None, .. } => {
            cmd_validate().map_err(CliError::from).map(|_| EXIT_OK)
        }
        Command::Vv3D {
            prefer_gpu,
            out_dir,
        } => cmd_vv_3d(prefer_gpu, &out_dir)
            .map_err(CliError::from)
            .map(|_| EXIT_OK),
        Command::SodTube { out_dir } => cmd_sod_tube(&out_dir)
            .map_err(CliError::from)
            .map(|_| EXIT_OK),
        Command::InitCase { preset, out_path } => cmd_init_case(&preset, &out_path)
            .map_err(CliError::from)
            .map(|_| EXIT_OK),
        Command::Run(args) => runner::run(&args),
        Command::Thermal {
            case_path,
            steps,
            prefer_gpu,
            out_dir,
            approve,
            allow_outside_envelope,
        } => {
            let mut args = RunArgs::new(case_path);
            args.steps = Some(steps);
            args.out_dir = out_dir;
            args.budget.backend = if prefer_gpu {
                None
            } else {
                Some(RunBackend::Cpu)
            };
            args.analysis_override = Some("thermal".to_string());
            args.approve = approve;
            args.allow_outside_envelope = allow_outside_envelope;
            runner::run(&args)
        }
        Command::Info { json } => cmd_info(json),
        Command::Capabilities { .. } => cmd_capabilities(),
        Command::Inspect { input, json } => cmd_inspect(&input, json),
        Command::Plan(args) => cmd_plan(&args),
        Command::Status { target, json, verify } => cmd_status(&target, json, verify),
        Command::Benchmark { target, json } => cmd_benchmark(&target, json),
        Command::Result {
            target, json, full, ..
        } => cmd_result(&target, json, full),
        Command::Batch {
            manifest,
            json,
            out_root,
            wait_lock,
            force,
        } => cmd_batch(&manifest, json, out_root, wait_lock, force),
        Command::Clean {
            dir,
            keep,
            yes,
            json,
        } => cmd_clean(dir, keep, yes, json),
        Command::Cht {
            config_path,
            out_dir,
        } => vortex_lbm::cht::run_cht(
            config_path.to_string_lossy().as_ref(),
            out_dir.as_ref().map(|p| p.to_string_lossy()).as_deref(),
        )
        .map_err(CliError::from)
        .map(|_| EXIT_OK),
        Command::Steady { config_path } => {
            vortex_lbm::steady::run_steady(config_path.to_string_lossy().as_ref())
                .map_err(CliError::from)
                .map(|_| EXIT_OK)
        }
    }
}

fn main() {
    let raw_args: Vec<String> = env::args().collect();
    let json_requested = raw_args.iter().any(|a| a == "--json");
    let cmd = match parse_args(raw_args) {
        Ok(c) => c,
        Err(msg) => {
            let err = CliError::invalid_with(
                "invalid_args",
                msg,
                None,
                Some("run 'vortex --help' for usage".to_string()),
            );
            emit_error(&err, json_requested);
            process::exit(EXIT_INVALID_INPUT);
        }
    };
    let json_mode = cmd.json_requested();
    match dispatch(cmd) {
        Ok(code) => process::exit(code),
        Err(err) => {
            emit_error(&err, json_mode);
            process::exit(err.exit_code());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_validate_and_help() {
        let cmd = parse_args(["vortex", "validate"].map(str::to_string)).unwrap();
        assert_eq!(
            cmd,
            Command::Validate {
                input: None,
                json: false
            }
        );

        let help = parse_args(["vortex", "--help"].map(str::to_string)).unwrap();
        assert_eq!(help, Command::Help);

        let validate_file =
            parse_args(["vortex", "validate", "job.json", "--json"].map(str::to_string)).unwrap();
        assert_eq!(
            validate_file,
            Command::Validate {
                input: Some(PathBuf::from("job.json")),
                json: true
            }
        );
    }

    #[test]
    fn parses_init_case_and_run_flags() {
        let init =
            parse_args(["vortex", "init-case", "cavity", "cases/cav.json"].map(str::to_string))
                .unwrap();
        assert_eq!(
            init,
            Command::InitCase {
                preset: "cavity".to_string(),
                out_path: PathBuf::from("cases/cav.json"),
            }
        );

        let run = parse_args(
            [
                "vortex",
                "run",
                "cases/cav.json",
                "--steps",
                "500",
                "--cpu",
                "--out",
                "out_dir",
                "--json",
                "--force",
                "--wait",
                "--timeout-secs",
                "30",
                "--threads",
                "4",
            ]
            .map(str::to_string),
        )
        .unwrap();
        match run {
            Command::Run(args) => {
                assert_eq!(args.input, PathBuf::from("cases/cav.json"));
                assert_eq!(args.steps, Some(500));
                assert_eq!(args.budget.backend, Some(RunBackend::Cpu));
                assert_eq!(args.out_dir, Some(PathBuf::from("out_dir")));
                assert!(args.json && args.force && args.wait_lock);
                assert_eq!(args.timeout_secs, Some(30));
                assert_eq!(args.budget.threads, Some(4));
            }
            other => panic!("unexpected command: {other:?}"),
        }
    }

    #[test]
    fn parses_plan_and_agent_verbs() {
        let cmd = parse_args(
            [
                "vortex",
                "plan",
                "job.json",
                "--json",
                "--unthrottled",
                "--backend",
                "gpu",
            ]
            .map(str::to_string),
        )
        .unwrap();
        match cmd {
            Command::Plan(args) => {
                assert_eq!(args.input, PathBuf::from("job.json"));
                assert!(args.json);
                assert!(args.budget.unthrottled);
                assert_eq!(args.budget.backend, Some(RunBackend::Gpu));
            }
            other => panic!("unexpected command: {other:?}"),
        }

        let info = parse_args(["vortex", "capabilities", "--json"].map(str::to_string)).unwrap();
        assert_eq!(info, Command::Capabilities { json: true });

        let inspect = parse_args(["vortex", "inspect", "job.json"].map(str::to_string)).unwrap();
        assert_eq!(
            inspect,
            Command::Inspect {
                input: PathBuf::from("job.json"),
                json: false
            }
        );

        let result =
            parse_args(["vortex", "result", "abc-123", "--json"].map(str::to_string)).unwrap();
        assert_eq!(
            result,
            Command::Result {
                target: "abc-123".to_string(),
                json: true,
                summary: false,
                full: false
            }
        );

        let plan = parse_args(["vortex", "plan", "x.json", "--max-mem", "50%"].map(str::to_string))
            .unwrap();
        match plan {
            Command::Plan(args) => {
                assert_eq!(args.budget.max_mem_fraction, Some(0.5));
                assert_eq!(args.budget.max_mem_bytes, None);
            }
            other => panic!("unexpected command: {other:?}"),
        }
    }

    #[test]
    fn vtk_formatter_matches_dimensions_and_point_count() {
        let snap = FieldSnapshot {
            nx: 3,
            ny: 2,
            step: 10,
            u: vec![0.1; 6],
            v: vec![0.2; 6],
            speed: vec![0.2236; 6],
            rho: vec![1.0; 6],
            pressure: vec![0.0; 6],
            vorticity: vec![0.0; 6],
            solid: vec![0; 6],
        };

        let vtk = format_vtk_structured_points(&snap);
        assert!(vtk.contains("DATASET STRUCTURED_POINTS"));
        assert!(vtk.contains("DIMENSIONS 3 2 1"));
        assert!(vtk.contains("POINT_DATA 6"));
        assert!(vtk.contains("VECTORS velocity float"));
        assert!(vtk.contains("SCALARS speed float 1"));
        assert!(vtk.contains("SCALARS solid int 1"));
    }

    #[test]
    fn vtk_3d_formatter_matches_dimensions_and_point_count() {
        let snap = FieldSnapshot3D {
            nx: 3,
            ny: 2,
            nz: 4,
            step: 5,
            u: vec![0.1; 24],
            v: vec![0.2; 24],
            w: vec![0.3; 24],
            speed: vec![0.374; 24],
            rho: vec![1.0; 24],
            pressure: vec![0.0; 24],
            solid: vec![0; 24],
        };

        let vtk = format_vtk_structured_points_3d(&snap);
        assert!(vtk.contains("DATASET STRUCTURED_POINTS"));
        assert!(vtk.contains("DIMENSIONS 3 2 4"));
        assert!(vtk.contains("POINT_DATA 24"));
        assert!(vtk.contains("VECTORS velocity float"));
        assert!(vtk.contains("SCALARS speed float 1"));
        assert!(vtk.contains("SCALARS solid int 1"));
    }

    #[test]
    fn parses_vv_3d_flags_and_formats_surface_vtk() {
        let cmd = parse_args(["vortex", "vv-3d", "--cpu", "--out", "out_vv"].map(str::to_string))
            .unwrap();
        assert_eq!(
            cmd,
            Command::Vv3D {
                prefer_gpu: false,
                out_dir: PathBuf::from("out_vv"),
            }
        );

        let surf = SurfaceField3D {
            step: 10,
            p_inf: 0.0,
            q_inf: 0.0018,
            cd: 1.05,
            cl: 0.01,
            cz: 0.0,
            samples: vec![vortex_ir::SurfaceSample3D {
                x: 0.5,
                y: 0.5,
                z: 0.5,
                nx: -1.0,
                ny: 0.0,
                nz: 0.0,
                area: 0.01,
                pressure: 0.001,
                cp: 0.55,
            }],
        };
        let vtk = format_surface_vtk_3d(&surf);
        assert!(vtk.contains("DATASET POLYDATA"));
        assert!(vtk.contains("POINTS 1 float"));
        assert!(vtk.contains("SCALARS cp float 1"));
    }
}

fn write_thermal_2d_bin(path: &Path, snap: &ThermalSnapshot2D) -> Result<(), String> {
    use std::io::Write;
    let file =
        fs::File::create(path).map_err(|e| format!("failed to create {}: {e}", path.display()))?;
    let mut w = std::io::BufWriter::new(file);
    w.write_all(b"T2D1").map_err(|e| e.to_string())?;
    w.write_all(&snap.nx.to_le_bytes())
        .map_err(|e| e.to_string())?;
    w.write_all(&snap.ny.to_le_bytes())
        .map_err(|e| e.to_string())?;
    w.write_all(&snap.step.to_le_bytes())
        .map_err(|e| e.to_string())?;
    for slice in [&snap.u, &snap.v, &snap.theta] {
        for &val in slice {
            w.write_all(&val.to_le_bytes()).map_err(|e| e.to_string())?;
        }
    }
    w.write_all(&snap.solid).map_err(|e| e.to_string())?;
    w.flush().map_err(|e| e.to_string())?;
    Ok(())
}
