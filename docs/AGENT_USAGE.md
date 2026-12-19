# AK-Vortex agent usage

The CLI is designed to be driven by an agent: one reviewable input file, one
bounded JSON object on stdout, artifacts on disk, stable exit codes, and a
preflight that refuses work before it allocates memory.

## The loop

```bash
vortex capabilities --json     # learn commands, exit codes, limits (one small call)
vortex inspect job.json --json # counts, ranges, names only
vortex validate job.json --json
vortex plan job.json --json    # verdict, hint, plan_hash, envelope, benchmark
vortex run job.json --approve <plan_hash> --json   # approved run; full record in result.json
vortex status <run_id> --json  # phase, progress, verdict, diagnostics, artifacts
vortex verify <run_id> --json  # same surface, verification focused
vortex benchmark <run_id> --json
vortex result <run_id> --json  # bounded summary without rerunning
```

No interactive prompts, no spinners, no colors, no solver logs on stdout.
Solver logs and progress go to `runs/<run_id>/logs/solver.log`. Control
commands keep stdout under 2 KB (enforced by an integration test); detail is
opt-in with `--detail full` or by reading files.

## One reviewable input: job.json

```json
{
  "schema_version": "1",
  "id": "sphere3d_re100_demo",
  "name": "3D Sphere Re=100 demo job",
  "case": "../cases/3d_sphere_re100.json",
  "analysis": "lbm",
  "steps": 500,
  "timeout_secs": 300,
  "budget": {
    "backend": "auto",
    "gpu_duty": 0.6,
    "max_threads": 4,
    "unthrottled": false
  }
}
```

`case` is a path relative to the job file, or an inline case object. A legacy
`case.json` is accepted anywhere a job is accepted. Full field list:
`schema/job-v1.schema.json`; result shape: `schema/result-v1.schema.json`.
Unknown keys are rejected with the field name in the error.

## Exit codes and errors

| Code | Name | Meaning |
| ---: | :--- | :--- |
| 0 | ok | completed |
| 1 | error | unclassified or legacy command failure |
| 2 | invalid_input | bad args, invalid job/case, output exists without `--force` |
| 3 | diverged | solver diverged, partial snapshot written |
| 4 | resource_refused | over memory cap, GPU lock busy, output owned by live job |
| 5 | cancelled | SIGINT, SIGTERM or `--timeout-secs` |

With `--json`, failures print one object on stdout and the same exit code:

```json
{"error":{"code":"over_budget","message":"estimated peak 15.0 GB exceeds memory cap 2.5 GB","hint":"reduce grid to 342x301x75; or raise --max-mem","exit_code":4}}
```

`over_budget` hints always name the largest grid that fits. `validate` returns
`{"valid":false,"errors":[{"code","message","field","hint"}]}`.

## Plan before compute

```bash
vortex plan cases/3d_sphere_re100.json --json
vortex plan cases/3d_gt_wing_v4_high_load_gurney_yaw5_refined.json --json  # exit 4
vortex plan job.json --json --backend cpu --max-mem 1G
```

`plan` never allocates solver buffers or requests a GPU device. It returns
`plan_hash`, `envelope` (`supported`, `outside_validated_envelope`) and an
optional `benchmark` reference. Verdicts: `fits` (exit 0), `over_budget`
(exit 4, includes `suggested_grid` and `largest_nx_same_shape`),
`outside_validated_envelope` (exit 4 unless `--allow-outside-envelope` or
`allow_outside_envelope: true`), `unsupported` (exit 2, including
`fsi_export`, which is contract-boundary only in this release).

## Approval before every run

`run` requires `--approve <plan_hash>`. The hash covers the resolved case,
analysis, steps, avg_from, timeout, output path (when `--out` is passed),
budget/backend and envelope override. Missing approval returns exit 4
`approval_required`; any change returns exit 4 `approval_mismatch`. Approval
does not grant delete, overwrite, unthrottled or export rights silently: those
remain explicit flags (`--force`, `clean --yes`, `--unthrottled` are part of the
approved plan). `batch.json` carries an `approvals` list of per-job plan hashes;
unapproved jobs are skipped and named in the summary.

## Run

```bash
vortex run examples/job_3d_sphere_re100.json --json
vortex run cases/3d_sphere_re100.json --steps 500 --out runs/my_run --json
vortex run job.json --json --unthrottled          # full speed
vortex run job.json --json --detach               # spawn, print {run_id, pid, output_dir}
vortex run job.json --json --wait                 # queue behind a GPU job
vortex run job.json --json --timeout-secs 60      # clean stop, exit 5
```

Every run directory contains:

```text
runs/<run_id>/
  job.json        resolved job (inline case, steps, budget, timeout)
  result.json     status, execution_outcome, backend, verification {verdict,
                  checks, criterion, policy}, conventions, deliverables,
                  diagnostics, provenance (hashes, approval, revision),
                  envelope, steps, timings, residual, cd/cl, peak_rss_bytes,
                  budget, warnings, outputs, log_file
  history.jsonl   step, residual, max_speed, mass, cd, cl per 250-step chunk
  manifest.json   job_id, pid, status, started/updated, budget (live ownership)
  logs/solver.log progress and solver messages
  plots/          residual_history.svg, force_history.svg (non-blocking)
  snapshot_*      field artifacts for the case
```

With `--json`, stdout is a compact bounded summary (under 2 KB) and the full
record is in result.json. Verification verdicts are `converged`,
`not_converged`, `indeterminate` or `failed_checks`; step-capped and
oscillatory cases are never silently converged. Default tolerances per case
class and `checks` overrides are recorded in `verification.policy`.
`run` refuses a directory owned by a live job (exit 4 `output_busy`) and
refuses a directory that already contains a finished run unless `--force`
(exit 2 `output_exists`). Run ids are `<case_token>-<unix_secs>-<pid>`, so two
jobs never collide.

