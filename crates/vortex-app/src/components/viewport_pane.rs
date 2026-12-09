use gpui::{div, img, prelude::*, px, rgb, Context, IntoElement};
use vortex_ir::Colormap;
use vortex_render::{sample_colormap, CameraPreset};

use crate::app::WorkbenchApp;
use crate::state::WorkbenchState;
use crate::theme::{
    ACCENT, BG_CANVAS, BG_CHROME, BG_HOVER, BG_SURFACE, BORDER_HAIRLINE, DANGER, FONT_MONO,
    INK_PRIMARY, INK_SECONDARY, SUCCESS,
};

fn rgba_to_u32(c: [u8; 4]) -> u32 {
    ((c[0] as u32) << 16) | ((c[1] as u32) << 8) | (c[2] as u32)
}

pub fn render_viewport_pane(
    state: &WorkbenchState,
    cx: &mut Context<WorkbenchApp>,
) -> impl IntoElement {
    let case = state.active_case();
    let colorbar_steps = (0..16)
        .rev()
        .map(|i| {
            let t = (i as f32) / 15.0;
            rgba_to_u32(sample_colormap(state.active_colormap, t))
        })
        .collect::<Vec<_>>();

    div()
        .flex_1()
        .h_full()
        .relative()
        .bg(rgb(BG_CANVAS))
        .overflow_hidden()
        .flex()
        .items_center()
        .justify_center()
        // Rendered wgpu / software preview image
        .when_some(state.rendered_image.clone(), |el, render_img| {
            el.child(
                img(render_img)
                    .size_full()
                    .object_fit(gpui::ObjectFit::Contain),
            )
        })
        // Top-Left Telemetry HUD
        .child(
            div()
                .absolute()
                .top(px(12.0))
                .left(px(12.0))
                .px(px(10.0))
                .py(px(6.0))
                .rounded(px(6.0))
                .bg(rgb(BG_CHROME))
                .border_1()
                .border_color(rgb(BORDER_HAIRLINE))
                .flex()
                .items_center()
                .gap(px(12.0))
                .font_family(FONT_MONO)
                .text_size(px(11.0))
                .text_color(rgb(INK_SECONDARY))
                .child(
                    div()
                        .text_color(rgb(INK_PRIMARY))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .child(state.active_field.label()),
                )
                .child(format!("Re {:.0}", case.fluid.reynolds))
                .child(format!("Ma {:.2}", case.fluid.mach))
                .child(format!("Step {}", state.frame_step))
                .child(format!("|V| {:.4}", state.telemetry.max_speed))
                .child(format!("Cd {:.3}", state.telemetry.cd))
                .child(format!("Res {:.1e}", state.telemetry.residual))
                .when(state.telemetry.diverged, |el| {
                    el.child(
                        div()
                            .px(px(6.0))
                            .py(px(1.0))
                            .rounded(px(3.0))
                            .bg(rgb(DANGER))
                            .text_color(rgb(INK_PRIMARY))
                            .child("DIVERGED"),
                    )
                }),
        )
        // Top-Right 3D Orientation Gizmo
        .child(
            div()
                .absolute()
                .top(px(12.0))
                .right(px(16.0))
                .w(px(56.0))
                .h(px(56.0))
                .rounded(px(6.0))
                .bg(rgb(BG_CHROME))
                .border_1()
                .border_color(rgb(BORDER_HAIRLINE))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(2.0))
                .font_family(FONT_MONO)
                .text_size(px(10.0))
                .child(
                    div()
                        .text_color(rgb(SUCCESS))
                        .child("Y+"),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(6.0))
                        .child(div().text_color(rgb(ACCENT)).child("Z"))
                        .child(div().text_color(rgb(DANGER)).child("X+")),
                ),
        )
        // Right-Aligned Vertical Colorbar
        .child(
            div()
                .absolute()
                .right(px(16.0))
                .top(px(88.0))
                .p(px(6.0))
                .rounded(px(6.0))
                .bg(rgb(BG_CHROME))
                .border_1()
                .border_color(rgb(BORDER_HAIRLINE))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(4.0))
                .font_family(FONT_MONO)
                .text_size(px(10.0))
                .text_color(rgb(INK_SECONDARY))
                .child(format!("{:.3}", state.field_max))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .w(px(12.0))
                        .rounded(px(2.0))
                        .overflow_hidden()
                        .children(colorbar_steps.into_iter().map(|hex| {
                            div().w(px(12.0)).h(px(10.0)).bg(rgb(hex))
                        })),
                )
                .child(format!("{:.3}", state.field_min))
                .child(
                    div()
                        .text_color(rgb(INK_PRIMARY))
                        .child(state.active_colormap.label()),
                ),
        )
        // Floating Bottom SolidCraft Pill Toolbar
        .child(
            div()
                .absolute()
                .bottom(px(16.0))
                .px(px(10.0))
                .py(px(6.0))
                .rounded(px(8.0))
                .bg(rgb(BG_SURFACE))
                .border_1()
                .border_color(rgb(BORDER_HAIRLINE))
                .flex()
                .items_center()
                .gap(px(6.0))
                // Camera Presets
                .children(
                    [
                        ("1 Front", CameraPreset::Front),
                        ("2 Top", CameraPreset::Top),
                        ("3 Iso", CameraPreset::Iso),
                        ("F Fit", CameraPreset::Fit),
                    ]
                    .into_iter()
                    .enumerate()
                    .map(|(i, (label, preset))| {
                        div()
                            .id(("cam-preset", i))
                            .px(px(7.0))
                            .py(px(3.0))
                            .rounded(px(4.0))
                            .cursor_pointer()
                            .text_size(px(11.0))
                            .font_family(FONT_MONO)
                            .text_color(rgb(INK_SECONDARY))
                            .hover(|s| s.bg(rgb(BG_HOVER)).text_color(rgb(INK_PRIMARY)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.state.apply_camera_preset(preset);
                                cx.notify();
                            }))
                            .child(label)
                    }),
                )
                .child(div().w(px(1.0)).h(px(16.0)).bg(rgb(BORDER_HAIRLINE)))
                // Colormap Switcher
                .children(
                    [
                        Colormap::Turbo,
                        Colormap::Inferno,
                        Colormap::RdBu,
                        Colormap::Jet,
                    ]
                    .into_iter()
                    .enumerate()
                    .map(|(i, cmap)| {
                        let active = state.active_colormap == cmap;
                        div()
                            .id(("cmap-btn", i))
                            .px(px(7.0))
                            .py(px(3.0))
                            .rounded(px(4.0))
                            .cursor_pointer()
                            .bg(rgb(if active { ACCENT } else { BG_SURFACE }))
                            .text_size(px(11.0))
                            .text_color(rgb(if active {
                                INK_PRIMARY
                            } else {
                                INK_SECONDARY
                            }))
                            .hover(|s| s.bg(rgb(if active { ACCENT } else { BG_HOVER })))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.state.set_colormap(cmap);
                                cx.notify();
                            }))
                            .child(cmap.label())
                    }),
                )
                .child(div().w(px(1.0)).h(px(16.0)).bg(rgb(BORDER_HAIRLINE)))
                // Run / Pause control
                .child(
                    div()
                        .id("play-pause-btn")
                        .px(px(8.0))
                        .py(px(3.0))
                        .rounded(px(4.0))
                        .cursor_pointer()
                        .bg(rgb(if state.running { ACCENT } else { BG_HOVER }))
                        .text_size(px(11.0))
                        .font_family(FONT_MONO)
                        .text_color(rgb(INK_PRIMARY))
                        .on_click(cx.listener(|this, _, _, cx| {
                            if this.state.running {
                                this.stop_run(cx);
                            } else {
                                this.start_run(cx);
                            }
                        }))
                        .child(if state.running { "Pause" } else { "Run" }),
                ),
        )
}
