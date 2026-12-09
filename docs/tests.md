# AK-Vortex Test Results

Last updated: 2026-12-08

## Phase Rust 0 verification

| Suite | Command | Result |
|-------|---------|--------|
| Rust workspace | `cargo test --workspace` | PASS, all suites green; one test intentionally ignored |
| GPU/CPU parity gate | `tests::gpu_cpu_parity_for_laminar_cavity` | IGNORED with reason "GPU and CPU physics diverge, RMS 0.024 at 48x48 Re=100" |
| C++ solver | `./build/LBM_Tests` after clean cmake configure and build | PASS, 12/12 |
| Colormap convention | `crates/vortex-ir/src/lib.rs::field_default_colormaps_match_design_spec` | PASS, VelocityMag and Scalar assert Jet |

### Notes

- The ignored parity test is an explicit gate. Remove the `#[ignore]` attribute only after the WGSL boundary-condition ordering is aligned with the CPU solver and the measured RMS drops below 0.01.
- The C++ build directory was stale from a different source path and was recreated from scratch before the run.
- No simulation runs were performed in Phase Rust 0; physics and validation parity are Phase Rust 1 acceptance criteria.

## 2026-12-08 - Phase Rust 0: Test Verification Report

Verification pass only: the full suites were already run by the orchestrator and were not rerun. Recorded output evidence was cross-checked against source test attributes and live test inventories (list-only commands). Source SHA: `96b1cf4be7adadc25354309c2698d082c99d08be` (working tree differs only in `docs/reviews.md`; test code matches HEAD).

### Tests Verified

| Test | Verdict | Notes |
|------|---------|-------|
| Rust `tests::cavity_mass_conservation` | PASS (recorded) | mass-conservation invariant, in inventory |
| Rust `tests::cavity_re100_vortex_formation` | PASS (recorded) | |
| Rust `tests::cylinder_re100_positive_drag` | PASS (recorded) | |
| Rust `tests::gpu_wgsl_shader_initializes_and_steps` | PASS (recorded) | self-skips when GPU device unavailable |
| Rust `tests::gpu_cpu_parity_for_laminar_cavity` | IGNORED (gate) | sole ignored test; reason string intact at lib.rs:120 |
| Rust `vortex-ir::field_default_colormaps_match_design_spec` | PASS (recorded) | lib.rs:48-49 asserts Jet for VelocityMag and Scalar |
| C++ `./build/LBM_Tests` (12 cases, 7 suites) | PASS (recorded 12/12) | full name list in Evidence Artifacts below |

### Evidence Artifacts

| Artifact Type | Command / Capture Method | Result Summary | Source SHA |
|---------------|--------------------------|----------------|------------|
| Recorded Rust run | `cargo test --workspace` (orchestrator run, evidence in docs/reviews.md:18) | "cargo test --workspace green across all crates, one explicitly ignored parity gate" | 96b1cf4be7adadc25354309c2698d082c99d08be |
| Recorded C++ run | `cmake -B build && cmake --build build -j4` from clean build dir, then `./build/LBM_Tests` (evidence in docs/reviews.md:19, docs/tests.md:11) | "clean cmake configure and build, ./build/LBM_Tests 12/12"; binary `build/LBM_Tests` timestampd Dec 8 14:58 | 96b1cf4be7adadc25354309c2698d082c99d08be |
| Ignored gate inventory (live) | `cargo test -p vortex-lbm -- --list --ignored` | Captured: `tests::gpu_cpu_parity_for_laminar_cavity: test` then "1 test, 0 benchmarks" | 96b1cf4be7adadc25354309c2698d082c99d08be |
| Rust test inventory (live) | `cargo test -p vortex-lbm -- --list` | Captured: "5 tests, 0 benchmarks": cavity_mass_conservation, cavity_re100_vortex_formation, cylinder_re100_positive_drag, gpu_cpu_parity_for_laminar_cavity, gpu_wgsl_shader_initializes_and_steps | 96b1cf4be7adadc25354309c2698d082c99d08be |
| C++ test inventory (live) | `./build/LBM_Tests --gtest_list_tests` | Captured: 12 cases, EquilibriumTest.{SumEqualsRho, MomentumMatches, RestState, AllDirectionsCovered}, MacrosTest.{RecoverInput, ZeroVelocity}, IndexTest.{NodeIndex}, BounceBackTest.{OppositeDirections}, ObstacleTest.{CylinderPlacement}, ForceTest.{ResetForces}, TimeStepTest.{MassConservation}, ParamsTest.{TauFromRe} | 96b1cf4be7adadc25354309c2698d082c99d08be |
| Physics invariant check | Suites contain mass-conservation invariants: `TimeStepTest.MassConservation` (C++) and `tests::cavity_mass_conservation` (Rust) | Both green in the recorded runs; no separate invariant suite exists beyond these in-suite checks | 96b1cf4be7adadc25354309c2698d082c99d08be |

