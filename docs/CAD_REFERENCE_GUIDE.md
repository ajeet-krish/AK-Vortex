# AK-Vortex 3.0: 3D CAD Reference Resource Guide

This guide documents the **Crucible-Style OpenCASCADE / Gmsh CAD Pipeline** (`cad/*.geo -> cad/*.step -> cad/*.stl`) and curates open-source 3D CAD repositories, engineering drawings, and parametric reference dimensions for all 11 3D case studies in AK-Vortex 3.0.

**Purpose:** Before executing Phase B (rebuilding the 6 non-Gmsh case studies into clean OpenCASCADE B-Rep `.geo` models and re-running CFD), review the reference sources and target dimensions below. You can either approve parametric `.geo` generation from these specifications or supply an external `.step` file from any of the repositories listed below.

---

## 1. Curated Open-Source 3D CAD & Technical Drawing Repositories

| Resource | URL | Best For | Preferred Formats |
| :--- | :--- | :--- | :--- |
| **GrabCAD Community Library** | https://grabcad.com/library | F1 floor/diffusers, rear wings, Tesla valves, DSI intakes, UAV wings | `.STEP`, `.IGES`, `.STL` |
| **NASA 3D Resources** | https://science.nasa.gov/3d-resources/ | Orion/Apollo re-entry capsules, launch vehicles, spacecraft | `.OBJ`, `.STL`, `.GLB` |
| **NASA Technical Reports Server (NTRS)** | https://ntrs.nasa.gov/ | AIAA Drag Prediction Workshop (CRM), Wellborn S-duct, wind-tunnel benchmarks | PDF drawings, IGES/STEP |
| **UIUC Airfoil Coordinate Database** | https://m-selig.ae.illinois.edu/ads/coord_database.html | Exact airfoil section coordinates (NACA 2412, S1223, Eppler, Selig) | `.dat` `(x, y)` coordinates |
| **Airfoil Tools** | http://airfoiltools.com/ | Polar curves, camber/thickness inspection, quick `.dat` export | `.dat`, `.csv`, `.svg` |
| **OpenVSP Hangar** | https://hangar.openvsp.org/ | Parametric aircraft, blended-wing UAVs, winglets, nacelles | `.vsp3`, `.STEP`, `.IGES` |
| **TraceParts** | https://www.traceparts.com/ | Industrial valves, actuators, aerospace fasteners, COTS hardware | `.STEP`, `.IGES` |
| **ScarbsTech / F1 Technical Galleries** | https://www.motorsport.com/f1/ | 2022+ FIA ground-effect floor, Venturi tunnels, strake layouts | Technical illustrations |
| **Gmsh / OpenCASCADE Documentation** | https://gmsh.info/doc/texinfo/gmsh.html | `SetFactory("OpenCASCADE");`, `ThruSections`, `BooleanDifference`, `Fillet` | `.geo` scripts |

---

## 2. Crucible-Style OpenCASCADE / Gmsh CAD Pipeline

Every 3D hardware study in AK-Vortex 3.0 must originate from a parametric `.geo` file using Gmsh's OpenCASCADE kernel (`cad/build_meshes.sh`):

```bash
gmsh cad/<part>.geo -0 -o cad/<part>.step
gmsh cad/<part>.geo -2 -format stl -bin -o cad/<part>.stl
```

### Option A: Pure Parametric `.geo` (Recommended Default)
All geometry, booleans, fillets, and curvature-adaptive meshing (`Mesh.MeshSizeFromCurvature = 20`) are self-contained in `cad/<part>.geo`, reproducible in one command without external binary blobs.

### Option B: Importing an External `.STEP` into `.geo`
If you download a high-detail `.step` file from GrabCAD or NASA and want to use it directly inside the Crucible-style pipeline:

```geo
SetFactory("OpenCASCADE");
v() = ShapeFromFile("cad/external_model.step");
// Optional: scale/translate/rotate to match domain bounds
// Scale {{0.001, 0.001, 0.001}, {0, 0, 0}} { Volume{v()}; }
Mesh.MeshSizeFromCurvature = 24;
Mesh.MeshSizeMin = 0.005;
Mesh.MeshSizeMax = 0.04;
```

---

## 3. Rebuild Specifications: 6 Non-Gmsh Case Studies (Phase B)

