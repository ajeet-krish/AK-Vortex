# AK-Vortex studies workspace

This repository holds the AK-Vortex case studies, CAD geometry, simulation datasets and the React + Vite report website published at https://ajeet-krish.github.io/AK-Vortex/. The solver and CLI live in the separate product repository [ajeet-krish/vortex-cfd](https://github.com/ajeet-krish/vortex-cfd).

## Commands

- Install web dependencies: `cd web && npm ci`
- Build SPA and sync generated files into `docs/`: `bash scripts/build_site.sh`
- Check asset references and docs build: `python3 scripts/check_web_assets.py`
- Local dev server: `cd web && npm run dev`

There is no Rust workspace in this repository. Solver changes go to vortex-cfd first; update `solver_version.json` when a study is re-run against a new release.

## Layout

- `web/`: React 19 + Vite 6 report SPA. `web/public/assets` is the single source for static binaries.
- `docs/`: GitHub Pages root. Generated SPA output plus authored `docs/*.md` preserved by the sync.
- `cases/`: CaseDocument JSON for all case studies (65 cases).
- `cad/`: STL and CAD assets used by case studies.
- `scripts/`: post-processing, plotting and site build scripts.
- `archive/`: historical v2/C++ report, legacy AGENTS notes, old roadmap and architecture docs.

## Rules

- No em dashes or dash equivalents in files or messages.
- Never hand-edit generated files under `docs/`; run `scripts/build_site.sh`.
- `docs/*.md` are authored and preserved by the sync; do not delete them when cleaning generated output.
- Keep large new assets out of git history where possible; use Git LFS or GitHub Releases for new large files.
- The frozen `archive/v2-desktop-and-cpp` tag holds the legacy C++ and desktop stack.
