# AK-Vortex 3.0: Architecture & Phased Roadmap

**Status:** Proposed (Pending Phase 0 Kickoff)  
**Target Stack:** Pure Rust + `wgpu` GPU Compute (Metal / Vulkan / DX12) + Python Post-Processing + Three.js Web Report  
**Companion Solver:** [CrucibleFEA](https://github.com/ajeet-krish/Crucible-FEA) (2D/3D Structural, Thermal, & Modal FEA)

---

## 1. Executive Vision & Strategic Pivot

AK-Vortex 1.x and 2.x proved the 2D Lattice Boltzmann Method (LBM) physics core, benchmarked classic academic flows (Ghia cavity, Armaly step, Blasius flat plate, ISO 5167 orifice), and explored a native GPUI desktop application (`crates/vortex-app`). However, maintaining a custom desktop GUI, interactive 2D sketcher, and multi-backend orchestration creates significant UI overhead without advancing 3D CFD capability or producing shareable engineering deliverables.

Meanwhile, **CrucibleFEA** demonstrated a much higher-impact engineering format: a lean C++ solver + CLI driven by real 3D CAD geometry, backed by a comprehensive Verification & Validation (V&V) scorecard, 300-DPI publication charts, an interactive Three.js 3D viewer, and six real-world aerospace/space/robotics hardware case studies published on a static report website.

**AK-Vortex 3.0** pivots back to a **pure-solver + CLI + publication-grade report website** architecture. Every engineering hour goes into 3D CFD physics, GPU performance, CAD ingestion, V&V rigor, and coupled multiphysics with CrucibleFEA.

### Locked-In Architectural Decisions

| Decision | Choice | Rationale |
| :--- | :--- | :--- |
| **Primary Deliverable** | Pure solver library + `vortex-cli` + static GitHub Pages report website | Eliminates UI maintenance tax; maximizes shareability for aerospace/engineering review. |
| **Core Tech Stack** | Pure Rust + `wgpu` GPU compute (Apple Silicon Metal primary, Vulkan/DX12 portable) | Retains `vortex-ir` and `vortex-lbm`; `wgpu` compute shaders provide the memory bandwidth needed for $10^7+$ cell 3D LBM grids. |
| **Repository Lean-Out** | Archive/remove `src/` (C++20), `cf-desktop/` (Tauri), `vortex-app`, `vortex-agent`, `vortex-render`, `vortex-pinn`, `vortex-openfoam` | Keeps the codebase focused on solver physics, CLI execution, and web reporting. Existing 2D V&V results remain as the Tier 1 Verification suite. |
| **High-Mach / Compressible** | Build 3D incompressible LBM (`vortex-lbm`, $Ma < 0.3$) first; add dedicated 3D FVM compressible Euler/NS (`vortex-compressible`) in Phase 4 | Avoids stability and memory penalties of compressible LBM; HLLC/AUSM+ FVM handles supersonic/hypersonic shocks cleanly. |
| **Multiphysics Goal** | One-way aero-structural Fluid-Structure Interaction (FSI) from AK-Vortex to CrucibleFEA | Bridges custom 3D CFD surface pressure loads directly onto CrucibleFEA 3D T10 structural meshes on a shared CAD part. |

---

## 2. Target Workspace Architecture (Post-Phase 0)

After Phase 0 cleanup, the repository is organized as a lean, solver-first Cargo workspace paired with a reproducible CAD, case-config, and Python/Three.js reporting pipeline:

```text
AK-Vortex/
├── Cargo.toml                  # Lean workspace: vortex-ir, vortex-lbm, vortex-compressible, vortex-cli
├── crates/
│   ├── vortex-ir/              # Solver-agnostic 2D/3D CaseDocument, STL/STEP geometry, BCs, VTK & FSI schemas
│   ├── vortex-lbm/             # Pure-Rust wgpu GPU 2D/3D LBM (D2Q9, D3Q19/D3Q27, MRT/Cumulant, LES, Bouzidi/IBM)
│   ├── vortex-compressible/    # (Phase 4) wgpu GPU 3D FVM compressible Euler/NS (HLLC/AUSM+, MUSCL, RK2/RK3)
│   └── vortex-cli/             # Headless CLI (vortex run, validate, export-web, export-fsi)
├── cad/                        # Parametric 3D CAD sources (.geo, .step, .stl) for all 3D case studies
├── cases/                      # Declarative TOML/JSON case configs for 2D/3D V&V benchmarks & hardware studies
├── scripts/
│   ├── postprocess_3d.py       # 300-DPI Matplotlib publication plots (Cp, polars, wakes, GCI, scorecard)
│   ├── convert_for_web.py      # Converts .vtu/.vtp solver output into compressed Three.js web assets
│   └── map_fsi_to_crucible.py  # Conservative area-weighted/RBF surface pressure mapper to CrucibleFEA T10 faces
└── docs/                       # Crucible-style light/dark V&V report website + Three.js 3D viewer
```

### Crate Responsibilities

- **`crates/vortex-ir`**: Defines `CaseDocument` (2D/3D domain extents, resolution, fluid properties, solver backend, boundary patches), watertight `.stl` mesh loading (with `.step` tessellation helper), VTK XML (`.vtu` volume, `.vtp` surface) writers, and the `fsi_surface_loads.json` handoff contract.
- **`crates/vortex-lbm`**: Implements both `rayon` CPU reference kernels (for unit testing and small 2D/3D parity checks) and `wgpu` WGSL compute shaders (SoA memory layout with A-A or pull-push streaming to minimize VRAM footprint on Apple Silicon unified memory). Supports D2Q9, D3Q19/D3Q27, MRT/Cumulant collision, WALE/Smagorinsky LES with log-law wall modeling, watertight STL voxelization with sub-grid Bouzidi/IBM wall distances, and 3D surface $C_p$, $C_L$, $C_D$, and moment integration.
- **`crates/vortex-compressible`** *(Phase 4)*: Dedicated `wgpu` 3D structured/Cartesian-cut-cell Finite-Volume solver for compressible Euler and Navier-Stokes flows ($Ma > 0.3$), using HLLC/AUSM+ Riemann fluxes, second-order MUSCL reconstruction with TVD limiters, and RK2/RK3 time stepping.
- **`crates/vortex-cli`**: Single entry point for batch runs, automated V&V suite execution, GCI sweeps, web asset export, and FSI load export.

---

## 3. Verification & Validation (V&V) Framework & Master Accuracy Scorecard

Before trusting any solver on complex 3D hardware, every numerical module must pass analytical and experimental benchmarks, culminating in an automated **Master Accuracy Scorecard** (`vv_master_scorecard.png`) modeled directly on CrucibleFEA.

### Tier 1: 2D Verification (Preserved & Parity-Checked in `vortex-lbm`)

| Benchmark | Reynolds Number | Reference Standard | Target Metric |
| :--- | :--- | :--- | :--- |
| Lid-Driven Cavity | $Re = 100, 400, 1000$ | Ghia et al. (1982) | Centerline $u(y), v(x)$ profiles, $u_{\max}$ (< 1.5% error) |
| Circular Cylinder | $Re = 20, 40, 100, 200$ | Mei et al. / Williamson | $C_d$, Strouhal number $St$, recirculation length |
| Backward-Facing Step | $Re = 100, 400$ | Armaly et al. (1983) | Primary reattachment length $X_r/H$ (< 4% error) |
| Blasius Flat Plate | $Re = 500, 1000, 2000$ | Blasius boundary layer | Skin-friction $C_f$ scaling ($Re^{-1/2}$) |
| Orifice Plate | $Re = 100$ | ISO 5167 | Pressure loss coefficient across 1p1h/1p3h/2p/3p |

### Tier 2: 3D Incompressible Benchmarks (`vortex-lbm` D3Q19/D3Q27)

| Benchmark | Regime / Reynolds | Reference Standard | Target Metric |
| :--- | :--- | :--- | :--- |
| 3D Cubic Lid-Driven Cavity | $Re = 100, 400, 1000$ | Ku et al. (1987); Albensoeder & Kuhlmann (2005) | Mid-plane $u(z), w(x)$ centerlines & 3D end-wall secondary vortices |
| 3D Sphere Drag Curve | $Re = 20, 100, 300, 1000$ | Morrison / Schiller-Naumann; Tomboulides & Orszag | $C_d(Re)$ curve (< 5% error), separation angle $\theta_s$, wake shedding |
| 3D Turbulent Channel / Square Duct | $Re_\tau = 180$ to $395$ | Moser et al. (1999) DNS / Log-law | Mean velocity profile $u^+(y^+)$ validating WALE LES + wall model |
| 3D Ahmed Body (25 deg Slant) | $Re_H \approx 7.68 \times 10^5$ (scaled) | Lienhart & Becker (2003) | $C_d$, rear slant C-pillar vortices, wake centerline velocity recovery |

### Tier 3: 3D Compressible Benchmarks (`vortex-compressible`, Phase 4)

| Benchmark | Regime | Reference Standard | Target Metric |
| :--- | :--- | :--- | :--- |
| Sod Shock Tube (1D/3D) | $Ma \approx 1.5$ | Exact Riemann solution (Sod 1978) | Shock speed, contact discontinuity, rarefaction fan density/pressure |
| Supersonic Wedge / Cone | $Ma = 2.0$ to $3.0$ | $\theta$-$\beta$-$M$ oblique shock / Taylor-Maccoll | Shock angle $\beta$, post-shock pressure ratio $p_2/p_1$ (< 2% error) |
| Converging-Diverging Nozzle | Transonic / Supersonic | Quasi-1D isentropic + normal shock | Throat $Ma = 1.0$, shock jump location & pressure recovery |

### Automated Quality Gates

- **Unit & Kernel Parity Tests:** CPU `rayon` vs. GPU `wgpu` numerical parity (mass conservation, momentum conservation, Poiseuille analytical profile, Bouzidi curved-wall force balance).
- **Grid Convergence Index (GCI):** 3-level mesh refinement ($h_1 < h_2 < h_3$) with Roache GCI uncertainty bars reported on flagship cases.

---

## 4. Flagship 3D Hardware Case Studies

To match CrucibleFEA's real-world hardware depth, AK-Vortex 3.0 targets **five flagship 3D studies** spanning Aerospace/UAV, Automotive/Motorsport, Turbomachinery/Propulsors, Thermal/Cooling, and High-Mach Compressible flow:

1. **Aerospace / UAV: 3D Swept UAV Wing with Winglet**
   - **Geometry:** Parametric NACA airfoil lofted with sweep, taper, and blended winglet (`.step` -> watertight `.stl`).
   - **Analysis:** Angle-of-attack sweep ($\alpha = 0^\circ$ to $12^\circ$), $C_L$, $C_D$, and $L/D$ polar, spanwise lift distribution vs. elliptical loading, tip vortex Q-criterion visualization, and chordwise $C_p$ slices.
2. **Automotive / Motorsport: Rear Wing Assembly with Endplates & DRS Flap**
   - **Geometry:** Dual-element cambered rear wing with slotted flap and contoured endplates (DRS closed vs. DRS open configurations).
   - **Analysis:** Downforce ($-C_L$) vs. drag ($C_D$) trade-off, slot-gap jet acceleration, endplate tip-vortex suppression, and wake total-pressure deficit profiles.
3. **Turbomachinery / Propulsors: 3D Ducted Fan Shroud / S-Duct Diffuser**
   - **Geometry:** Axisymmetric bellmouth shroud with stator struts (or 3D aerospace S-duct intake).
   - **Analysis:** Static pressure recovery coefficient $C_{pr}$, outlet flow distortion index, boundary-layer separation control, and internal streamline topology.
4. **Thermal / Cooling: 3D Finned Robotics Actuator Housing or Micro-Channel Cold Plate**
   - **Geometry:** Multi-channel pin-fin / straight-fin cold plate or finned actuator shell under forced airflow/coolant.
   - **Analysis:** Channel-to-channel flow maldistribution, total pressure drop $\Delta P$, surface wall shear distribution, and optional passive scalar / D3Q7 thermal convection effectiveness.
5. **High-Mach / Compressible (Phase 4): Hypersonic Titanium Grid Fin or Supersonic Rocket Fairing**
   - **Geometry:** 3D lattice grid fin (shared directly with CrucibleFEA's titanium grid fin model) or supersonic payload fairing/nozzle.
   - **Analysis:** Bow/oblique shock standoff, Mach number contours, cell-to-cell shock interactions, and surface pressure load distribution across the lattice.

---

## 5. CrucibleFEA + AK-Vortex One-Way FSI Bridge

The long-term multiphysics milestone is running **AK-Vortex (CFD)** and **CrucibleFEA (FEA)** on the **exact same 3D CAD component**, using CFD surface pressure loads to drive structural deflection and Von Mises stress analysis.

### Standardized Surface-Load Handoff Contract (`fsi_surface_loads.json` / `.vtp`)

1. **Shared CAD & Coordinate Frame:** Both solvers ingest geometry derived from the exact same `.step` file in SI units (meters, Pascals, Newtons).
2. **CFD Surface Export (`vortex export-fsi`):**
   - Exports watertight surface triangles: centroid $(x, y, z)$, outward unit normal $\mathbf{n} = (n_x, n_y, n_z)$, face area $A_i$.
   - Exports time-averaged static pressure $p(\mathbf{x})$, gauge pressure $\Delta p = p - p_\infty$, RMS pressure fluctuation $p_{\text{rms}}(\mathbf{x})$, and wall shear stress $\boldsymbol{\tau}_w(\mathbf{x})$.
3. **Conservative Surface Mapper (`scripts/map_fsi_to_crucible.py`):**
   - Maps CFD surface pressures onto CrucibleFEA's quadratic `T10` boundary element faces using nearest-patch / RBF conservative interpolation.
   - Verifies global force and moment balance between the CFD surface integral and the mapped FEA Neumann load vector:
     $$\frac{\|\mathbf{F}_{\text{FEA}} - \mathbf{F}_{\text{CFD}}\|}{\|\mathbf{F}_{\text{CFD}}\|} < 1\%$$
4. **FEA Structural Solve:** CrucibleFEA solves for displacement $\mathbf{u}$, Von Mises stress $\sigma_{\text{vM}}$, and Factor of Safety under the real aerodynamic pressure field.

### Candidate Hero Components (Final Selection Before Phase 5)

- **Candidate A: Hypersonic Titanium Grid Fin** (already modeled in CrucibleFEA; pairs `vortex-compressible` supersonic/hypersonic surface pressure loads directly onto CrucibleFEA's titanium lattice).
- **Candidate B: 3D UAV Wing** (pairs `vortex-lbm` subsonic lift/pressure distribution onto a CrucibleFEA wingbox/spar structural model).
- **Candidate C: Motorsport Rear Wing with DRS Flap** (pairs `vortex-lbm` downforce pressure maps in DRS open/closed states onto CrucibleFEA endplate and mount brackets).

---

## 6. Crucible-Style Report Website & Visualization Specification

All deliverables converge on a static GitHub Pages website under `docs/` matching CrucibleFEA's visual and technical standard:

- **300-DPI Publication Plots (`scripts/postprocess_3d.py`):**
  - Scientific colormaps (`turbo`/`viridis` for velocity magnitude and Mach, `RdBu_r` for $C_p$ and vorticity).
  - Chordwise/spanwise $C_p$ distributions, $C_L/C_D$ polars, wake velocity deficit profiles, GCI log-log convergence plots, and the Master Accuracy Scorecard.
- **Interactive 3D Web Viewer (`docs/assets/js/`):**
  - Pure ES6+ Three.js WebGL viewer (no build step) supporting 3D surface $C_p$ contours, interactive X/Y/Z slice planes, 3D streamlines, and Q-criterion vortex cores.
- **Light/Dark Engineering Report Pages:**
  - Dedicated HTML report per case study with executive plain-English summary, setup/mesh table, KaTeX governing equations, 300-DPI figures, and embedded Three.js 3D viewer.

---

## 7. Phased Execution Roadmap

### Phase 0: Repo Reset & CLI Foundation
- Archive or remove legacy C++ `src/`, frozen Tauri `cf-desktop/`, GPUI `crates/vortex-app`, `crates/vortex-agent`, `crates/vortex-render`, `crates/vortex-pinn`, and `crates/vortex-openfoam`.
- Slim `Cargo.toml` to `vortex-ir`, `vortex-lbm`, and a new `crates/vortex-cli`.
- Preserve existing 2D V&V pages/assets in `docs/` as the Tier 1 Verification suite and confirm `vortex-lbm` passes all 2D parity tests via `vortex-cli`.

### Phase 1: 3D GPU LBM Core (`vortex-lbm` D3Q19/D3Q27)
- Implement 3D lattice constants, SoA GPU buffer layout, and WGSL compute shaders (A-A or pull-push streaming) for D3Q19 (and optional D3Q27).
- Add 3D MRT/Cumulant collision, WALE/Smagorinsky LES subgrid turbulence, and 3D boundary conditions (velocity inlet, convective/pressure outlet, symmetry, free-slip, no-slip).
- Add native VTK `.vtu` 3D volume export and CPU-vs-GPU parity unit tests.

### Phase 2: 3D CAD Ingestion & 3D V&V Suite
- Implement watertight `.stl` voxelizer + sub-grid ray/distance computation for curved Bouzidi / Immersed Boundary walls.
- Implement 3D aerodynamic force/moment integration ($C_L, C_D, C_M$) and surface $C_p$ extraction to `.vtp` / JSON.
- Run and validate all Tier 2 3D benchmarks (3D cubic cavity, 3D sphere drag curve, 3D turbulent channel/duct, 3D Ahmed body) with GCI sweeps and generate the Master Accuracy Scorecard.

### Phase 3: Flagship 3D Subsonic Hardware Studies & Report Website
- Model parametric 3D CAD geometries in `cad/` for the subsonic hardware studies (UAV Wing w/ Winglet, Rear Wing w/ DRS, Ducted Fan/Diffuser, Finned Cooling/Cold Plate).
- Run production GPU simulations via `vortex-cli`, generate 300-DPI Matplotlib publication figures, build the Three.js 3D web viewer, and launch the Crucible-style light/dark report website.

### Phase 4: 3D Compressible FVM Module (`vortex-compressible`)
- Implement `crates/vortex-compressible` with `wgpu` 3D FVM Euler/NS kernels (HLLC/AUSM+ Riemann solver, MUSCL reconstruction, RK2/RK3).
- Validate against Tier 3 compressible benchmarks (Sod shock tube, supersonic wedge/cone, converging-diverging nozzle).
- Run the flagship high-Mach hardware case study (Hypersonic Titanium Grid Fin or Supersonic Fairing/Nozzle) and add it to the report website.

### Phase 5: AK-Vortex + CrucibleFEA Hero One-Way FSI Study
- Implement `vortex export-fsi` and `scripts/map_fsi_to_crucible.py` with automated force/moment balance verification (< 1% discrepancy).
- Run the coupled structural analysis in CrucibleFEA on the selected hero component using real AK-Vortex aerodynamic pressure loads.
- Publish the joint multiphysics case study report cross-linking AK-Vortex and CrucibleFEA.
