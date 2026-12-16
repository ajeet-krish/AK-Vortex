# Motorsport Swan-Neck GT Rear Wing: One-Way FSI Trade Study

**Solvers:** AK-Vortex 3.0 (`wgpu` Metal 3D D3Q19 LBM-LES) + Crucible-FEA (3D Quadratic Tet10 Linear Static)  
**Load Case:** 200 km/h (`U_inf = 55.6 m/s`, sea-level air `rho = 1.225 kg/m^3`, `q_inf = 1893.53 Pa`)  
**Domain:** Half-span (`Y >= 0`, `b/2 = 0.70 m`) with `Y = 0` symmetry; full-wing loads doubled (`2x`).

---

## 1. Executive Summary & Design Takeaways

This study couples **AK-Vortex 3.0** (GPU-accelerated 3D D3Q19 Lattice Boltzmann LES) with **Crucible-FEA** (2nd-order Tet10 structural FEA) via a conservative surface-pressure mapper to evaluate four controlled GT swan-neck rear wing variants (`V1`--`V4`):

1. **Top-mounted swan-neck keeps the suction surface clean:** Midspan (`Y = 0`) and pylon-station (`Y = +/-pylon_spacing/2`) velocity slices confirm uninterrupted lower-surface flow acceleration without lower-mount wake blockage.
2. **Wide-stance pylons (`V3`, `980 mm` vs. `680 mm`) cut wingtip deflection by 36% and pylon stress by 17%:** Moving the pylons outboard reduces the wingtip cantilever (`0.60 mm -> 0.38 mm`) and lowers nominal 6061-T6 swan-neck arch stress (`5.86 MPa -> 4.88 MPa`, raising Safety Factor from `47.1` to `56.5`) while achieving the highest aerodynamic efficiency (`L/D = 3.20`).
3. **High-load 12 deg AoA + 12 mm Gurney flap (`V4`) boosts downforce by +26.4% (`269.4 N -> 340.4 N`):** Downforce-to-mass rises from `18.5 N/kg` (`V1`) to `23.3 N/kg` (`V4`) with only a `1.9%` `L/D` efficiency drop (`3.15 -> 3.09`), while peak wingtip deflection stays at `0.62 mm` (`< 0.1%` of half-span) and pylon nominal stress stays at `6.91 MPa` (`SF = 40.0`).
4. **One-way FSI validity confirmed across all four variants:** Peak vertical deflection remains `< 0.62 mm` (well below the `1--2%` half-span threshold of `7--14 mm`) and wingtip torsional twist stays `<= 0.11 deg` (`< 0.5 deg` threshold), confirming negligible aeroelastic feedback.

---

## 2. Master Comparison Table (Full-Wing, 200 km/h)

| Metric | `V1` Swept Baseline | `V2` Straight Track | `V3` Wide Stance | `V4` High-Load Gurney |
| :--- | :---: | :---: | :---: | :---: |
| **Center / Tip Chord (mm)** | 260 / 230 | 260 / 260 | 260 / 230 | 260 / 230 |
| **Tip Sweep / AoA / Gurney** | 35 mm / 8 deg / 0 | 0 mm / 8 deg / 0 | 35 mm / 8 deg / 0 | 35 mm / 12 deg / 12 mm |
| **Pylon Spacing (mm)** | 680 | 680 | 980 | 680 |
| **Projected Planform `S_ref` (m^2)** | 0.350 | 0.364 | 0.350 | 0.350 |
| **Assembly Mass (kg, solid CFRP + Al)** | 14.55 | 15.43 | 14.57 | 14.60 |
| **Full-Wing Downforce `-F_z` (N)** | **269.4** | **271.9** | **267.7** | **340.4** |
| **Full-Wing Drag `+F_x` (N)** | 85.5 | 85.2 | 83.7 | 110.2 |
| **Planform `C_L` / `C_D`** | 0.406 / 0.129 | 0.394 / 0.124 | 0.404 / 0.126 | 0.514 / 0.166 |
| **`C_L * S_ref` / `C_D * S_ref` (m^2)** | 0.142 / 0.045 | 0.144 / 0.045 | 0.141 / 0.044 | 0.180 / 0.058 |
| **Efficiency `L/D`** | 3.15 | 3.19 | **3.20** | 3.09 |
| **FSI Downforce Map Error (%)** | 1.97% | 2.31% | 2.10% | 1.53% |
| **FSI Drag Map Error (%)** | 11.70% | 8.74% | 12.50% | 12.78% |
| **Peak Wingtip Deflection (mm)** | 0.60 | 0.61 | **0.38** | 0.62 |
| **Midspan `Y=0` Deflection (mm)** | 0.42 | 0.49 | 0.45 | 0.44 |
| **Wingtip Twist (deg)** | -0.10 | -0.11 | -0.08 | -0.10 |
| **Al Pylon Nominal Stress (MPa)** | 5.86 | 6.45 | **4.88** | 6.91 |
| **Al Pylon Global Peak Stress (MPa)** | 19.75 | 21.69 | 16.42 | 20.85 |
| **Yield Safety Factor (`276 / sigma_nom`)** | 47.1 | 42.8 | **56.5** | 40.0 |
| **Downforce-to-Mass Ratio (N/kg)** | 18.51 | 17.62 | 18.37 | **23.32** |
| **One-Way FSI Valid (`<14 mm, <0.5 deg`)** | Yes | Yes | Yes | Yes |

