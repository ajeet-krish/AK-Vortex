use gpui::{div, prelude::*, px, rgb, Context, IntoElement};

use crate::app::WorkbenchApp;
use crate::state::WorkbenchState;
use crate::theme::{
    ACCENT, BG_CHROME, BG_HOVER, BG_SURFACE, BORDER_HAIRLINE, FONT_MONO, INK_MUTED, INK_PRIMARY,
    INK_SECONDARY, SUCCESS,
};

pub fn render_agent_drawer(
    state: &WorkbenchState,
    cx: &mut Context<WorkbenchApp>,
) -> impl IntoElement {
    let active_case = state.active_case();

    div()
        .flex()
        .flex_col()
        .w(px(360.0))
        .h_full()
        .bg(rgb(BG_CHROME))
        .border_l_1()
        .border_color(rgb(BORDER_HAIRLINE))
        // Drawer Header
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .px(px(12.0))
                .py(px(8.0))
                .border_b_1()
                .border_color(rgb(BORDER_HAIRLINE))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(div().w(px(7.0)).h(px(7.0)).rounded(px(9999.0)).bg(rgb(SUCCESS)))
                        .child(
                            div()
                                .text_size(px(12.0))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(rgb(INK_PRIMARY))
                                .child("CFD Agent"),
                        ),
                )
                .child(
                    div()
                        .id("close-agent-btn")
                        .px(px(6.0))
                        .py(px(2.0))
                        .rounded(px(4.0))
                        .cursor_pointer()
                        .text_size(px(11.0))
                        .text_color(rgb(INK_SECONDARY))
                        .hover(|s| s.bg(rgb(BG_HOVER)))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.state.agent_drawer_open = false;
                            cx.notify();
                        }))
                        .child("Hide"),
                ),
        )
        // Conversation Thread
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .p(px(12.0))
                .gap(px(10.0))
                .overflow_hidden()
                .children(state.agent_messages.iter().map(|msg| {
                    let is_user = msg.role == "user";
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .p(px(10.0))
                        .rounded(px(6.0))
                        .bg(rgb(if is_user { BG_SURFACE } else { BG_CHROME }))
                        .border_1()
                        .border_color(rgb(BORDER_HAIRLINE))
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(rgb(INK_PRIMARY))
                                .child(msg.text.clone()),
                        )
                        .when(!msg.tool_calls.is_empty(), |el| {
                            el.child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(4.0))
                                    .children(msg.tool_calls.iter().map(|tc| {
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .px(px(8.0))
                                            .py(px(4.0))
                                            .rounded(px(4.0))
                                            .bg(rgb(BG_SURFACE))
                                            .border_1()
                                            .border_color(rgb(BORDER_HAIRLINE))
                                            .font_family(FONT_MONO)
                                            .text_size(px(11.0))
                                            .child(
                                                div()
                                                    .text_color(rgb(ACCENT))
                                                    .child(tc.label.clone()),
                                            )
                                            .child(
                                                div()
                                                    .text_color(rgb(INK_MUTED))
                                                    .child(tc.detail.clone()),
                                            )
                                    })),
                            )
                        })
                        .when(!msg.metrics.is_empty(), |el| {
                            el.child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .mt(px(2.0))
                                    .rounded(px(4.0))
                                    .border_1()
                                    .border_color(rgb(BORDER_HAIRLINE))
                                    .children(msg.metrics.iter().map(|(k, v)| {
                                        div()
                                            .flex()
                                            .justify_between()
                                            .px(px(8.0))
                                            .py(px(3.0))
                                            .border_b_1()
                                            .border_color(rgb(BORDER_HAIRLINE))
                                            .text_size(px(11.0))
                                            .child(
                                                div()
                                                    .text_color(rgb(INK_SECONDARY))
                                                    .child(k.clone()),
                                            )
                                            .child(
                                                div()
                                                    .font_family(FONT_MONO)
                                                    .text_color(rgb(INK_PRIMARY))
                                                    .child(v.clone()),
                                            )
                                    })),
                            )
                        })
                })),
        )
        // Composer Footer (BYOK Model Badge)
        .child(
            div()
                .p(px(10.0))
                .border_t_1()
                .border_color(rgb(BORDER_HAIRLINE))
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .px(px(10.0))
                        .py(px(8.0))
                        .rounded(px(6.0))
                        .bg(rgb(BG_SURFACE))
                        .border_1()
                        .border_color(rgb(BORDER_HAIRLINE))
                        .text_size(px(12.0))
                        .text_color(rgb(INK_MUTED))
                        .child(format!(
                            "Ask CFD Agent about {} (BYOK tools ready in Phase 5)...",
                            active_case.name
                        )),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .font_family(FONT_MONO)
                        .text_size(px(10.0))
                        .text_color(rgb(INK_MUTED))
                        .child("Provider: BYOK (Claude / Gemini / OpenAI / Ollama)")
                        .child("Tools: IR + Solver"),
                ),
        )
}
