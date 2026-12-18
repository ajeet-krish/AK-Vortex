---
name: ak-vortex
description: Run AK-Vortex CFD simulations safely from an agent via the vortex CLI. Use when asked to run, plan, validate, inspect, batch, or read results of a CFD case, especially on a laptop where GPU and RAM must stay bounded.
---

# AK-Vortex CLI for agents

One input (`job.json`), bounded JSON on stdout, artifacts in
`runs/<run_id>/`, stable exit codes. Full reference:
`docs/AGENT_USAGE.md`, `docs/HARDWARE_BUDGET.md`, `schema/job-v1.schema.json`,
`schema/result-v1.schema.json`.

## Discovery

```bash
vortex capabilities --json   # commands, exit codes, limits
vortex info --json           # RAM, CPU, GPU adapter, default budget
```

## Standard flow

```bash
vortex inspect job.json --json     # counts only
vortex validate job.json --json    # {valid, errors[{code,message,field,hint}]}
vortex plan job.json --json        # {verdict: fits|over_budget|unsupported, hint, suggested_grid}
vortex run job.json --json         # result.json object; artifacts in runs/<run_id>/
vortex result <run_id> --json      # bounded summary
```

Never compose many flags for a run: write a small `job.json` and pass it to
`run`. See `examples/job_3d_sphere_re100.json`.

Minimal job:

```json
{
  "schema_version": "1",
  "id": "my_job",
  "case": "cases/3d_sphere_re100.json",
  "steps": 500,
  "budget": {"backend": "auto", "gpu_duty": 0.6}
}
```

## Recovery rules

- Exit 0: read `status`, `cd`, `cl`, `residual`, `outputs`.
- Exit 2: bad input or `output_exists`. Read `error.field`, fix, or add
  `--force` / a new `--out`.
- Exit 3: `diverged`. Reduce steps or resolution; partial snapshot is kept.
- Exit 4: `over_budget` (use `suggested_grid` or `--max-mem`), `gpu_busy`
  (add `--wait`), `output_busy` (choose a new `--out`).
- Exit 5: `cancelled` (timeout or signal). Partial snapshot and `result.json`
  are written.

Batch several jobs under one budget: `vortex batch batch.json --json`
(sequential, JSONL events in `runs/<batch_id>-events.jsonl`).

Clean old runs: `vortex clean --keep 10 --json` (dry run), then add `--yes`.

Speed vs politeness: default duty 0.60 keeps the GPU idle 40 percent of wall
time. Use `--unthrottled` only when the user wants full speed and accepts the
machine getting hot/busy. Results are byte-identical either way.