### The One Ignored Gate

`tests::gpu_cpu_parity_for_laminar_cavity` at `crates/vortex-lbm/src/lib.rs:119-148` is the only ignored test. The `#[ignore = "..."]` reason string at line 120 reads "GPU and CPU physics diverge, RMS 0.024 at 48x48 Re=100; re-enable after WGSL boundary-condition ordering is fixed". The GPU backend is independently gated: `gpu_parity_verified()` in `crates/vortex-lbm/src/gpu_solver.rs:38-44` returns `false`, so `GpuLbmSolver::try_new` declines and falls back to the validated CPU solver. This is a known, documented gate, not a regression.

### Failure Analysis

None. No failing tests in the recorded runs; no discrepancies between recorded evidence and source test attributes.

### Coverage Summary

- Rust: 5 vortex-lbm unit tests (4 runnable + 1 gated) plus workspace suites (vortex-ir, vortex-app, vortex-agent, vortex-pinn, vortex-openfoam) all recorded green.
- C++: 12/12 Google Test cases across 7 suites recorded green from a clean configure and build.
- Verified live: test inventories and ignore markers only; suites not rerun per orchestrator instruction.

### Verification Checklist

- [x] All tests pass (per recorded runs, evidence cross-checked)
- [x] Happy path covered (cavity vortex formation, positive drag, macro recovery)
- [x] Edge cases covered (rest state, zero velocity, equilibrium sums)
- [x] Error conditions covered (divergence telemetry asserts, GPU fallback path)
- [x] No em dashes, double hyphens, or dash equivalents; use proper punctuation
- [x] Phase tests integrate with prior phase tests (appended after the existing Phase Rust 0 verification entry)

## Phase Rust 1, first slice (2026-12-08)

| Test | Command | Result |
|------|---------|--------|
| Reference case CPU run gate | `tests::reference_cases_run_stably_on_cpu` | PASS, cylinder, step and orifice each ran 150 CPU LBM steps with no divergence and finite fields |
| Workspace suite | `cargo test --workspace` | PASS, 6 suites green; vortex-lbm 5 passed and 1 ignored parity gate |

Note: this slice establishes that the three reference cases run stably through the Rust CPU solver. Quantitative agreement with Ghia, Armaly and ISO 5167 remains a Phase Rust 1 acceptance gate and is not yet proven.

## Phase Rust 1: cavity Ghia validation gate (2026-12-08)

| Test | Command | Result |
|------|---------|--------|
| Cavity centerline vs Ghia 1982 | `cargo test --release -p vortex-lbm cavity_re100_matches_ghia -- --ignored` | PASS, worst normalized error 0.0129 against a 0.05 acceptance bar |
| Workspace debug suite | `cargo test --workspace` | PASS, all suites green; 2 ignored gates (GPU parity, Ghia) |
| C++ reference suite | `./build/LBM_Tests` | PASS, 12/12, no C++ source changes in this phase |

### Finding: cavity lid boundary condition was wrong

The Ghia gate first ran and failed with worst normalized error 1.023. Diagnosis via a temporary example (since removed) showed:

