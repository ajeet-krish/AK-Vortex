use gpui::{div, prelude::*, px, rgb, Context, IntoElement};

use crate::app::WorkbenchApp;
use crate::state::{RibbonTab, WorkbenchState};
use crate::theme::{
    ACCENT, BG_CHROME, BG_HOVER, BG_SURFACE, BORDER_HAIRLINE, FONT_MONO, INK_MUTED, INK_PRIMARY,
    INK_SECONDARY,
};

pub fn render_ribbon(state: &WorkbenchState, cx: &mut Context<WorkbenchApp>) -> impl IntoElement {
    let active_case = state.active_case();

    div()
        .flex()
        .flex_col()
        .w_full()
        .bg(rgb(BG_CHROME))
        .border_b_1()
        .border_color(rgb(BORDER_HAIRLINE))
        // Top Document Tabs Bar
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .h(px(36.0))
                .px(px(12.0))
                .border_b_1()
                .border_color(rgb(BORDER_HAIRLINE))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            div()
                                .px(px(8.0))
                                .py(px(3.0))
                                .rounded(px(4.0))
                                .bg(rgb(BG_SURFACE))
                                .border_1()
                                .border_color(rgb(BORDER_HAIRLINE))
                                .text_size(px(11.0))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(rgb(ACCENT))
                                .child("AK-VORTEX"),
                        )
                        .children(state.cases.iter().enumerate().map(|(idx, case)| {
                            let is_active = idx == state.active_case_idx;
                            div()
                                .id(("case-tab", idx))
                                .px(px(10.0))
                                .py(px(4.0))
                                .rounded(px(5.0))
                                .cursor_pointer()
                                .bg(rgb(if is_active { BG_SURFACE } else { BG_CHROME }))
                                .border_1()
                                .border_color(rgb(if is_active {
                                    BORDER_HAIRLINE
                                } else {
                                    BG_CHROME
                                }))
                                .text_size(px(12.0))
                                .text_color(rgb(if is_active {
                                    INK_PRIMARY
                                } else {
                                    INK_SECONDARY
                                }))
                                .hover(|s| s.bg(rgb(BG_HOVER)))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.state.select_case(idx);
                                    cx.notify();
                                }))
                                .child(case.name.clone())
                        })),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .id("cmd-palette-btn")
                                .px(px(10.0))
                                .py(px(4.0))
                                .rounded(px(5.0))
                                .bg(rgb(BG_SURFACE))
                                .border_1()
                                .border_color(rgb(BORDER_HAIRLINE))
                                .text_size(px(11.0))
                                .text_color(rgb(INK_SECONDARY))
                                .font_family(FONT_MONO)
                                .cursor_pointer()
                                .hover(|s| s.bg(rgb(BG_HOVER)).text_color(rgb(INK_PRIMARY)))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.state.command_palette_open =
                                        !this.state.command_palette_open;
                                    cx.notify();
                                }))
                                .child("Search commands  Cmd+K"),
                        )
                        .child(
                            div()
                                .id("agent-toggle-btn")
                                .px(px(10.0))
                                .py(px(4.0))
                                .rounded(px(5.0))
                                .cursor_pointer()
                                .bg(rgb(if state.agent_drawer_open {
                                    ACCENT
                                } else {
                                    BG_SURFACE
                                }))
                                .border_1()
                                .border_color(rgb(if state.agent_drawer_open {
                                    ACCENT
                                } else {
                                    BORDER_HAIRLINE
                                }))
                                .text_size(px(11.0))
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(rgb(INK_PRIMARY))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.state.agent_drawer_open = !this.state.agent_drawer_open;
                                    cx.notify();
                                }))
                                .child("Agent  Cmd+J"),
                        ),
                ),
        )
        // Compact SolidCraft Workflow Ribbon
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .h(px(34.0))
                .px(px(12.0))
                .bg(rgb(BG_SURFACE))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .children(RibbonTab::ALL.iter().enumerate().map(|(i, tab)| {
                            let is_active = *tab == state.active_ribbon_tab;
                            let tab_val = *tab;
                            div()
                                .id(("ribbon-tab", i))
                                .px(px(10.0))
                                .py(px(4.0))
                                .rounded(px(4.0))
                                .cursor_pointer()
                                .bg(rgb(if is_active { BG_HOVER } else { BG_SURFACE }))
                                .text_size(px(12.0))
                                .font_weight(if is_active {
                                    gpui::FontWeight::SEMIBOLD
                                } else {
                                    gpui::FontWeight::NORMAL
                                })
                                .text_color(rgb(if is_active {
                                    INK_PRIMARY
                                } else {
                                    INK_SECONDARY
                                }))
                                .hover(|s| s.bg(rgb(BG_HOVER)))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.state.active_ribbon_tab = tab_val;
                                    cx.notify();
                                }))
                                .child(tab.label())
                        })),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .text_size(px(11.0))
                        .font_family(FONT_MONO)
                        .text_color(rgb(INK_MUTED))
                        .child(format!("Backend: {}", active_case.backend.label()))
                        .child(format!(
                            "{}x{}",
                            active_case.grid.nx, active_case.grid.ny
                        ))
                        .child(
                            div()
                                .id("run-step-btn")
                                .px(px(10.0))
                                .py(px(3.0))
                                .rounded(px(4.0))
                                .bg(rgb(ACCENT))
                                .text_color(rgb(INK_PRIMARY))
                                .font_family(crate::theme::FONT_UI)
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.state.step_playback();
                                    cx.notify();
                                }))
                                .child("Step +50"),
                        ),
                ),
        )
}
