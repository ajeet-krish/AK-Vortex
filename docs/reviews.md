# AK-Vortex Reviews

Last updated: 2026-12-08

## Phase Rust 0: correctness gate and Tauri freeze (2026-12-08)

Evidence gathered by the orchestrator after the delegated reviewer was slow to produce output. All commands were run locally in the repository root.

| Check | Verdict | Evidence |
|-------|---------|----------|
| Jet colormap convention restored | PASS | crates/vortex-ir/src/field.rs:27 returns Colormap::Jet for VelocityMag and Scalar; crates/vortex-ir/src/lib.rs:48-49 asserts Jet |
| Export path traversal closed | PASS | crates/vortex-app/src/state.rs:14-31 safe_case_token used at lines 445, 482, 509; crates/vortex-agent/src/agent.rs:64-80 sanitizes case.id |
| PINN disclosure honest | PASS | crates/vortex-pinn/src/model.rs:1-9 module doc plus IS_DEMO; crates/vortex-app/src/state.rs:250,253 report "PINN Demo (analytic)" |
| GPU path gated | PASS | crates/vortex-lbm/src/gpu_solver.rs gpu_parity_verified() returns false; parity test at crates/vortex-lbm/src/lib.rs:119-120 is ignored with a reason string |
| CI job added | PASS | .github/workflows/ci.yml added a rust job running cargo build/test --workspace on macOS |
| Tauri freeze notice | PASS | cf-desktop/DEPRECATED.md created, bugfixes only |
| Parity matrix | PASS | docs/rust-parity.md, 83 lines, 19 commands mapped, explicit carve-outs |
| Rust tests | PASS | cargo test --workspace green across all crates, one explicitly ignored parity gate |
| C++ tests | PASS | clean cmake configure and build, ./build/LBM_Tests 12/12 |

### Findings

- High, documented and gated: GPU and CPU LBM physics diverge by RMS 0.024 at 48x48 Re=100. Root cause is boundary-condition ordering in crates/vortex-lbm/src/shaders/d2q9_mrt.wgsl:94-126 versus crates/vortex-lbm/src/cpu_solver.rs:199-207. The GPU backend is disabled via gpu_parity_verified() until the ignored parity test passes. This is a known gate, not a regression.
- Medium, deferred by approved decision: OpenFOAM dictionaries in crates/vortex-openfoam/src/generator.rs:116-126 remain placeholders, snappyHexMeshDict is a comment only. Tracked for Phase Rust 4.
- Medium, deferred by approved decision: crates/vortex-openfoam/src/runner.rs:26-36 builds unquoted shell strings. No execution path is wired into vortex-app yet. Tracked for Phase Rust 4.
- Low: crates/vortex-agent/src/provider.rs:23-38 checks provider API keys via environment variables but makes no network calls. The UI must not imply live BYOK inference. Tracked for Phase Rust 4 disclosure.

### Verdict

PASS for Phase Rust 0 exit. No blocking defects in the changed surface. Two Medium items are explicitly deferred to Phase Rust 4 by the approved plan.

## Phase Rust 0 Security Review (2026-12-08)

| Check | Verdict | Severity | Evidence |
|-------|---------|----------|----------|
| Export path traversal | PASS | none | safe_case_token maps every char outside ASCII alphanumeric, '-' and '_' to '_', then trims leading and trailing '_', so no '/', '\\' or '.' survives. Used at state.rs:445,482,509. |
| Agent export path | PASS | none | agent.rs:64-80 sanitizes case.id; prompt text only drives keyword matching, never path construction. |
| API key handling | PASS | none | provider.rs:23-38 stores only environment variable names; no key value is read into a string or logged. No network calls exist, so UI must not imply live BYOK inference. |
| OpenFOAM shell strings | PASS with deferral | Medium | runner.rs:26-36 builds unquoted shell strings but vortex-app only formats them into a console log at state.rs:493. No process execution path is wired yet. Fix before wiring. |
| CAD parser bounds | PASS | Low | Corrected by delegated security review: crates/vortex-ir/src/cad_import.rs:152-163 validates `bytes.len() >= 84 + tri_count * 50` before the parse loop, so allocations are proportional to the input buffer. No unbounded pre-allocation. Remaining Low: no explicit maximum file size, and the length expression should use checked arithmetic on 32-bit targets. |

