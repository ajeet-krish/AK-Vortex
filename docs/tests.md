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