### 3.1 Multi-Stage Tesla Valve (`tesla_valve_forward`, `tesla_valve_reverse`)
- **Current Gap:** Python-generated blocky STL (`scripts/gen_flagship_stls.py`) without OpenCASCADE B-Rep curves.
- **Target Topology (per user reference diagram):**
  - **4-stage alternating teardrop loop conduit** (matching the attached schematic: alternating top/bottom return loops, sharp inner teardrop island tips, smooth 180 deg semicircular return bends, and 45 deg branch junctions).
  - **Construction Method:** Extruded 3D solid housing block (`Box`) minus (`BooleanDifference`) the extruded 2D planar fluid channel (`Curve Loop` + `Plane Surface` + `Extrude`), with matched symmetric inlet/outlet plenums so forward (`+x`) and reverse (`-x`) share identical solid/face parity.
- **Dimensional Ratios (Tesla Patent US1329559A / Truong & Nguyen 2003):**
  - Channel width `w = 0.08 m`, channel depth `h = 0.12 m` (aspect ratio `1.5:1`), branch angle `theta = 45 deg`, outer loop radius `R_out = 1.5 * w`, inner teardrop island gap `>= 0.8 * w`, stage pitch `L_stage = 4.2 * w`.
- **Search Keywords / References:**
  - GrabCAD: `"Tesla valve CFD STEP"`, `"Tesla valvular conduit"`
  - Literature: Nikola Tesla, US Patent 1,329,559 (1920); Truong & Nguyen, *Int. J. Heat Mass Transfer* (2003).

