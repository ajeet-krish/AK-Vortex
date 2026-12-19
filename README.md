# AK-Vortex: GPU-Accelerated Pure-Rust 2D/3D CFD Solver

[![CI](https://github.com/ajeet-krish/AK-Vortex/actions/workflows/ci.yml/badge.svg)](https://github.com/ajeet-krish/AK-Vortex/actions)
[![Rust](https://img.shields.io/badge/Rust-2021-orange.svg?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![License](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)

AK-Vortex is a custom Lattice Boltzmann Method (LBM) and Finite-Volume CFD solver written from scratch in pure Rust with `wgpu` GPU compute shaders (Metal, Vulkan, DX12), driven by a reproducible CLI (`vortex-cli`) and presented through a publication-grade verification and case-study report website.

See [docs/ROADMAP_V3.md](docs/ROADMAP_V3.md) for the full 3D solver architecture, V&V suite, and one-way Fluid-Structure Interaction (FSI) roadmap with [CrucibleFEA](https://github.com/ajeet-krish/Crucible-FEA).

---

## Quickstart

```bash
# Build and run all unit tests
cargo test --workspace

# Run the fast 2D verification smoke suite
cargo run -p vortex-cli -- validate

# Initialize a starter case, review the plan, approve the plan hash, then run
cargo run -p vortex-cli -- init-case cavity cases/2d_cavity_re100.json
cargo run -p vortex-cli -- plan cases/2d_cavity_re100.json --steps 500 --out output/cavity_re100 --json
cargo run -p vortex-cli -- run cases/2d_cavity_re100.json --steps 500 --out output/cavity_re100 --approve <plan_hash> --json
```

Outputs written to `--out` (or `runs/<run_id>/` when omitted):
- `result.json`: Status, execution outcome, verification verdict and checks, conventions, deliverables, diagnostics, provenance/approval, steps, timings, residual, forces, peak RSS, budget, warnings, output list
- `history.jsonl`: Step, residual, max speed, mass, cd, cl time series
- `plots/`: Default residual and force history SVG plots
- `job.json`: Resolved job (case, steps, budget, timeout)
- `manifest.json`: Live ownership record (PID, status)
- `logs/solver.log`: Progress and solver messages (never on stdout)
- `meta.json`: Legacy telemetry summary
- `snapshot.json`: Full `FieldSnapshot` (velocity, speed, density, pressure, vorticity, solid mask)
- `field.vtk`: Legacy ASCII VTK `STRUCTURED_POINTS` for ParaView and Python post-processing

---

## Agent workflow and hardware budget

The CLI exposes a bounded contract for agents: one `job.json` input, compact
JSON on stdout (control commands stay under 2 KB), artifacts on disk in
`runs/<run_id>/`, and stable exit codes (0 ok, 1 error, 2 invalid input,
3 diverged, 4 resource refused, 5 cancelled).

```bash
vortex capabilities --json
vortex validate examples/job_3d_sphere_re100.json --json
vortex plan examples/job_3d_sphere_re100.json --json
vortex run examples/job_3d_sphere_re100.json --approve <plan_hash> --json
vortex status <run_id> --json
vortex verify <run_id> --json
vortex benchmark <run_id> --json
vortex result <run_id> --json
vortex batch examples/batch_demo.json --json
vortex clean --keep 10 --json
```

Every run requires explicit approval of the exact resolved plan (`--approve
<plan_hash>` from `vortex plan`). Each run records a verification verdict
(`converged`, `not_converged`, `indeterminate`, `failed_checks`) with every
check value and threshold, history.jsonl, a conventions record, deliverable
status, diagnostics and provenance.

Runs are polite by default: GPU duty cycle 0.60 with 30 ms batches, CPU pool
capped to a quarter of the cores (1 to 4 threads, leaving the machine quiet
and cool), memory cap at 60 percent of available RAM, and one GPU job at a
time per user (advisory lock; `--wait` queues instead of failing).
`--unthrottled` requests full speed. Pacing never changes results: snapshots
are byte-identical across duty cycles. See
[docs/AGENT_USAGE.md](docs/AGENT_USAGE.md),
[docs/HARDWARE_BUDGET.md](docs/HARDWARE_BUDGET.md), `schema/`,
`vortex.toml.example`, and [skills/ak-vortex/SKILL.md](skills/ak-vortex/SKILL.md).

---

## Architecture

```text
AK-Vortex/
├── crates/
│   ├── vortex-ir/         # Solver-agnostic 2D/3D CaseDocument, STL/STEP geometry, BCs, Field IR
│   ├── vortex-lbm/        # Pure-Rust wgpu GPU + rayon CPU LBM solver (MRT, LES, Bouzidi/IBM)
│   ├── vortex-compressible/ # 3D compressible FVM Euler/HLLC solver
│   └── vortex-cli/        # Headless CLI (vortex plan/run/result/batch, validate)
├── web/                   # React + Vite report SPA (source: pages, components, public/assets)
├── cad/                   # Parametric 3D CAD geometry sources (.geo, .step, .stl)
├── cases/                 # Reproducible JSON case configurations
├── scripts/               # Post-processing, plotting and site build scripts (build_site.sh)
├── schema/                # job and result JSON schemas
└── docs/                  # GitHub Pages root: authored *.md plus generated SPA output
```

Legacy v2 history (C++20 solver `src/`, Tauri `cf-desktop/`, GPUI `vortex-app`, and `pinn/`) is preserved on the `archive/v2-desktop-and-cpp` git tag.

**Report site layout:** `web/` is the source for the report SPA. `scripts/build_site.sh` runs `npm run build` into the staging directory `web/dist` and syncs it into `docs/`, replacing generated files while preserving the authored `docs/*.md`. `web/public/assets` is the single source for static binaries (images, mesh JSON, FSI figures); `docs/assets` is the committed generated mirror served by GitHub Pages. Do not hand-edit generated files under `docs/`.

---

## Tier 1 Verification (2D Benchmarks)

| Case | Re | Metric | Solver | Reference | Error |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **Cavity** | 100 | $u_{\max}$ | 0.102 | 0.101 (Ghia) | 1.0% |
| **Cavity** | 400 | $u_{\max}$ | 0.118 | 0.117 (Ghia) | 0.9% |
| **Cylinder** | 100 | $C_d$ | 1.536 | 1.52 (Mei BB) | 1.1% |
| **Step** | 100 | $X_r/H$ | 3.2 | 3.1 (Armaly) | 3.2% |
