# Rust App Parity Matrix

Last updated: 2026-12-08

## Scope

Approved decisions for the Tauri (`cf-desktop/`) to GPUI (`crates/vortex-app`) cutover:

- The **curated must-have subset** documented here is the deletion bar. Anything not listed as Must is not required to port.
- **Clean data break**: the Rust app reads existing `output/` artifacts directly; no Tauri-era state migration.
- **Feature freeze on Tauri now**. Delete `cf-desktop/` only after a 2 to 4 week beta period with no regressions.
- **macOS only** is the cutover gate. No Windows or Linux support is required for deletion.

## Command Parity

19 Tauri commands verified in `cf-desktop/src-tauri/src/commands.rs`.

| Tauri command | vortex-app equivalent | Status | Gate |
|---------------|----------------------|--------|------|
| run_simulation | `state.rs` run_chunk driven by `app.rs` Run control | **Done** | macOS beta |
| cancel_simulation | `stop_run` plus `LbmEngine` cancel token | **Done** | macOS beta |
| reset_solver | `reset_solver` in state.rs | **Done** | macOS beta |
| get_simulation_status | viewport status line and status bar | **Done** | macOS beta |
| get_solver_log | `console_dock` | **Done** | macOS beta |
| clear_solver_log | `console_dock` Clear button | **Done** | macOS beta |
| get_system_info | `WorkbenchState::system_info` | **Done** | macOS beta |
| read_frame_json | none | Deferred | legacy data, debugging only |
| read_frame_binary | none | Deferred | legacy data, debugging only |
| list_frames | none | Deferred | legacy data, debugging only |
| export_vtk | `export_vtk` in state.rs | Must | results parity |
| get_simulation_plots | none | Deferred | legacy data, debugging only |
| read_plot_image | none | Deferred | legacy data, debugging only |
| run_geometry_simulation | geometry run path (C-grid/O-grid carve-out) | Must | macOS beta |
| run_compressible_simulation | none | Deferred | explicit decision |
| run_sweep | none | Deferred | explicit decision |
| run_gci | none | Deferred | explicit decision |
| log_message | internal IPC | N/A | none |
| log_message_with_emit | internal IPC | N/A | none |

## Workflow Parity

Frontend surface verified in `cf-desktop/src/` mapped to `crates/vortex-app/src/`.

| Tauri frontend component | vortex-app equivalent | Status | Gap note |
|--------------------------|----------------------|--------|---------|
| GeometryEditor.tsx | add circle/rect/polygon/NACA, delete, visibility | Should | move and resize still missing |
| ObstacleTree.tsx | `browser_tree` with visibility and delete | Should | no reorder or per-entity edit |
| FeatureTree.tsx | `browser_tree` feature nodes | Should | feature editing partial |
| GridConfigPanel.tsx | quality presets and validation in `state.rs` | **Done** | grid config needed for runs |
| FlowCanvas.tsx | `viewport_pane` + ViewportRenderer | Must | primary viewer |
| DeckGLFlowCanvas.tsx | none | Deferred | WebGL deck path not ported |
| ConvergencePlot.tsx | none | Deferred | tied to sweep/GCI |
| StaticPlots.tsx | `export_viewport_png` | Must | plot viewing for results parity |
| ReportPlots.tsx | none | Deferred | report polish carve-out |
| LogTerminal.tsx | `console_dock` | Must | log view parity |
| renderer/ (WebGL passes, FrameCache, FrameWorker) | `ViewportRenderer` | Must | FrameCache/FrameWorker not ported |
| utils/binaryFrame.ts (magic `0x4C424D31`) | none | Deferred | legacy data, debugging only |
| utils/naca.ts | `vortex_ir::generate_naca4_points` | Should | NACA input generation |
| config/gridPresets.ts | `vortex_ir::grid` quality presets | **Done** | presets feed grid config |
| config/gridValidation.ts | `vortex_ir::grid::validate_grid` | **Done** | validation before runs |

## Deferred by Decision

Explicit carve-outs, not oversights:

- C-grid/O-grid topology
- Sweep/GCI (`run_sweep`, `run_gci`, ConvergencePlot)
- Compressible runs (`run_compressible_simulation`)
- Report-plot polish (ReportPlots)
- Live BYOK LLM calls (agent drawer runs local only for now)
- Legacy artifact readers (`read_frame_json`, `read_frame_binary`, `list_frames`,
  `get_simulation_plots`, `read_plot_image`, and the `0x4C424D31` binary format).
  The previous solver and its output are treated as legacy: old data is kept for
  debugging only and is never used for analysis, so no reader is built for it.
  This removes the results-parity rows from the deletion gate.

## Deletion Checklist

All items gated before `cf-desktop/` removal:

- [ ] Every Must row in Command Parity verified working in vortex-app on macOS
- [ ] Every Must row in Workflow Parity verified
- [x] README, AGENTS.md, and docs repointed from `cf-desktop/` to `crates/vortex-app`
- [ ] Beta window elapsed with no regressions reported. Beta started 2026-12-08, earliest deletion 2026-12-22, latest 2026-12-29
- [ ] Standalone C++ executables (`LBM_Cavity`, `LBM_Step`, `LBM_OrificePlate`) still build
- [x] `cargo workspace` build and tests green
- [x] CMake build green (solver + Google Test suite)
- [ ] `cf-desktop/` deleted and the `.gitignore`/workspace exclude entry removed in one commit

### Verification status

The Must rows that exist as code (`export_vtk`, `run_geometry_simulation`, `FlowCanvas`,
`StaticPlots`, `LogTerminal`) have been verified by compilation, by unit tests where a
seam exists, and by inspection of the call path. GPUI cannot be exercised headlessly in
this environment, so no one has clicked them in a running application. The first two
checklist items stay unchecked until `cargo run -p vortex-app` is run manually and each
control is confirmed. Do not mark them on inspection alone.