### 3.2 Formula Underbody Venturi & Straked Diffuser (`venturi_diffuser_baseline`, `venturi_diffuser_straked`)
- **Current Gap:** Simple Python faceted ramp (`scripts/gen_flagship_stls.py`).
- **Target Topology (per user F1 2022+ underbody reference diagram):**
  - **Central FIA Plank / Bib:** Flat central keel (`z = 0.50 m`, width `0.16 m`) with raised forward T-tray / bib leading edge.
  - **Dual Sculpted Venturi Tunnels:** Symmetric left/right underbody tunnels lofted via OpenCASCADE `ThruSections` from a high forward inlet throat, converging smoothly to the minimum-ride-height Venturi throat (`x ~ 0.45 * L`), then expanding along a `12-15 deg` curved rear diffuser ramp.
  - **Forward Floor-Edge Strakes:** 3 curved vertical strakes per side at the tunnel mouth (matching the yellow forward strakes in the user's attached drawing) to energize the tunnel vortex seal.
  - **Rear Diffuser Strakes:** Vertical longitudinal strakes inside the expanding rear diffuser exit (`straked` variant vs. smooth `baseline` flat floor).
- **Search Keywords / References:**
  - GrabCAD: `"F1 2022 floor diffuser STEP"`, `"Formula 1 ground effect floor CAD"`
  - Technical Reference: FIA Formula 1 Technical Regulations Article 3.5 (Floor & Diffuser Volumes), ScarbsTech 2022 underbody floor cutaways.

### 3.3 Supersonic Blunt Re-entry Capsule (`reentry_capsule_a0`, `reentry_capsule_a15`)
- **Current Gap:** Python revolved meridian (`scripts/gen_flagship_stls.py`).
- **Target Topology:**
  - Apollo / Orion / Crew Dragon class axisymmetric capsule built with OpenCASCADE `Revolve` of a `BSpline` + `Arc` heatshield meridian (`R_nose / D = 1.2`, toroidal shoulder radius `r_shoulder = 0.08 * D`, `32 deg` conical frustum backshell, aft docking ring).
  - 4 protruding RCS thruster pods (`BooleanUnion`) spaced at 90 deg intervals around the aft cone, plus clean `Rotate` transformation for the `AoA = 15 deg` trim case.
- **Search Keywords / References:**
  - NASA 3D Resources: `"Orion Crew Module"`, `"Apollo Command Module"` (`science.nasa.gov/3d-resources/`)
  - GrabCAD: `"Orion capsule STEP"`, `"Apollo heatshield CAD"`

### 3.4 Supersonic DSI & S-Duct Fighter Intake (`dsi_sduct_baseline`, `dsi_sduct_vg`)
- **Current Gap:** Python lofted cross-sections (`scripts/gen_flagship_stls.py`).
- **Target Topology:**
  - Swept forward cowl lip transitioning into a double-curved S-duct diffuser (`ThruSections` over 7 smooth cross-section wires from a D-shaped/trapezoidal inlet throat to a circular Aerodynamic Interface Plane (AIP) exit).
  - External 3D Diverterless Supersonic Inlet (DSI) compression bump (`BSpline` surface loft) mounted ahead of the throat to divert fuselage boundary layer.
  - `vg` variant: 4 internal counter-rotating low-profile vane vortex generators (`BooleanUnion`) ahead of the lower-bend separation zone.
- **Search Keywords / References:**
  - NASA NTRS: Wellborn, Reichert & Okiishi (1992), *NASA TM-105742* ("An Experimental Investigation of the Flow in a Diffusing S-Duct").
  - GrabCAD: `"F-35 DSI intake STEP"`, `"S-duct diffuser CFD"`

### 3.5 3D Swept UAV Wing with Blended Winglet (`uav_wing_winglet`)
- **Current Gap:** Python loft (`scripts/gen_hardware_stls.py`).
- **Target Topology:**
  - Exact NACA 2412 airfoil profile defined via OpenCASCADE `BSpline` (50+ upper/lower points from UIUC Airfoil DB), lofted across root (`c = 0.38 m`), mid-span, tip (`c = 0.19 m`, `12 deg` quarter-chord sweep, `6 deg` AoA, `-2 deg` washout), and a smooth `G1`-continuous upturned blended winglet (`ThruSections`).
- **Search Keywords / References:**
  - UIUC Airfoil DB: `naca2412.dat` (`m-selig.ae.illinois.edu/ads/coord_database.html`)
  - OpenVSP Hangar: `"blended winglet UAV"` (`hangar.openvsp.org`)

### 3.6 Motorsport Rear Wing & DRS Flap (`rear_wing_drs_closed`, `rear_wing_drs_open`)
- **Current Gap:** Python loft (`scripts/gen_hardware_stls.py`).
- **Target Topology:**
  - Inverted high-camber mainplane (Selig S1223 / NACA 4412 inverted) + slotted upper DRS flap (`ThruSections`), contoured full-chord endplates with upper/lower cutouts (`BooleanDifference`), and twin swan-neck mounting pylons (`BooleanUnion`).
  - Parameterized flap pivot angle (`28 deg` DRS Closed vs. `4 deg` DRS Open) preserving exact slot-gap clearance.
- **Search Keywords / References:**
  - GrabCAD: `"F1 rear wing DRS STEP"`, `"Formula Student rear wing"`
  - UIUC Airfoil DB: `s1223.dat` (high-lift inverted motorsport profile)

---

## 4. Reference Links for Existing 5 OpenCASCADE/Gmsh Case Studies

These 5 models already follow the `.geo -> .step -> .stl` pipeline in `cad/`:

| Case Study | Existing Files | Reference Anchor / Benchmark |
| :--- | :--- | :--- |
| **Titanium Grid Fin** | `cad/titanium_grid_fin.geo`, `.step`, `.stl` | Shared 1:1 CAD with CrucibleFEA Ch. 07; SpaceX Falcon 9 / Soyuz lattice fin geometry |
| **Ducted Fan Shroud** | `cad/ducted_fan_shroud.geo`, `.step`, `.stl` | Bellmouth inlet + 4 NACA stator struts; NASA Glenn ducted propulsor references |
| **Finned Actuator Housing** | `cad/finned_actuator_housing.geo`, `.step`, `.stl` | Companion geometry to CrucibleFEA Ch. 05 (Humanoid Robot Joint Housing) |
| **Ahmed Body (25 deg)** | `cad/ahmed_body_25deg.geo`, `.step`, `.stl` | ERCOFTAC Case 82 / Lienhart & Becker (2003) standard automotive benchmark |
| **Sphere (D = 0.25 m)** | `cad/sphere_d025.geo`, `.step`, `.stl` | Canonical 3D bluff-body drag & bow-shock validation reference |

---

## 5. Phase B Sign-Off Checklist

Before we start Phase B (writing the 6 new `.geo` files, running `cad/build_meshes.sh`, and re-running CFD + web assets), confirm for each model whether you want **Parametric `.geo`** or an **External `.STEP` import**:

1. **Tesla Valve** (`tesla_valve_forward`, `_reverse`): 4-stage alternating teardrop loop conduit per attached diagram.
2. **Formula Underbody Diffuser** (`venturi_diffuser_baseline`, `_straked`): 2022+ F1 floor with central plank, dual Venturi tunnels, forward strakes, and rear diffuser strakes per attached diagram.
3. **Blunt Re-entry Capsule** (`reentry_capsule_a0`, `_a15`): OpenCASCADE revolved spherical heatshield + 4 RCS pods.
4. **DSI & S-Duct Intake** (`dsi_sduct_baseline`, `_vg`): OpenCASCADE `ThruSections` S-duct + DSI bump + 4 VGs.
5. **Swept UAV Wing + Winglet** (`uav_wing_winglet`): OpenCASCADE NACA 2412 `BSpline` + `ThruSections` blended winglet.
6. **Motorsport Rear Wing & DRS** (`rear_wing_drs_closed`, `_open`): OpenCASCADE dual-element inverted wing + slotted DRS flap + endplates.