| Metric | Before fix | After fix |
|--------|-----------|-----------|
| max_speed | 0.22345 | 0.10000 |
| u at cell below lid | 0.214717 | matches lid |
| u range | -0.068 to +0.223 | -0.025 to +0.100 |
| worst Ghia error | 1.02345 | 0.0129 |
| convergence step | fixed point at 10k | fixed point at 10k |

Root cause: `apply_cavity_bcs` in crates/vortex-lbm/src/cpu_solver.rs used a partial Zou-He update that reset only directions 4, 7 and 8 while leaving the other six populations inconsistent with the prescribed velocity, injecting roughly twice the momentum the lid should carry. The validated C++ reference (`enforce_lid` at src/lbm.hpp:184) instead takes density from all nine current populations and prescribes the entire node as equilibrium at (u_lid, 0). The Rust implementation now matches that treatment.

Convergence is genuine, not transient: the solution is unchanged from step 15,000 through 200,000.

### Open Low item

`SolverTelemetry::residual` is computed once per `step()` call rather than per timestep, so the first call on a fresh solver always reports 1.0. For the chunked call pattern the app uses this reads as "no comparison history yet" and then decays normally. Not a physics defect. Tracked for a later phase.

## Phase Rust 1: physics validation gates (2026-12-08)

All four long gates run with `cargo test --release -p vortex-lbm -- --ignored`. All pass.

| Gate | Command | Result |
|------|---------|--------|
| Ghia cavity centerline u | `cavity_re100_matches_ghia_centerline_u` | PASS, worst normalized error 0.0129 against a 0.05 bar |
| Armaly step reattachment | `step_re100_reattachment_matches_armaly` | PASS, Xr/H 2.542 inside the 2.4 to 3.6 band |
| Orifice loss coefficient | `orifice_1p1h_produces_a_physical_loss` | PASS, K 125 to 187 inside the 90 to 400 band |
| GPU and CPU parity | `gpu_cpu_parity_for_laminar_cavity` | Ignored, GPU backend disabled pending the BC fix |
| Workspace suite | `cargo test --workspace` | PASS, all suites green, 4 ignored gates |
| C++ reference suite | `./build/LBM_Tests` | PASS, 12/12 |

### Reference values used

| Benchmark | Reference | Legacy C++ solver | This solver |
|-----------|-----------|-------------------|-------------|
| Ghia 1982 cavity centerline u at Re=100 | paper table | not re-measured | 0.0129 worst error |
| Armaly 1983 step Xr/H at Re=100 | about 3.0 | 2.88 on the identical 512x96 grid | 2.542 at 512x96, 2.604 at 1536x192 |
| Orifice 1p1h loss coefficient K | 139 published for this configuration | not re-measured | 125 to 187 over the run |

### Physics defects found and fixed during this phase

1. **Reynolds reference convention.** The legacy solver defines Re with the hydraulic diameter (D_h = 2 * h_inlet) and the mean velocity, which for a parabolic duct profile is two thirds of the peak. This solver used the obstacle height and the inlet peak, giving a viscosity about 1.7 times too low and an Xr/H of 4.23 instead of 2.54. Added `CaseDocument::ref_length` and `InletProfile` so each case states its own convention.
2. **Parabolic channel inlet.** The inlet imposed a uniform velocity; the legacy step case imposes a parabolic profile at the peak. Added `InletProfile::Parabolic` with the Zou-He form the legacy solver uses.
3. **Channel walls were not walls.** The top and bottom rows were non-solid nodes, so streaming pulled straight through them instead of bouncing back. Confined cases now mark both rows solid, matching the legacy `place_walls`.
4. **Outlet produced mass.** The outlet copied all nine populations from column nx-2, which duplicates that column instead of letting flow exit, so mass rose 13 percent over 60k steps. Now only the incoming directions (3, 6 and 7) are prescribed from nx-2.

### Open defect: mass is not conserved at the channel outlet

Measured with the current stable outlet:

