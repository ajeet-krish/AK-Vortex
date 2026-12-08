# AK-Vortex 2.0 Design System (`DESIGN.md`)

This document locks the 12 visual, interaction, and UX design decisions for the pure-Rust **AK-Vortex 2.0** desktop application (`GPUI` + `wgpu`).

## 1. Product Goal & Audience
- **Product:** Engineering Desktop Workbench + CFD Agent ("SolidCraft + Navier for CFD").
- **Audience:** Aerospace/CFD engineers, researchers, and engineering hiring managers evaluating HPC, simulation, and product craft.
- **Core Loop:** Define or import 2D/3D geometry, assign boundary conditions, run instant GPU-LBM previews or industrial OpenFOAM simulations, explore PINN surrogates, and collaborate with an in-app CFD Agent.

## 2. Reference Anchors
1. **SolidCraft:** Top multi-document tab strip, compact workflow ribbon (`Domain | Physics | Mesh | Solve | Post`), left Browser/Outline tree, full-bleed 3D/2D viewport with floating bottom pill toolbar and top-right 3D orientation gizmo.
2. **Navier:** Toggleable/split CFD Agent pane with run history, tool-call cards (`Edit case/...`, `Run solver`), structured key-value physics summary tables, and high-contrast shock/thermal flow rendering.

## 3. Surface, Theme & Color Palette (Deep Slate / Graphite Dark-Only)
All surfaces use a dark-only engineering palette engineered to keep UI chrome quiet so flow colormaps remain the sole color hero:

| Token | Hex | Role |
| :--- | :--- | :--- |
| `--bg-canvas` | `#1E222A` | Primary 2D/3D viewport canvas |
| `--bg-chrome` | `#111214` | Titlebar, document tab strip, left Browser tree, right Agent drawer |
| `--bg-surface` | `#181B20` | Elevated ribbon, floating viewport pill bar, cards, command palette |
| `--bg-hover` | `#222731` | Interactive hover and active row backgrounds |
| `--border-hairline` | `#2A303C` | 1px cool-steel hairline dividers and panel borders |
| `--ink-primary` | `#E6EDF3` | Primary labels, headings, active tab text |
| `--ink-secondary` | `#8B949E` | Metadata, secondary labels, inactive tabs |
| `--ink-muted` | `#5C6573` | Disabled states, grid coordinates, subtle hints |
| `--accent` | `#2F81F7` | Aerospace Electric Blue: primary actions, active selections, focus rings |
| `--accent-hover` | `#3B82F6` | Primary button hover state |
| `--success` | `#3FB950` | Converged / Ready status dot |
| `--warning` | `#D29922` | Running / LES active / cautionary indicators |
| `--danger` | `#F85149` | Divergence / NaN alert / cancel action |

## 4. Typography & Hierarchy
- **UI Font:** `Inter` (11px--13px compact engineering density).
- **Monospace Font:** `JetBrains Mono` with `tabular-nums` for coordinates, Reynolds/Mach numbers, `tau`, residuals, force coefficients (`Cd`, `Cl`), and console logs.
- **Hierarchy:** Tight utilitarian scale (`11px` micro-badges/status bar, `12px` tree items/ribbon labels, `13px` body/chat prose, `14px` section titles).

## 5. Layout, Navigation & Density (SolidCraft Hybrid Shell)
- **Top Bar:** Multi-case document tabs (`Cylinder Re=100`, `Cavity Re=400`, `Supersonic Nozzle`, `+`) + right-aligned `Cmd+K` search pill + `Agent (Cmd+J)` toggle.
- **Workflow Ribbon:** Compact single-row bar (`Domain`, `Physics`, `Mesh`, `Solve`, `Post`) with contextual quick-actions.
- **Left Sidebar (`240px`):** SolidCraft-style Browser/Outline tree (`Domain`, `Geometry` with visibility toggles, `Boundaries` with BC badges, `Solver Backend`, `Results`).
- **Center Viewport (flex-1):** Full-bleed `#1E222A` `wgpu` canvas with top-left telemetry HUD, top-right 3D orientation gizmo, right-edge vertical colorbar, and floating bottom viewport pill bar.
- **Right Drawer (`360px`, toggleable via `Cmd+J`):** Navier-style CFD Agent drawer with run header, tool-call cards, physics tables, and BYOK LLM composer (`Claude / Gemini / OpenAI / Ollama`).
- **Bottom Dock:** Collapsible Console & Live Residuals panel (`160px` when open) above a `24px` status bar.

## 6. Hero / Focal Moment
- **Workbench Mode:** Full-bleed zero-copy 2D/3D flow & CAD viewport with crisp obstacle silhouettes and real-time colormap shading.
- **Agent Split Mode:** Side-by-side Agent reasoning + rendered flow artifact with structured physics metrics.

## 7. Component Geometry & Elevation
- **Crisp Precision:** `4px--6px` radii on buttons, cards, inputs, and floating pills (`9999px` only on status dots).
- **Depth Model:** 1px cool-steel hairlines (`#2A303C`) and subtle tonal surface stepping (`#111214` -> `#181B20` -> `#1E222A`), plus subtle frosted contrast on the floating viewport pill bar.

## 8. Motion & Micro-Interactions
- Snappy `120--160ms` ease-out transitions on hover, drawer toggle, and tab switches.
- Smooth camera orbit/pan/zoom damping in the viewport.
- Respect `prefers-reduced-motion` (disable non-essential transitions when requested).

## 9. Imagery, Media & Iconography
- **Icons:** Crisp monochrome 1.5px vector/geometric glyphs.
- **Viewport Overlays:** 3D orientation axis gizmo, CAD wireframe/mesh overlays, and vertical colorbar with `tabular-nums` min/max ticks.
- **Default Scientific Colormaps:**
  - `Turbo` for velocity magnitude (perceptually uniform)
  - `Inferno` for temperature and Mach shocks (Navier-inspired high contrast)
  - `RdBu` (diverging) for vorticity and pressure
  - `Jet` available as a 1-click toggle for AK-Vortex portfolio parity.

## 10. Interactive States & Edge Cases
- **Validation:** Non-blocking inline validation badges (no `alert()` popups).
- **Convergence / Divergence:** Live status dot + inline warning banner on NaN/divergence.
- **Agent Tool Cards:** Explicit structured cards for `Edit case/...`, `Run solver`, and `Render view` with physics key-value tables.
- **Empty State:** Quick-start benchmark presets (`Cylinder Re=100`, `Cavity Re=400`, `Supersonic Nozzle`).

## 11. Responsive & Platform Targets
- **Primary Target:** macOS Apple Silicon (`Metal` via `wgpu`).
- **Secondary Target:** Linux (`Vulkan` via `wgpu`); Windows (`DX12`) later.
- **Keyboard-First Shortcuts:**
  - `Cmd+K`: Command palette
  - `Cmd+J`: Toggle Navier CFD Agent drawer
  - `Space`: Play / Pause simulation playback
  - `1` / `2` / `3` / `F`: Camera presets (Front / Top / Iso / Fit)

## 12. Hard Exclusions (Anti-Taste)
- Zero ANSYS-style modal dialog cascades.
- Zero generic AI purple/cyan neon mesh gradients or gratuitous glassmorphism.
- Zero Python/matplotlib subprocess or base64 JSON IPC bottlenecks for rendering or report export (native Rust PNG/VTK/SVG export).
- Zero `!important` `border-radius: 0` overrides or low-contrast gray-on-gray text.
