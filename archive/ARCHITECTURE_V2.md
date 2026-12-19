# AK-Vortex 2.0 Architecture (`ARCHITECTURE_V2.md`)

> **Historical document.** This describes AK-Vortex 2.0. The GPUI desktop crates named here (`vortex-app`, `vortex-render`, `vortex-pinn`, `vortex-openfoam`, `vortex-agent`) were removed in AK-Vortex 3.0 and archived under git tag `archive/v2-desktop-and-cpp`. The current workspace is the pure-Rust `crates/vortex-ir`, `crates/vortex-lbm`, `crates/vortex-compressible`, and `crates/vortex-cli`, plus the `web/` report SPA built into `docs/`. See `README.md` and `docs/ROADMAP_V3.md`.

## 1. Overview & Motivation
AK-Vortex 1.x proved the D2Q9 LBM solver, validation benchmarks (Ghia cavity, Armaly step, Blasius flat plate, ISO 5167 orifice, urban canyon), and PyTorch Fourier-PINN surrogates. However, the desktop stack (`Tauri + C++ FFI + disk JSON/binary IPC + Python matplotlib subprocess`) hit architectural limits:
- Global mutable C++ state (`NX`, `NY`, `g_case`, `g_use_les`) prevented concurrent cases and safe agent-driven parameter sweeps.
- Disk/IPC round-trips and Python subprocesses added latency to visualization and reporting.
- `GeometryEditor` lacked 3D CAD import (STL/STEP/SVG/DXF) and per-edge/per-face boundary condition assignment.

AK-Vortex 2.0 migrates to a **100% Pure Rust Native** Cargo workspace built on **GPUI** (Zed's GPU-accelerated UI framework) and **`wgpu`** (Metal/Vulkan/DX12), using a solver-agnostic Intermediate Representation (`vortex-ir`) that drives three pluggable simulation engines.

## 2. Cargo Workspace Layout

```text
crates/
├── vortex-ir/        # Solver-agnostic Case, Geometry (STL/STEP/SVG/DXF/NACA), BCs, Mesh, Field IR
├── vortex-lbm/       # Pure-Rust GPU-first LBM (wgpu WGSL compute: D2Q9/D3Q19, MRT, LES, compressible) + rayon CPU fallback
├── vortex-openfoam/  # OpenFOAM case generator (0/, constant/, system/), Docker/OrbStack + Remote SSH runner, VTU parser
├── vortex-pinn/      # In-process ONNX surrogate runner (ort) for <100ms parametric sweeps & solver warm-start
├── vortex-agent/     # Navier-style CFD Agent loop: BYOK LLM (Claude/Gemini/OpenAI/Ollama), typed tool registry
├── vortex-render/    # Zero-copy wgpu 2D/3D viewport (contours, streamlines, 3D slices/iso-surfaces, gizmo, PNG/VTK export)
└── vortex-app/       # GPUI native desktop shell (SolidCraft Hybrid Shell + Navier Agent Drawer + live residual plots)
```

*Note:* Legacy `src/` (C++20) and `cf-desktop/` (Tauri v2) remain untouched in the repository until full parity is reached; `cf-desktop/src-tauri` is excluded from the root `[workspace]`.

## 3. Solver-Agnostic IR (`vortex-ir`)
Every simulation case is represented by a serializable `CaseDocument`:
- **Domain & Grid:** `Dimension::D2 | D3`, `DomainGrid { nx, ny, nz, lx, ly, lz }`.
- **Geometry:** `Vec<GeometryEntity>` supporting `Circle`, `Rectangle`, `Polygon`, `NacaAirfoil`, and external `MeshFile` (`STL`, `STEP`, `SVG`, `DXF`).
- **Boundary Conditions:** `Vec<BoundaryCondition>` assigning `VelocityInlet`, `PressureOutlet`, `NoSlipWall`, `SlipWall`, `Symmetry`, `MovingWall`, or `HeatFlux` per named patch/edge/face.
- **Physics & Backend:** `FluidParams` (`reynolds`, `mach`, `gamma`, `t_ref`, `u_inflow`) and `SolverBackend::GpuLbm | OpenFoam | PinnSurrogate`.

## 4. Pluggable Dual-Engine + Surrogate Strategy
1. **Native Rust GPU-LBM (`vortex-lbm`):** `wgpu` WGSL compute shaders execute collide/stream directly on GPU storage buffers, writing velocity/pressure/vorticity textures for zero-copy 60fps rendering. A `rayon` CPU backend provides deterministic validation and fallback.
2. **OpenFOAM Adapter (`vortex-openfoam`):** Translates `CaseDocument` into `0/`, `constant/`, and `system/` dictionaries (`snappyHexMeshDict`, `controlDict`, `fvSchemes`, `fvSolution`), executes via local Docker/OrbStack or Remote SSH, and streams residuals and VTU fields back to `vortex-render`.
3. **PINN Surrogate (`vortex-pinn`):** Loads exported `.onnx` models via `ort` for sub-100ms parametric exploration, autograd sensitivity maps, and LBM/OpenFOAM warm-starting.

## 5. Navier-Style CFD Agent (`vortex-agent`)
The agent operates via a typed tool registry over `CaseDocument`:
- `inspect_case`, `edit_geometry`, `set_boundary_condition`, `set_physics`
- `run_solver`, `check_residuals`, `diagnose_divergence`, `run_parameter_sweep`
- `render_field`, `export_report`
Supports BYOK providers (Claude, Gemini, OpenAI, and local Ollama).

## 6. Phased Migration Plan
- **Phase 1 (Completed):** Lock `DESIGN.md` + `ARCHITECTURE_V2.md`, scaffold Cargo workspace (`vortex-ir`, `vortex-render`, `vortex-app`), build the SolidCraft Hybrid Shell in GPUI with `wgpu` viewport, colormaps, camera controls, `Cmd+K` palette, and `Cmd+J` Navier Agent drawer.
- **Phase 2 (Completed):** Implement `vortex-lbm` (`wgpu` WGSL + `rayon` fallback) and validate against cavity and cylinder benchmarks with live viewport integration.
- **Phase 3 (Completed):** Add STL/SVG/DXF/STEP CAD import, interactive geometry/BC editing, and native PNG export.
- **Phase 4 (Completed):** Implement `vortex-openfoam` (case generator, Docker/OrbStack + SSH runner, residual log parser) and VTK structured-points interop.
- **Phase 5 (Completed):** Wire `vortex-pinn` Fourier-PINN surrogate inference and `vortex-agent` Navier-style BYOK CFD Agent tool loop into `vortex-app`.