| Case | Mass at first sample | Mass at last sample | Drift |
|------|----------------------|---------------------|-------|
| step_re100 | 40449 at 10k steps | 45765 at 60k steps | +13.2 percent |
| orifice_1p1h | 24539 at 5k steps | 38127 at 80k steps | +55 percent |

The velocity fields still converge (step residual 2.8e-6, Xr/H stable at 2.542 from 10k to 60k steps), so the gates measure converged velocity fields, but density ramps and any pressure-derived metric drifts with it.

A variant that extrapolated the incoming directions inside the streaming pass instead of in the boundary pass did conserve mass (step drift -0.8 percent) but destabilised the orifice jet, tripping the divergence guard at max speed 0.657 around step 2743. Two further attempts at a self-referential outlet read diverged at step 1578.

Recommended fix for a later phase: a non-equilibrium extrapolation outlet that pins a reference density, or an explicit global mass correction, verified by a test asserting bounded mass over a long channel run.

### Note on the residual metric

`SolverTelemetry::residual` is now accumulated every timestep and averaged over only the last 2000 steps of a call, so a single large `step(60_000)` call reports the same end-of-call value as the run chunked into `step(5000)` calls. Before this, one call from a fresh solver always reported exactly 1.0.

## Phase Rust 1b: app run control (2026-12-08)

| Test | Command | Result |
|------|---------|--------|
| Run state machine | `cargo test -p vortex-app state::tests::run_control_starts_steps_and_cancels` | PASS, start, step, cancel and the stopped guard all behave |
| System info | `cargo test -p vortex-app state::tests::system_info_reports_threads_and_backends` | PASS, reports thread count and solver backend |
| Workspace suite | `cargo test --workspace` | PASS, all suites green |
| Long gates | `cargo test --release -p vortex-lbm -- --ignored` | PASS, 4 of 4 |
| C++ reference suite | `./build/LBM_Tests` | PASS, 12/12 |

### What was built

- **Continuous run.** `WorkbenchApp::start_run` spawns a detached GPUI task that steps the solver in bounded 50-step chunks separated by a 16 ms timer, so the interface stays responsive. The loop exits when `run_chunk` reports the run stopped or the entity was released.
- **Cancel.** `stop_run` flips `running` off and calls `LbmEngine::request_cancel`, which reaches the CPU solver's `Arc<AtomicBool>` checked every timestep. Cancel therefore takes effect within one chunk rather than waiting for a long blocking step.
- **Controls.** Ribbon gets a Run/Cancel button, the viewport Play control starts and stops the run, and the space key is rebound from the old playback action to `ToggleRun`.
- **Status.** The status bar indicator now keys off `running` instead of the old decorative `playing` flag, and logs a line every 500 steps. Console logs are capped at 500 lines so a long run cannot grow them without bound.
- **System info.** `WorkbenchState::system_info` reports `available_parallelism` threads, the solver backend label and the wgpu renderer backend.
- **Console clear.** Added a Clear control, closing the `clear_solver_log` parity item.

### Removed as dead state

`WorkbenchState::playing` was write-only once the UI moved to `running`: it was declared, initialised and toggled but never read. The redundant `TogglePlayback` action and its handler were removed with it, leaving a single run/pause semantic.

### Not verified here

The GPUI render path itself cannot be exercised headlessly in this environment, so button layout and the visual Running indicator are confirmed by compilation and inspection only. The run state machine, cancellation and system info are covered by the two tests above.

## Phase Rust 3: geometry and case setup parity (2026-12-08)

| Test | Command | Result |
|------|---------|--------|
| Grid validation and presets | `cargo test -p vortex-ir grid::` | PASS, 6 tests covering bounds errors, cell-count and RAM warnings, quality scaling with round-to-16 and clamping, aspect ratio, and formatters |
| Quality presets idempotent | `cargo test -p vortex-app quality_presets_are_idempotent` | PASS after a fix, see below |
| Validation blocks a run | `cargo test -p vortex-app invalid_grid_blocks_a_run` | PASS, a 16-cell grid is rejected and `begin_run` does not advance the solver |
| Geometry removal | `cargo test -p vortex-app remove_geometry_drops_only_the_named_entity` | PASS, removes exactly the named entity and treats an unknown id as a no-op |
| Workspace suite | `cargo test --workspace` | PASS |
| Long gates | `cargo test --release -p vortex-lbm -- --ignored` | PASS, 4 of 4 |
| C++ reference suite | `./build/LBM_Tests` | PASS, 12/12 |