![Master V1-V4 FSI Comparison](assets/gt_wing_fsi/gt_wing_master_comparison.png)

---

## 3. Methodology & Modeling Assumptions

### 3.1 CAD Preparation (SolidCraft -> Gmsh OpenCASCADE)
- **CFD Wall Defeaturing:** Using SolidCraft (`solidcraft-cli`), the 4x M8 foot bolt holes, 2x clevis through-holes, and narrow U-channel slot cuts were suppressed and all 9 bodies were boolean-unioned into a single watertight solid (`<variant>_cfd_wall_clean.step`, 1 closed `MANIFOLD_SOLID_BREP`, 0 open shells).
- **Half-Span Symmetry:** Gmsh (`4.15.2`) scales each STEP from mm to m (`0.001`) and slices on `Y >= 0`.

### 3.2 External CFD (`AK-Vortex` 3D D3Q19 LBM-LES)
- **Grid & Hardware:** Compact half-span wind tunnel (`2.2 m x 1.1 m x 0.9 m`) discretized at `352 x 176 x 144` (`8,921,088` voxels, `dx = 6.25 mm` isotropic) on Apple M5 Metal GPU (`~87--107 s` per 2000-step run).
- **Turbulence & Scaling:** D3Q19 regularized LBM with Smagorinsky LES (`Cs = 0.14`) at `Re_c = 50,000` (`u_inflow = 0.06` lattice units). Dimensional 200 km/h track pressures are recovered via `p(x) = Cp(x) * q_inf` (`q_inf = 1893.53 Pa`).
- **Boundary Conditions:** Uniform `+X` velocity inlet, zero-gauge pressure outlet, free-slip `Y = 0` symmetry, free-slip `Z = 0` bottom plane (isolates clean wing/pylon aerodynamics without a flat-plate ground boundary layer), and Bouzidi sub-grid no-slip walls.

### 3.3 Conservative FSI Mapping & Structural FEA (`Crucible-FEA` Tet10)
- **Load Mapping:** `map_fsi_to_crucible.py` projects `p(x)` from LBM surface samples onto exterior outward-oriented Tet10 T6 boundary faces using normal-aligned `cKDTree` inverse-distance weighting.
- **Load Conservation Note:** Raw unscaled downforce (`-F_z`) mapping error is `1.53%--2.31%` across all four variants. Raw drag (`+F_x`) discrepancy (`8.74%--12.78%`) arises from Cartesian LBM stair-stepped `+X/-X` voxel normals having slightly higher frontal projected area than smooth curved Tet10 faces. Local pressures were kept unscaled to preserve physical pressure gradients.
- **Materials & BCs:** Solid-section quasi-isotropic CFRP baseline (`wing_main`, `endplate`: `E = 70 GPa`, `nu = 0.30`, `rho = 1550 kg/m^3`) and 6061-T6 Aluminum (`pylon`, `clevis`, `foot`: `E = 69 GPa`, `nu = 0.33`, `rho = 2700 kg/m^3`, `sigma_y = 276 MPa`). Note that solid-section CFRP represents a stiff upper-bound baseline (hollow foam-core / prepreg skin layup would exhibit higher compliance and lower wing mass). Symmetry `u_y = 0` on `Y = 0`, fixed `Z = 0` mounting foot, and `-9.81 m/s^2` gravity body load. Solved via Eigen `SimplicialLDLT` (`~79k--84k` DOFs, `~25--28 s` per variant).

---

## 4. Mesh Sensitivity Check (`V1` Coarse vs. Fine)

| Metric | Coarse (`220x110x90` CFD / `11.1k` nodes FEA) | Fine (`352x176x144` CFD / `26.5k` nodes FEA) | Notes |
| :--- | :---: | :---: | :--- |
| **Downforce `-F_z` (N)** | 358.9 | 269.4 | Fine grid (`dx = 6.25 mm`) reduces Cartesian LE/TE stair-stepping |
| **Drag `+F_x` (N)** | 134.1 | 85.5 | Coarse `dx = 10 mm` over-predicts bluff TE/pylon voxel drag |
| **Peak Tip Deflection (mm)** | 0.74 | 0.60 | Tracks coarse-vs-fine downforce scaling |
| **Al Nominal Stress (MPa)** | 5.16 | 5.86 | Fine Tet10 resolves swan-neck arch bending gradient |

---

## 5. Flow & Structural Visualizations

### Midspan (`Y = 0`) & Pylon-Station Velocity Slices
![Midspan and Pylon Velocity Slices](assets/gt_wing_fsi/gt_wing_slices_midspan_pylon.png)

### Coupled 3D Split-View Hero (`V4` High-Load Gurney: CFD `Cp` + Streamlines | FEA von Mises)
![V4 Split-View Hero](assets/gt_wing_fsi/gt_wing_split_hero_v4.png)

### Swan-Neck Pylon & Truss Pocket Stress Comparison (`V1`, `V3`, `V4`)
![Swan-Neck Pylon Stress Close-Up](assets/gt_wing_fsi/gt_wing_pylon_stress_closeup.png)

### Looping 3D Turntable Animation (`V4` High-Load Gurney)
![V4 3D Turntable](assets/gt_wing_fsi/gt_wing_v4_turntable.gif)