## Read results

```bash
vortex result <run_id> --json       # bounded summary
vortex result runs/<run_id>         # human summary
vortex result <run_id> --detail full
```

`result` resolves a run id, a run directory, or a path to `result.json`. It
never reruns anything.

## Four jobs under budget (batch)

```json
{
  "schema_version": "1",
  "jobs": ["job_a.json", "job_b.json", "job_c.json", "job_d.json"],
  "budget": {"backend": "auto", "gpu_duty": 0.6, "max_memory_fraction": 0.6},
  "approvals": ["<plan_hash_job_a>", "<plan_hash_job_b>"]
}
```

```bash
vortex batch batch.json --json --out-root runs --wait
```

Jobs run sequentially so only one GPU job runs at a time. Events are written
to `<out-root>/<batch_id>-events.jsonl` (`batch_started`, `job_started`,
`job_finished`, `batch_summary`). Without `--json` the events are also printed
as JSONL on stdout. Each job directory is `<out-root>/<job_file_stem>-<batch_suffix>-<index>/`.
Continue-through-failures: the batch runs every job and the exit code is the
first failing job's exit code (0 if all pass).

## Budget and politeness

Defaults: GPU duty 0.60, 30 ms batches, CPU threads = a quarter of the cores
clamped to 1 to 4 (2 on a 10-core M5, leaving the machine quiet and cool),
memory cap = 60 percent of available RAM, backend auto (CPU for 2D LBM, GPU for
3D LBM). `--threads 1` is the quietest CPU mode. See `docs/HARDWARE_BUDGET.md`.

| Flag | Effect |
| :--- | :--- |
| `--unthrottled` | duty 1.0, high-performance adapter, no pacing sleeps |
| `--gpu-duty F` | busy fraction in [0.05, 1.0] |
| `--batch-target-ms N` | target wall time of one GPU submission batch (1 to 1000) |
| `--threads N` | CPU pool size |
| `--backend auto\|cpu\|gpu\|low-power` | backend policy (`--cpu` / `--gpu` are aliases) |
| `--max-mem 2G` or `--max-mem 60%` | explicit memory cap |
| `--wait` | wait for the per-user GPU lock instead of failing fast |

Configuration also comes from `./vortex.toml` and `VORTEX_GPU_DUTY`,
`VORTEX_BATCH_MS`, `VORTEX_THREADS`, `VORTEX_MAX_MEM`, `VORTEX_BACKEND`.
Precedence: defaults, vortex.toml, env, job budget, CLI flags.

## Status and verify (from disk)

`vortex status <run_id|path> --json` and `vortex verify` return one bounded
object: `phase`, `steps_completed`, `steps_requested`, `latest_residual`,
`warnings_count`, `verification_verdict`, compact `diagnostics`,
`suggested_actions`, `artifacts`, `eta` (best effort or `"unknown"`), approval
and `plan_hash`. It works for live detached runs (phase `running`), stale
manifests (phase `stale` with a diagnostic), and finished runs, and needs only
a run id, never the launching session. Resume or continue-from-snapshot is
unsupported and stated in capabilities and diagnostics.

## Diagnostics and plots

Every emitted code is registered in `schema/diagnostics-v1.json` (severity,
message template, evidence fields, suggested action, exit code) and checked by
`scripts/check_diagnostics_registry.py`. Default plots are generated from
`schema/plot-catalog-v1.json`; failure is a non-blocking artifact error.
Benchmark comparison uses `benchmarks/matrix.json`.

## MCP (optional, P2)

No MCP server is required. A future thin wrapper would expose the same
commands as tools: `plan` -> `vortex plan <input> --json`, `run` ->
`vortex run <input> --approve <hash> --json`, `status` -> `vortex status
<run_id> --json`, `result` -> `vortex result <run_id> --json`.

## Clean old runs

```bash
vortex clean --json                  # dry run, lists candidates
vortex clean --keep 20 --json        # dry run, keep newest 20
vortex clean --keep 20 --yes --json  # delete the rest
```

`clean` only touches directories under the runs root that contain
`manifest.json`, `result.json` or `job.json`, skips directories owned by a live
PID, and prints at most 50 candidate names.

## Recipes

- "What can this tool do?" -> `vortex capabilities --json`.
- "Point me at a case" -> `vortex inspect <case.json> --json`, then
  `vortex validate`, then `vortex plan`. If `plan` says `over_budget`, rerun
  with the grid from `suggested_grid` or pass `--max-mem`.
- "Run this case now" -> `vortex run <case.json> --steps 500 --json`. The
  stdout object is the result; artifacts are in `output_dir`.
- "Run four jobs under budget" -> write `batch.json`, run
  `vortex batch batch.json --json`, read `events_file` if a job failed.
- "Read the last result" -> `vortex result <run_id> --json`; the full record
  is `result.json` in `output_dir`.
- "Stop a run safely" -> SIGINT or `--timeout-secs`. Status is `cancelled`,
  exit 5, partial snapshot kept.
- "My run diverged" -> exit 3; check `result.json` `max_speed`/`residual`,
  lower `--steps` or resolution; see `docs/HARDWARE_BUDGET.md` for caps.

## Library API (Rust)

`vortex_lbm` exports the same budget layer for Rust callers:
`RunBudget`, `RunBackend`, `PacingState`, `estimate_case_resources`,
`effective_threads`, `build_cpu_pool`, `GpuLock`, `RunSummary`, plus
`LbmEngine::from_case_with_budget` / `LbmEngine3D::from_case_with_budget` and
`try_new_with_budget` on the GPU solvers. `vortex_ir::grid` owns
`estimate_resources`, `fit_grid_to_budget` and `max_nx_with_shape`.