Verdict: no Critical or High findings. One Medium shell-string issue is deferred until the runner is wired; two Low items (file-size cap and BYOK disclosure) are tracked for Phase Rust 4.

## Phase Rust 0 delegated review verdict (2026-12-08)

The delegated reviewer returned PASS after the orchestrator completed the review. It confirmed all nine checks and added three Low items:

- Low: crates/vortex-agent/src/agent.rs:64-77 duplicates the sanitizer in crates/vortex-app/src/state.rs:14-31. Promote `safe_case_token` into vortex-ir during Phase Rust 4 (HB-027 occurrence 10).
- Low: the ignored parity gate is not executed by plain `cargo test --workspace`. It stays a manual gate by design; CI documents this.
- Low: CPU fallback after GPU decline is silent. Surface the reason in `SolverTelemetry.backend` during Phase Rust 4.

No Critical or High findings. Phase Rust 0 exit is approved.

## 2026-12-08 - Phase 0: Rust Workspace Post-Implementation Review

Verdict: PASS

| Severity | File:Line | Issue | Fix |
|----------|-----------|-------|-----|
| Low | crates/vortex-agent/src/agent.rs:64-77 | Sanitizer logic duplicated inline from crates/vortex-app/src/state.rs:14-31 (safe_case_token is private to vortex-app) | Move safe_case_token into vortex-ir and reuse in both crates |
| Low | crates/vortex-lbm/src/gpu_solver.rs:39-46 | CPU fallback when auto-LES triggers is silent; user sees no note that GPU was declined | Surface "CPU fallback (LES/ChannelFlow)" in telemetry backend string |
| Low | .github/workflows/ci.yml:46 | New #[ignore] parity gate does not run under plain `cargo test --workspace` | Add a `cargo test --workspace -- --include-ignored` step or document why the gate stays manual |
| Info | cf-desktop/src-tauri/src/plot_gen.rs:113,115 | Comment separator lines use long hyphen runs; AGENTS.md prefers `--` (out of scope, pre-existing) | Cosmetic cleanup during cf-desktop dual-run window |

All checks PASS: colormap default (field.rs:27), test update (lib.rs:47-54), path traversal prevention on all three export paths via safe_case_token (state.rs:14-31, 441-518) and agent out_dir (agent.rs:64-78), GPU guard correctness with CPU fallback (gpu_solver.rs:39-46, lib.rs:18-21), PINN demo disclosure accuracy (model.rs:1-9, state.rs:250-253), CI YAML validity (ci.yml:36-46), deprecation freeze notice (cf-desktop/DEPRECATED.md), and naming/indent conventions.

## Phase Rust 0 Security Review (2026-12-08) -- independent verification

| Check | Verdict | Severity | Evidence |
|-------|---------|----------|----------|
| 1. safe_case_token export paths | PASS | none | crates/vortex-app/src/state.rs:14-31 maps every char outside ASCII alphanumeric, '-', '_' to '_', trims '_', and falls back to "case" on empty (state.rs:26-27 handles empty and all-underscore ids). All three uses (state.rs:446, 483, 510) join the token onto the fixed "output/v2_exports" base. No '/', '\\', ':', or '.' can survive sanitization. No escape path remains. |
| 2. Agent out_dir / prompt injection | PASS | none | crates/vortex-agent/src/agent.rs:64-78 sanitizes case.id with the same char filter and "case" fallback before building "output/v2_exports/{token}_openfoam". Prompt text (lower) is consumed only by contains()/extract_number_after keyword matching (agent.rs:33-91); it never reaches out_dir or any path. |
| 3. API key handling | PASS | Low | crates/vortex-agent/src/provider.rs:23-38 reads env vars only to test non-emptiness (provider.rs:36); values are never stored, formatted, or logged. vortex-app log strings (state.rs:138-140, 203, 475-476, 493-499) carry no key material. Low: UI must not imply live BYOK inference since no network calls exist. |
| 4. OpenFOAM shell command strings | PASS (deferred risk) | Medium (deferred) | crates/vortex-openfoam/src/runner.rs:26-37 interpolates case_dir/image/host/remote_dir/solver_name into shell strings without quoting. Not executed: vortex-app only formats the string into a console log (state.rs:486-499). grep of crates/ shows no Command::new / std::process execution anywhere. Harden (quote/allow-list inputs) in Phase Rust 4 before wiring execution. |
| 5. CAD parser (parse_stl_bytes) bounds | PASS | Low | crates/vortex-ir/src/cad_import.rs:152-163 validates bytes.len() >= 84 + tri_count*50 before the parse loop, so triangle vectors grow only within the supplied buffer (allocation O(input), no untrusted pre-allocation). ASCII branch (cad_import.rs:130-150) allocates O(input). Low: no explicit max file-size/triangle cap; callers must bound file reads, and 84 + tri_count*50 should use checked arithmetic on 32-bit targets. |

