# AK-Vortex 3.0 Design Specification (`DESIGN.md`)

**Status:** Approved via Design Director 3-Round Interview  
**Reference Anchor:** [CrucibleFEA](https://github.com/ajeet-krish/Crucible-FEA) (Printed Technical Monograph Architecture)  
**Target Stack:** React 19 + Vite 6 + Tailwind CSS v4 + HashRouter + KaTeX + Framer Motion + Three.js + Lucide Icons

---

## 1. Product Goal & Audience
- **Primary Goal:** Present AK-Vortex 3.0's pure-Rust GPU-accelerated 3D Lattice Boltzmann (LBM) and 3D Compressible Finite-Volume (FVM) solvers as a shareable, publication-grade engineering monograph.
- **Audience:** Aerospace, motorsport, robotics, and scientific computing hiring managers and engineers evaluating solver physics, V&V rigor, and 3D CAD workflow depth.

## 2. Reference Anchors
- **Sibling Brand:** Exact architectural and visual sibling to CrucibleFEA (`web/` SPA building to `docs/` for GitHub Pages).

## 3. Surface, Theme & Color Palette
Light mode is the default, with a persistent Light/Dark toggle stored in `localStorage` (`akvortex-theme`).

| Token | Light Mode | Dark Mode | Role |
| :--- | :--- | :--- | :--- |
| `--bg-canvas` | `#F8F6F1` | `#121316` | Primary warm paper / deep charcoal canvas |
| `--bg-plate` | `#FFFFFF` | `#181A1F` | Elevated figure plates, cards, tables |
| `--bg-tint` | `#EFECE4` | `#1F2229` | Subtle table headers, code blocks, controls |
| `--ink-primary` | `#141413` | `#EAE6DF` | Headings, primary UI labels |
| `--ink-secondary` | `#3F3E3B` | `#B3AEA5` | Body prose (`Source Serif 4`) |
| `--ink-muted` | `#6E6C66` | `#837E75` | Captions, chapter numbers, metadata |
| `--rule-hairline` | `#D8D3C8` | `rgba(234, 230, 223, 0.14)` | 1px technical borders and table rules |
| `--rule-strong` | `#141413` | `#EAE6DF` | Heavy top/bottom booktabs rules |
| `--accent-blueprint` | `#1B4965` | `#6EA8C8` | Primary interactive links, active highlights |
| `--accent-vermilion` | `#B83A2D` | `#E06D5E` | Warnings, shock/peak highlights |

## 4. Typography & Hierarchy
- **Display & Body Prose:** `Source Serif 4`, Georgia, serif (`1.03rem`, `line-height: 1.74`, `74ch` max measure for reading comfort).
- **UI & Controls:** `IBM Plex Sans`, sans-serif.
- **Data, Metrics & Code:** `IBM Plex Mono`, monospace with `font-variant-numeric: tabular-nums`.

## 5. Layout, Navigation & Density
- **Top Bar:** Sticky `48px` (`h-12`) monograph header with `Contents` slide-over drawer trigger, `AK-Vortex` home link, centered running chapter indicator (`CH. XX` + italic chapter title), `Search ⌘K` trigger, GitHub link, and Light/Dark theme toggle.
- **Chapter Structure (15 Chapters, source of truth `web/src/lib/navItems.ts`):**
  - `CH. 00` (`/`) Overview & Architecture
  - `CH. 01` (`/reentry-capsule`) Supersonic Blunt Re-entry Capsule (`Ma = 3.0`)
  - `CH. 02` (`/dsi-sduct`) Supersonic DSI & S-Duct Fighter Intake (`Ma = 1.6`)
  - `CH. 03` (`/venturi-diffuser`) Formula Underbody Venturi & Diffuser
  - `CH. 04` (`/tesla-valve`) 3D Multi-Stage Tesla Valve Diode
  - `CH. 05` (`/uav-wing`) 3D Swept UAV Wing with Winglet
  - `CH. 06` (`/rear-wing-drs`) Motorsport Rear Wing & DRS Flap
  - `CH. 07` (`/ducted-fan`) 3D Ducted Fan Shroud & Stators
  - `CH. 08` (`/finned-actuator`) 3D Finned Robotics Actuator Housing
  - `CH. 09` (`/grid-fin`) Supersonic Titanium Grid Fin (`Ma = 2.5`)
  - `CH. 10` (`/rocket-injector`) Liquid Rocket Injector Manifold & Faceplate
  - `CH. 11` (`/gt-wing-fsi`) GT Swan-Neck Rear Wing (One-Way FSI)
  - `CH. 12` (`/benchmarks-2d`) 2D Incompressible Benchmarks
  - `CH. 13` (`/benchmarks-3d`) 3D Incompressible Benchmarks
  - `CH. 14` (`/benchmarks-compressible`) 3D Compressible Benchmarks & Scorecard
- **Footer:** Previous / Next chapter navigation links at the bottom of every page.

## 6. Hero / Focal Moment
- Quiet editorial monograph hero (kicker, `Source Serif 4` title, and plain-English abstract, with zero stat/KPI highlight strips) leading directly into the 3D Hardware Case Index and Master V&V Accuracy Scorecard.

## 7. Component Geometry & Elevation
- Sharp technical plate geometry: `rounded-[2px]`, `1px` hairline borders (`--rule-hairline`), flat tonal plates, and zero drop shadows.

## 8. Motion & Micro-Interactions
- Snappy, restrained Framer Motion transitions (`150ms` to `220ms`, `ease-out`) for the `Contents` drawer, `⌘K` command palette, and chapter entry.
- Subtle `active:translate-y-px` press feedback on buttons.
- Full `@media (prefers-reduced-motion: reduce)` compliance.

## 9. Imagery, Media & Iconography
- **Icons:** Lucide React (`1.5px` stroke, `h-3.5 w-3.5` / `h-4 w-4`).
- **Equations:** KaTeX display and inline math (`katex`).
- **Engineering Plates:** 300-DPI Matplotlib figures (`turbo` velocity magnitude, `RdBu_r` signed $C_p$/vorticity, `inferno` Mach number).
- **Interactive 3D Viewer (`CfdViewport`):** Three.js ParaView-style viewport rendering the full solid shaded triangulated STL mesh, wireframe overlay toggle (ON by default), mid-plane flow slice, and 3D RK4 streamlines, defaulting to `speed` (`turbo` for incompressible LBM, `inferno` for compressible FVM Mach) with field/colormap switchers (`Surface Cp`, `Static Pressure`), `OrbitControls`, `Fullscreen`, PNG capture, and live DRS Closed/Open dataset switcher.

## 10. Interactive States & Edge Cases
- Lazy-loaded chapter routes with a clean fallback indicator.
- Loading skeleton during 3D JSON fetch and graceful fallback message if WebGL or fetch fails.
- Keyboard-accessible `⌘K` / `Esc` command palette searching all chapters, metrics, and keywords.

## 11. Responsive & Platform Targets
- Tested for Desktop (`1440x900`) and Mobile (`390x844`) viewports.
- WCAG 2.1 AA contrast and visible keyboard focus outlines.
- `HashRouter` routing with `base: './'` for zero-config GitHub Pages deployment from `docs/`.

## 12. Hard Exclusions
- No generic AI gradients, glowing/neon effects, particle canvases, or glassmorphism.
- No stat/KPI highlight strips or 4-column metadata boxes (essential CAD/grid/solver provenance lives in each chapter's `BooktabsTable` or figure captions).
- No legacy desktop-app screenshots, broken 2D links, or unverified/fabricated metrics.
- Zero em dashes (`--` only) anywhere in copy or code.
