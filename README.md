# AK-Vortex: High-Performance Lattice Boltzmann CFD Solver

[![CI](https://github.com/ajeet-krish/AK-Vortex/actions/workflows/ci.yml/badge.svg)](https://github.com/ajeet-krish/AK-Vortex/actions)
[![C++20](https://img.shields.io/badge/C%2B%2B-20-blue.svg?logo=cplusplus&logoColor=white)](https://en.cppreference.com/w/cpp/20)
[![License](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)

AK-Vortex is a custom 2D CFD solver using the Lattice Boltzmann Method, packaged as a Rust workspace with a GPUI desktop application that provides a geometry editor, real-time flow visualization, and parameter study tools. Built with Rust and C++.

---

## Demo

![AK-Vortex Desktop Application](docs/assets/images/cavity/simulations/re1000/re1000_contour.png)

*Lid-driven cavity flow at Re=1000, velocity magnitude contour rendered by the AK-Vortex solver.*

---

## Why AK-Vortex

Most commercial analysis tools are locked into specific operating systems or requirements with little flexibility. Commercial solvers like ANSYS are powerful tools, but their complexity hides away the underlying physics. To better understand CFD at the implementation level, I set out to build a solver from scratch.

---

## Application Walkthrough

### Geometry Editor

Draw circles, rectangles, and polygons directly on the canvas. Design a 4-digit NACA airfoil with parametric camber, thickness, and rotation controls. Select mesh topology: Cartesian, C-grid (airfoils), or O-grid (cylinders).

![Geometry Editor](docs/assets/app_demo/geometry_editor.gif)

### Simulation Control

Configure grid resolution with preset quality levels (Draft through Ultra) or enter custom dimensions. Set Reynolds number, inflow velocity, and simulation length. Press Run and watch the solver execute the LBM timestep loop at full native speed.

| Grid Parameters | Physics Parameters |
|----------------|-------------------|
| ![Grid](docs/assets/app_demo/grid_parameters.png) | ![Physics](docs/assets/app_demo/physics_parameters.png) |

### Flow Visualization

Render velocity magnitude, pressure, or vorticity fields in real time. Toggle streamlines and quiver overlays. Probe any point to read local u, v, rho, p, and omega values. Watch the flow develop frame-by-frame from rest to steady-state.

![Flow Visualization](docs/assets/app_demo/flow_viz_demo.gif)

---

## Key Capabilities

- **MRT Collision Operator**: Multi-relaxation time with independently tuned moment relaxation rates
- **Smagorinsky LES**: Subgrid-scale turbulence model with automatic activation at high Re
- **Mei/Filippova-Hanel Bounce-Back**: Unconditionally stable interpolated boundary treatment
- **Block-Structured AMR**: Adaptive mesh refinement with prolongation and restriction operators
- **Body-Fitted Grids**: C-grid (airfoils) and O-grid (cylinders) with coordinate transformations
- **Compressible Flow (HDDF)**: Hybrid double distribution function with ideal gas EOS (in development)
- **Divergence Detection**: Catches NaN/Inf early and reports clear errors instead of silent zero output
- **Desktop Application**: `crates/vortex-app`, a native GPUI app with geometry editor and simulation control
- **Production Quality**: 44 unit tests, GitHub Actions CI on Ubuntu + macOS

---

## Architecture

```
                     +-------------------+
                     | crates/vortex-app |
                     | GPUI desktop app  |
                     +--------+----------+
                              |
                        Cargo deps
                              |
                     +--------+----------------------------------+
                     | vortex-ir   vortex-lbm   vortex-openfoam   |
                     | vortex-pinn   vortex-agent   vortex-render |
                     +--------+----------------------------------+
                              |
                         validated against
                              |
                     +--------+----------+
                     | C++ solver (src/) |
                     | validation oracle |
                     +-------------------+
```

The desktop application is a Cargo workspace with seven crates under `crates/`: `vortex-ir` provides the solver-agnostic case and geometry IR, `vortex-lbm` is the CPU and GPU LBM solver, `vortex-openfoam` handles case generation and VTK export, `vortex-pinn` runs surrogate inference, `vortex-agent` is the local tool planner, `vortex-render` is the wgpu viewport, and `vortex-app` is the GPUI desktop application itself. The C++ solver in `src/` remains the validation oracle and still builds with CMake.

### C++ Solver Core

```
src/
  lbm_types.hpp          D2Q9 constants, MRT params, equilibrium, CaseType enum
  lbm.hpp                Core solver: MRT + LES, stream, Bouzidi BB, BCs, JSON output
  geometry.hpp           NACA 4-digit, polygon ops, point-in-polygon
  body_fitted_grid.hpp   C-grid and O-grid generation with coordinate transforms
  amr.hpp                Block-structured AMR
  thermal.hpp            Double distribution function (DDF)
  ibm.hpp                Immersed boundary method
  wall_functions.hpp     Log-law wall functions
  scalar_transport.hpp   Passive scalar transport
  eos.hpp                Ideal gas equation of state (compressible LBM)
  compressible.hpp       HDDF: compressible equilibrium, energy, MRT+SRT collision
  solver_c_api.cpp/h     FFI layer for the legacy desktop path
  cavity.cpp             Reference case: lid-driven cavity
  step.cpp               Reference case: backward-facing step
  orifice_plate.cpp      Orifice plate (1p1h, 1p3h, 2p, 3p configs)
  sod_shock_tube.cpp     Compressible shock tube (Sod 1979)
  compressible_cavity.cpp    Compressible lid-driven cavity
  compressible_couette.cpp   Compressible Couette flow
  lbm_test.cpp           Unit tests (12/12)
  compressible_test.cpp  Compressible component tests (18/18)
  body_fitted_grid_test.cpp  Grid generation tests (14/14)
```

### Standalone Executables

| Executable | Case | Description |
|-----------|------|-------------|
| `LBM_Cavity` | Lid-driven cavity | Reference case, Ghia validation |
| `LBM_Step` | Backward-facing step | Reference case, Armaly validation |
| `LBM_OrificePlate` | Orifice plate | ISO 5167 loss coefficient |
| `LBM_AMR` | AMR test | Adaptive mesh refinement validation |

All other cases (cylinder, flat plate, urban canyon, etc.) are accessible through the **desktop application's custom geometry editor**.

---

## Validation

| Case | Re | Metric | Solver | Reference | Error |
|------|-----|--------|--------|-----------|-------|
| **Cavity** | 100 | u_max | 0.102 | 0.101 (Ghia) | 1.0% |
| **Cavity** | 400 | u_max | 0.118 | 0.117 (Ghia) | 0.9% |
| **Cylinder** | 100 | Cd | 1.536 | 1.52 (Mei BB) | 1.1% |
| **Step** | 100 | Xr/H | 3.2 | 3.1 (Armaly) | 3.2% |

---

## PINN Surrogate Suite

A mesh-free Physics-Informed Neural Network that learns flow fields from the governing equations, enabling real-time design-space exploration.

| Metric | Re=100 | Re=400 |
|--------|--------|--------|
| u L2 error | 23.7% | 24.4% |
| v L2 error | 29.3% | 30.0% |

**Speed:** ~60-100 ms/surrogate frame vs ~30 s/LBM frame -- **300-600x speedup**

---

## Tech Stack

- **Solver**: C++20, OpenMP, Google Test
- **Desktop**: Rust 2021 workspace, GPUI (Zed's UI framework), wgpu for GPU compute and rendering, rayon for CPU parallelism
- **Build**: CMake + FetchContent
- **CI**: GitHub Actions (Ubuntu + macOS)
- **Post-processing**: Python (matplotlib, numpy)

---

## Quick Start

### Build and Run the Desktop Application

```bash
# Build and test the Rust workspace
cargo build --workspace
cargo test --workspace

# Run the desktop application
cargo run -p vortex-app
```

### Legacy application

The earlier Tauri desktop application under `cf-desktop/` is frozen during a transition period and will be removed. It receives bug fixes only. New work targets `crates/vortex-app`.

### Build and Test the C++ Solver

```bash
# Clone and build everything
git clone https://github.com/ajeet-krish/AK-Vortex.git
cd AK-Vortex
cmake -B build && cmake --build build -j$(sysctl -n hw.ncpu)

# Run the test suite (26 tests)
./build/LBM_Tests           # 12/12
./build/BodyFittedGrid_Tests # 14/14

# Run reference simulations
./build/LBM_Cavity 100      # Lid-driven cavity Re=100
./build/LBM_Step 100        # Backward-facing step Re=100
./build/LBM_OrificePlate 100 1p1h  # Orifice plate Re=100
```

### Launch Portfolio Website

```bash
python3 -m http.server -d docs 8765
```

---

## References

1. d'Humieres, D., "Multiple-relaxation-time Lattice Boltzmann models in 3D", Philosophical Transactions, 2002.
2. Mei, R., Luo, L.S., and Shyy, W., "An accurate curved boundary treatment in the Lattice Boltzmann Method", JCP, 1999.
3. Smagorinsky, J., "General circulation experiments with the primitive equations", Monthly Weather Review, 1963.
4. Raissi, M., Perdikaris, P., and Karniadakis, G.E., "Physics-informed neural networks", JCP, 2019.
5. Ghia, U., Ghia, K.N., and Shin, C.T., "High-Re solutions for incompressible flow using the Navier-Stokes equations and a multigrid method", JCP, 1982.