Verdict: PASS. No Critical or High findings. Item 5 verdict supersedes the earlier FAIL row in this file: the binary STL path bounds-checks against buffer length before allocating (cad_import.rs:157), so the earlier "unbounded allocation" claim is corrected to PASS (Low). Deferred to Phase Rust 4: shell-string hardening (item 4) before any execution path is wired.

## Phase Rust 1, first slice: cavity physics fix (2026-12-08)

Orchestrator-completed review after delegated reviewers in this session were unreliable. Evidence gathered directly.

| Check | Verdict | Evidence |
|-------|---------|----------|
| Lid BC now matches validated C++ | PASS | crates/vortex-lbm/src/cpu_solver.rs lid block computes rho from all nine populations then sets all nine to feq(i, rho, u_lid, 0), mirroring src/lbm.hpp:184 enforce_lid |
| Wall BCs untouched | PASS | west, east and south equilibrium walls byte-identical to before, so the only delta is the lid |
| No em dashes added | PASS | grep over the changed blocks finds none |
| Ghia gate honest | PASS | crates/vortex-lbm/src/lib.rs:214 enforces 0.05 and the run measures 0.0129 |
| No regression elsewhere | PASS | full cargo suite green, C++ 12/12, no C++ source touched |
| Cancellation token correctness | PASS | crates/vortex-lbm/src/cpu_solver.rs uses Arc<AtomicBool> with Ordering::Relaxed, checked once per timestep, matching the existing divergence check granularity |
| Diagnostic artifact removed | PASS | crates/vortex-lbm/examples/ deleted, confirmed absent in git status |

### Findings

- High, now fixed: the cavity lid boundary condition over-injected momentum, producing a max speed of 0.223 against a lid speed of 0.1 and a worst Ghia error of 1.02. Fixed by adopting the C++ equilibrium-node treatment. This was a real physics defect that would have invalidated any cavity claim in the portfolio.
- Low, open: `SolverTelemetry::residual` is computed once per `step()` call instead of per timestep, so the first call on a fresh solver reports exactly 1.0. Cosmetic for the chunked app usage pattern.
- Low, open: `safe_case_token` is still duplicated between vortex-app/src/state.rs and vortex-agent/src/agent.rs. Deferred to Phase Rust 4 (HB-027, occurrence 10).

### Verdict

PASS for this slice. The Ghia 5 percent acceptance bar now passes at 1.29 percent.

## Phase Rust 1: physics and boundary rework (2026-12-08)

Orchestrator-completed review with delegated verification. Evidence gathered directly from source and from measured runs.

| Check | Verdict | Evidence |
|-------|---------|----------|
| Reynolds convention now per-case | PASS | crates/vortex-ir/src/case.rs ref_length and InletProfile, consumed at crates/vortex-lbm/src/config.rs:119-134 |
| Parabolic inlet matches legacy form | PASS | crates/vortex-lbm/src/cpu_solver.rs uses u_peak * 4 * yy * (h - yy) / h^2, identical to src/lbm.hpp:137 |
| Channel walls are real obstacles | PASS | crates/vortex-lbm/src/config.rs:119-127 marks rows 0 and ny-1 solid for NoSlip, matching src/step.cpp:102-117 |
| Outlet prescribes only incoming directions | PASS | crates/vortex-lbm/src/cpu_solver.rs:370-385 sets directions 3, 6 and 7 from column nx-2 |
| MRT math matches legacy | PASS | moment transform and equilibrium moments in crates/vortex-lbm/src/cpu_solver.rs verified line by line against src/lbm.hpp:202-300 |
| Divergence detected per timestep | PASS | tracking moved inside the loop, so a breaking run stops on the breaking step |
| Residual independent of call size | PASS | tail window of 2000 steps at cpu_solver.rs:97-100 and 259-262 |
| Diagnostic examples removed | PASS | crates/vortex-lbm/examples deleted, absent from git status |
| Rust and C++ suites green | PASS | cargo test --workspace green, four ignored gates pass in release, C++ 12/12 |

