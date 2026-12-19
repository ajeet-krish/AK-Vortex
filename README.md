# AK-Vortex studies and report

Case studies, CAD geometry, simulation data and the publication report website for the AK-Vortex CFD programme: https://ajeet-krish.github.io/AK-Vortex/

The solver and command line tool are maintained separately as an open-source product: [ajeet-krish/vortex-cfd](https://github.com/ajeet-krish/vortex-cfd). This repository pins the solver snapshot used for the published studies in [`solver_version.json`](solver_version.json) (currently `vortex-cfd v0.1.0`, source commit `294913d`).

## What is here

```text
web/          React 19 + Vite 6 report SPA (source: pages, components, public/assets)
docs/         GitHub Pages root: authored markdown plus generated SPA output
cases/        65 CaseDocument JSON definitions for the case studies
cad/          STL and CAD geometry sources
scripts/      Post-processing, plotting and site build scripts (build_site.sh, check_web_assets.py)
archive/      Historical v2/C++ technical report, legacy AGENTS, old roadmap and architecture notes
solver_version.json  Pinned product release for published studies
```

## Build the site

```bash
cd web && npm ci
cd ..
bash scripts/build_site.sh      # builds into web/dist and syncs generated files into docs/
python3 scripts/check_web_assets.py
```

`web/public/assets` is the single source for images, mesh JSON and FSI figures. `docs/assets` is the committed generated mirror served by GitHub Pages; `docs/*.md` are authored and preserved by the sync. Do not hand-edit generated files under `docs/`.

## Case studies

The report covers 3D hardware case studies (re-entry capsule, DSI S-duct, venturi diffuser, Tesla valve, UAV wing, rear wing and DRS, ducted fan shroud, finned actuator, grid fin, rocket injector, GT swan-neck wing with one-way FSI) and 2D and 3D verification benchmarks. Benchmark references and solver history are in the product repository; the historical C++ and desktop stack lives in git tag `archive/v2-desktop-and-cpp`.

## Working on this repository

See [AGENTS.md](AGENTS.md). Requirements for the solver contract live with the product repository (`docs/REQUIREMENTS_AGENT_FORWARD.md`, `docs/AGENT_USAGE.md`, `docs/HARDWARE_BUDGET.md` there).
