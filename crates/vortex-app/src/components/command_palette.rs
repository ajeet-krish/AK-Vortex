use gpui::{div, prelude::*, px, rgb, Context, IntoElement};
use vortex_ir::{Colormap, SolverBackend};
use vortex_render::CameraPreset;

use crate::app::WorkbenchApp;
use crate::state::WorkbenchState;
use crate::theme::{
    ACCENT, BG_CHROME, BG_HOVER, BG_SURFACE, BORDER_HAIRLINE, FONT_MONO, INK_MUTED, INK_PRIMARY,
    INK_SECONDARY,
};

pub fn render_command_palette(
    _state: &WorkbenchState,
    cx: &mut Context<WorkbenchApp>,
) -> impl IntoElement {
    let commands: Vec<(&'static str, &'static str)> = vec![
        ("Switch Case: Cylinder Re=100", "Case"),
        ("Switch Case: Cavity Re=400", "Case"),
        ("Switch Case: Supersonic Nozzle", "Case"),
        ("Colormap: Turbo (Velocity)", "View"),
        ("Colormap: Inferno (Shock / Thermal)", "View"),
        ("Colormap: RdBu (Vorticity / Pressure)", "View"),
        ("Colormap: Jet (Legacy Portfolio)", "View"),
        ("Backend: Native GPU-LBM", "Solver"),
        ("Backend: OpenFOAM Adapter", "Solver"),
        ("Backend: PINN Surrogate", "Solver"),
        ("Camera: Reset Fit (F)", "Camera"),
        ("Toggle CFD Agent Drawer (Cmd+J)", "Panel"),
        ("Toggle Console Dock", "Panel"),
        ("Export OpenFOAM Case", "Export"),
        ("Export VTK Field", "Export"),
    ];

    div()
        .absolute()
        .inset_0()
        .flex()
        .justify_center()
        .pt(px(80.0))
        .child(
            div()
                .w(px(480.0))
                .rounded(px(8.0))
                .bg(rgb(BG_SURFACE))
                .border_1()
                .border_color(rgb(ACCENT))
                .overflow_hidden()
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px(px(12.0))
                        .py(px(10.0))
                        .bg(rgb(BG_CHROME))
                        .border_b_1()
                        .border_color(rgb(BORDER_HAIRLINE))
                        .child(
                            div()
                                .text_size(px(12.0))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(rgb(INK_PRIMARY))
                                .child("Command Palette (Cmd+K)"),
                        )
                        .child(
                            div()
                                .id("close-palette-btn")
                                .px(px(6.0))
                                .py(px(2.0))
                                .rounded(px(4.0))
                                .cursor_pointer()
                                .text_size(px(11.0))
                                .text_color(rgb(INK_SECONDARY))
                                .hover(|s| s.bg(rgb(BG_HOVER)))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.state.command_palette_open = false;
                                    cx.notify();
                                }))
                                .child("Esc"),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .p(px(6.0))
                        .gap(px(2.0))
                        .children(commands.into_iter().enumerate().map(|(idx, (title, cat))| {
                            div()
                                .id(("palette-cmd", idx))
                                .flex()
                                .items_center()
                                .justify_between()
                                .px(px(10.0))
                                .py(px(6.0))
                                .rounded(px(4.0))
                                .cursor_pointer()
                                .hover(|s| s.bg(rgb(BG_HOVER)))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    match idx {
                                        0 => this.state.select_case(0),
                                        1 => this.state.select_case(1),
                                        2 => this.state.select_case(2),
                                        3 => this.state.set_colormap(Colormap::Turbo),
                                        4 => this.state.set_colormap(Colormap::Inferno),
                                        5 => this.state.set_colormap(Colormap::RdBu),
                                        6 => this.state.set_colormap(Colormap::Jet),
                                        7 => this.state.set_backend(SolverBackend::GpuLbm),
                                        8 => this.state.set_backend(SolverBackend::OpenFoam),
                                        9 => this.state.set_backend(SolverBackend::PinnSurrogate),
                                        10 => this.state.apply_camera_preset(CameraPreset::Fit),
                                        11 => {
                                            this.state.agent_drawer_open =
                                                !this.state.agent_drawer_open
                                        }
                                        12 => this.state.console_open = !this.state.console_open,
                                        13 => {
                                            let _ = this.state.export_openfoam_case();
                                        }
                                        14 => {
                                            let _ = this.state.export_vtk();
                                        }
                                        _ => {}
                                    }
                                    this.state.command_palette_open = false;
                                    cx.notify();
                                }))
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .text_color(rgb(INK_PRIMARY))
                                        .child(title),
                                )
                                .child(
                                    div()
                                        .font_family(FONT_MONO)
                                        .text_size(px(10.0))
                                        .text_color(rgb(INK_MUTED))
                                        .child(cat),
                                )
                        })),
                ),
        )
}