### Findings

- High, fixed: the Reynolds reference used obstacle height and inlet peak velocity rather than hydraulic diameter and mean velocity, giving a viscosity about 1.7 times too low. Reattachment measured 4.23 against a benchmark of about 3.0; it now measures 2.542.
- High, fixed: top and bottom channel rows were fluid nodes, so streaming pulled through them. Both rows are now solid obstacles.
- High, fixed: the outlet duplicated column nx-2 instead of letting mass exit.
- High, open: mass is still not conserved at the channel outlet, measured at +13 percent for the step and +55 percent for the orifice over their runs. See docs/tests.md for measurements, failed alternatives and a recommended fix.
- Medium, fixed: `SolverTelemetry::residual` reported exactly 1.0 on the first call from a fresh solver and only detected divergence after a whole call finished.
- Low: `safe_case_token` remains duplicated between vortex-app/src/state.rs and vortex-agent/src/agent.rs. Deferred to Phase Rust 4 (HB-027 occurrence 10).

### Verdict

PASS for the validation gates. Three physics defects were found and fixed by building the gates; one (mass conservation) remains open and is recorded with measurements rather than closed.

## Phase Rust 1b: run control and status (2026-12-08)

| Check | Verdict | Evidence |
|-------|---------|----------|
| Run loop is chunked and interruptible | PASS | crates/vortex-app/src/app.rs start_run detaches a task stepping 50 at a time with a 16 ms timer between chunks |
| Cancel reaches the solver | PASS | crates/vortex-app/src/state.rs end_run calls LbmEngine::request_cancel, forwarded to CpuLbmSolver's per-timestep flag at crates/vortex-lbm/src/lib.rs:50-60 |
| No duplicate actions | PASS | TogglePlayback and WorkbenchState::playing removed; grep for playing returns no matches in the workspace |
| Space key rebound coherently | PASS | crates/vortex-app/src/main.rs binds space to ToggleRun, matching the only run action left |
| Status reflects real state | PASS | console_dock keys off state.running, not the old decorative flag |
| Console bounded | PASS | run_chunk drains console_logs back to 500 lines, so a long run cannot grow it without bound |
| Parity items closed | PASS | run, cancel, status, log, clear and system info rows marked Done in docs/rust-parity.md |
| Tests pass | PASS | two new vortex-app tests, workspace suite green, four long gates green, C++ 12/12 |

### Findings

- Low, fixed: `WorkbenchState::playing` was write-only dead state and `TogglePlayback` duplicated the new run action. Both removed, and the space key now toggles the run.
- Low, open: div-based buttons inherit the existing component convention rather than using semantic button elements. Accessibility of the new controls is therefore limited to what the surrounding pattern provides. Noted for a later pass rather than changed in isolation.
- Information: the GPUI visual layer cannot be exercised headlessly here, so layout of the Run, Cancel, Pause and Clear controls is confirmed by compilation only. The state machine underneath is tested.

### Verdict

PASS. Phase Rust 1b exit criteria met at the state-machine and parity level.

## Phase Rust 3: grid validation, presets and geometry (2026-12-08)

