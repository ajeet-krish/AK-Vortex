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

## Phase Rust 1, first slice (2026-12-08)

| Test | Command | Result |
|------|---------|--------|
| Reference case CPU run gate | `tests::reference_cases_run_stably_on_cpu` | PASS, cylinder, step and orifice each ran 150 CPU LBM steps with no divergence and finite fields |
| Workspace suite | `cargo test --workspace` | PASS, 6 suites green; vortex-lbm 5 passed and 1 ignored parity gate |

Note: this slice establishes that the three reference cases run stably through the Rust CPU solver. Quantitative agreement with Ghia, Armaly and ISO 5167 remains a Phase Rust 1 acceptance gate and is not yet proven.
