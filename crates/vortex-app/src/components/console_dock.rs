use gpui::{div, prelude::*, px, rgb, Context, IntoElement};

use crate::app::WorkbenchApp;
use crate::state::WorkbenchState;
use crate::theme::{
    BG_CHROME, BG_HOVER, BG_SURFACE, BORDER_HAIRLINE, FONT_MONO, INK_MUTED, INK_PRIMARY,
    INK_SECONDARY, SUCCESS, WARNING,
};

pub fn render_console_dock(
    state: &WorkbenchState,
    cx: &mut Context<WorkbenchApp>,
) -> impl IntoElement {
    let case = state.active_case();

    div()
        .flex()
        .flex_col()
        .w_full()
        .bg(rgb(BG_CHROME))
        .border_t_1()
        .border_color(rgb(BORDER_HAIRLINE))
        .when(state.console_open, |el| {
            el.child(
                div()
                    .h(px(140.0))
                    .p(px(10.0))
                    .bg(rgb(BG_SURFACE))
                    .border_b_1()
                    .border_color(rgb(BORDER_HAIRLINE))
                    .flex()
                    .flex_col()
                    .gap(px(3.0))
                    .font_family(FONT_MONO)
                    .text_size(px(11.0))
                    .text_color(rgb(INK_SECONDARY))
                    .overflow_hidden()
                    .children(state.console_logs.iter().rev().take(7).rev().map(|line| {
                        div().child(line.clone())
                    })),
            )
        })
        // Status Bar
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .h(px(24.0))
                .px(px(12.0))
                .font_family(FONT_MONO)
                .text_size(px(11.0))
                .text_color(rgb(INK_SECONDARY))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .w(px(7.0))
                                        .h(px(7.0))
                                        .rounded(px(9999.0))
                                        .bg(rgb(if state.playing { WARNING } else { SUCCESS })),
                                )
                                .child(if state.playing { "Playing" } else { "Ready" }),
                        )
                        .child(format!("LBM: {}", state.lbm.backend_label()))
                        .child(format!("Step: {}", state.telemetry.step))
                        .child(format!("Res: {:.2e}", state.telemetry.residual))
                        .child(format!("Grid: {}x{}", case.grid.nx, case.grid.ny))
                        .child(format!("Re: {:.0}", case.fluid.reynolds)),
                )
                .child(
                    div()
                        .id("console-toggle-btn")
                        .px(px(8.0))
                        .py(px(2.0))
                        .rounded(px(4.0))
                        .cursor_pointer()
                        .text_color(rgb(INK_MUTED))
                        .hover(|s| s.bg(rgb(BG_HOVER)).text_color(rgb(INK_PRIMARY)))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.state.console_open = !this.state.console_open;
                            cx.notify();
                        }))
                        .child(if state.console_open {
                            "Hide Console"
                        } else {
                            "Console"
                        }),
                ),
        )
}