| Check | Verdict | Evidence |
|-------|---------|----------|
| Validation ported with original constants | PASS | crates/vortex-ir/src/grid.rs keeps 305 bytes per node, 1M node-steps per second, 2M and 8M cell thresholds, 50 and 80 percent RAM thresholds, bounds 32 to 4096 |
| Formatters match legacy output | PASS | grid.rs tests assert exact byte and runtime strings against the legacy formatter |
| Invalid grid blocks a run | PASS | begin_run calls report_validation and returns early on errors; state.rs test proves frame_step does not advance |
| Presets do not compound | PASS | after the HB-039 fix, applying High twice yields the same grid; state.rs test covers it |
| Base grid survives manual edits | PASS | set_grid_size refreshes the base, select_case resets it, so presets track the case reference |
| Geometry can be added and removed | PASS | add_polygon added; browser_tree delete removes by id; unknown ids are a no-op |
| Polygon works end to end | PASS | GeometryKind::Polygon is rasterised in vortex-lbm config.rs, labelled in vortex-ir geometry.rs, and drawn at vortex-render viewport.rs:160 |
| GPUI interactive element correctness | PASS | name and delete controls both carry `.id(...)`, which is what makes them `StatefulInteractiveElement` and therefore provides `on_click` |
| Tests and gates green | PASS | workspace suite, 4 long gates, C++ 12/12 |

### Findings

- High, fixed (HB-039): `apply_quality` compounded because `set_grid_size` refreshed the base it read from. Caught by `quality_presets_are_idempotent`. Deterministic check now in place.
- Medium, fixed: the geometry row had no delete affordance at all, because the whole row was a single click target for visibility. The row is now split into a name control and a delete control, each with its own id.
- Low, open: geometry still has no move or resize, so a placed obstacle can only be deleted and re-added. Listed as a Should gap in the parity matrix rather than silently closed.
- Information: `simulation_parameters.md` is not cross-checked by the Rust app because it documents the legacy toolchain, which is debugging-only by decision. Recorded in docs/tests.md.

### Verdict

PASS for the three Must rows (GridConfigPanel, gridPresets, gridValidation). Geometry editing is partially closed with add, delete and visibility, while move and resize remain open.

## Phase Rust 4: agent honesty and hardening (2026-12-08)

| Check | Verdict | Evidence |
|-------|---------|----------|
| Single case-token implementation | PASS | vortex-ir case.rs:59 owns `safe_case_token`, re-exported at lib.rs:13; state.rs imports it with 3 call sites, agent.rs with 1; no local copy remains |
| Path traversal still closed | PASS | shared function has tests for `../../etc/passwd`, `..`, `///` and empty input |
| OpenFOAM command quoting | PASS | runner.rs shell_quote applies to dir, image, host, remote_dir and destination; is_safe_solver_name gates solver_name |
| Nested quoting correct | PASS | bash -lc and ssh each receive one single-quoted argument built from a second shell_quote layer; tests assert the rendered string |
| CAD input bounded | PASS | cad_import.rs MAX_INPUT_BYTES guards all four public parsers; binary STL length uses checked_mul and checked_add |
| Provider labels honest | PASS | provider.rs labels read `(not connected)`; enum doc states no network calls exist; env_var and has_credentials deleted with grep confirming no callers |
| Drawer no longer claims BYOK | PASS | agent_drawer.rs comment now describes provider status rather than a BYOK selector |
| GPU fallback reported | PASS | LbmEngine carries gpu_declined; backend_label reports the declined suffix; test covers both paths |
| Tests and gates green | PASS | workspace suite, 4 long gates, C++ 12/12 |

### Findings

- Low, fixed: `safe_case_token` was duplicated across two crates (HB-027 occurrence 10). Now a single tested implementation in vortex-ir; backlog entry marked closed.
- Low, fixed: `build_launch_command` produced unquoted shell text. Now quoted and validated, with tests for a metacharacter host and an injected solver name.
- Low, fixed: the binary STL length expression used unchecked arithmetic that could overflow on a 32-bit target.
- Low, fixed: three provider labels claimed BYOK while no network call exists, and `has_credentials` implied credential handling that was never wired.
- Low, fixed: a declined GPU was reported as plain CPU, so a user who asked for GPU never learned it was declined.
- Information: the status bar will now read `CPU-LBM (rayon, GPU declined)` everywhere until the ignored parity test passes and `gpu_parity_verified()` returns true. That is the intended honest state, not a regression.

### Verdict

PASS. All five deferred hardening items from the plan are closed, and no new defects were introduced.