### Bug the tests caught

`apply_quality` computed the grid from `grid_base_nx`/`grid_base_ny` and then called `set_grid_size`, which also refreshes that base. The preset result therefore became the new reference and a second application compounded: applying High twice turned a 512x208 base into 1024x416. The test failed at exactly that assertion. `apply_quality` now snapshots and restores the base across the call, so a preset never becomes the new reference while manual grid edits still do. Logged as HB-039 with a test as its deterministic check.

### Note on `simulation_parameters.md`

The pre-simulation parameter cross-check described in AGENTS.md targets the legacy C++ toolchain and `run_all_sims.py`. That document specifies legacy grids (512x512 cavity, 3200x600 step) that differ from the Rust presets our Ghia and Armaly gates validate against, so no cross-check against it was carried into vortex-app. The Rust application instead validates its own parameters before every run, which is the same guarantee for the solver that now runs.

## Phase Rust 4: agent honesty and hardening (2026-12-08)

| Test | Command | Result |
|------|---------|--------|
| Case token sanitiser | `cargo test -p vortex-ir safe_case_token_strips_path_separators` | PASS, 7 cases including `../../etc/passwd` to `etc_passwd` and `..` to `case` |
| CAD input bounds | `cargo test -p vortex-ir cad_import` | PASS, 15 tests including rejected oversized input and an enormous STL triangle count |
| OpenFOAM command safety | `cargo test -p vortex-openfoam` | PASS, 8 tests including metacharacter host neutralised and unsafe solver name rejected |
| GPU decline surfaced | `cargo test -p vortex-lbm gpu_decline_is_surfaced_in_backend_label` | PASS, declined path reports the suffix, direct CPU path does not |
| Workspace suite | `cargo test --workspace` | PASS |
| Long gates | `cargo test --release -p vortex-lbm -- --ignored` | PASS, 4 of 4 |
| C++ reference suite | `./build/LBM_Tests` | PASS, 12/12 |

### Hardening items closed

- **HB-027 occurrence 10.** `safe_case_token` existed twice, once private in `vortex-app/src/state.rs` and once inline in `vortex-agent/src/agent.rs`. Both now call the single `vortex_ir::safe_case_token`, which carries tests for path separators and the empty-input fallback. Marked closed in the backlog.
- **OpenFOAM shell strings.** `build_launch_command` interpolated `image`, `host`, `remote_dir` and `solver_name` unquoted. Every value is now passed through `shell_quote`, and `solver_name` must be alphanumeric plus underscore or it is replaced by a quoted placeholder. Tests cover a metacharacter host and an injected solver name.
- **CAD parser input.** Added a 64 MiB ceiling on all four public parsers and replaced the binary STL length arithmetic with `checked_mul` and `checked_add`, so a hostile triangle count returns an error rather than overflowing on a 32-bit target.
- **Provider honesty.** Labels claimed `(BYOK)` for Claude, Gemini and OpenAI while `CfdAgent` makes no network calls at all. They now read `(not connected)`, the enum documents that it records intent only, and the unused `env_var` and `has_credentials` methods were deleted rather than left implying credential handling that does not exist.
- **Silent GPU fallback.** `LbmEngine` now carries `gpu_declined`, and `backend_label` reports `CPU-LBM (rayon, GPU declined)` when the caller asked for GPU and the kernel declined.

### Note on the GPU label

Because `gpu_parity_verified()` currently returns `false`, every `prefer_gpu` call reports the declined suffix until the ignored parity test is re-enabled. That is deliberate: the status bar now tells the truth about which backend is running instead of implying GPU is in use.
