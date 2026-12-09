use gpui::{div, prelude::*, px, rgb, Context, IntoElement};
use vortex_ir::{FieldKind, SolverBackend};

use crate::app::WorkbenchApp;
use crate::state::WorkbenchState;
use crate::theme::{
    ACCENT, BG_CHROME, BG_HOVER, BG_SURFACE, BORDER_HAIRLINE, FONT_MONO, INK_MUTED, INK_PRIMARY,
    INK_SECONDARY,
};

fn section_header(title: &str) -> impl IntoElement {
    div()
        .px(px(10.0))
        .pt(px(10.0))
        .pb(px(4.0))
        .text_size(px(10.0))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(rgb(INK_MUTED))
        .child(title.to_uppercase())
}

pub fn render_browser_tree(
    state: &WorkbenchState,
    cx: &mut Context<WorkbenchApp>,
) -> impl IntoElement {
    let case = state.active_case();

    div()
        .flex()
        .flex_col()
        .w(px(240.0))
        .h_full()
        .bg(rgb(BG_CHROME))
        .border_r_1()
        .border_color(rgb(BORDER_HAIRLINE))
        .overflow_hidden()
        .child(
            div()
                .px(px(10.0))
                .py(px(8.0))
                .border_b_1()
                .border_color(rgb(BORDER_HAIRLINE))
                .text_size(px(11.0))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(rgb(INK_PRIMARY))
                .child("Browser"),
        )
        // Domain & Grid
        .child(section_header("Domain & Physics"))
        .child(
            div()
                .px(px(10.0))
                .py(px(4.0))
                .flex()
                .flex_col()
                .gap(px(3.0))
                .font_family(FONT_MONO)
                .text_size(px(11.0))
                .text_color(rgb(INK_SECONDARY))
                .child(format!("Grid: {} x {}", case.grid.nx, case.grid.ny))
                .child(format!("Re:   {:.1}", case.fluid.reynolds))
                .child(format!("Ma:   {:.2}", case.fluid.mach)),
        )
        // Geometry Entities
        .child(section_header("Geometry"))
        .child(if case.geometry.is_empty() {
            div()
                .px(px(10.0))
                .py(px(4.0))
                .text_size(px(11.0))
                .text_color(rgb(INK_MUTED))
                .child("No internal obstacles")
        } else {
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .px(px(6.0))
                .children(case.geometry.iter().enumerate().map(|(idx, ent)| {
                    let vis_id = ent.id.clone();
                    let del_id = ent.id.clone();
                    div()
                        .id(("geo-item", idx))
                        .flex()
                        .items_center()
                        .justify_between()
                        .px(px(6.0))
                        .py(px(4.0))
                        .rounded(px(4.0))
                        .child(
                            div()
                                .id(("geo-name", idx))
                                .flex_1()
                                .min_w_0()
                                .text_size(px(12.0))
                                .text_color(rgb(if ent.visible {
                                    INK_PRIMARY
                                } else {
                                    INK_MUTED
                                }))
                                .cursor_pointer()
                                .hover(|s| s.bg(rgb(BG_HOVER)))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.state.toggle_geometry_visibility(&vis_id);
                                    cx.notify();
                                }))
                                .child(ent.name.clone()),
                        )
                        .child(
                            div()
                                .id(("geo-remove", idx))
                                .px(px(6.0))
                                .text_size(px(12.0))
                                .text_color(rgb(INK_MUTED))
                                .cursor_pointer()
                                .hover(|s| s.text_color(rgb(INK_PRIMARY)))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.state.remove_geometry(&del_id);
                                    cx.notify();
                                }))
                                .child("x"),
                        )
                        .child(
                            div()
                                .px(px(5.0))
                                .py(px(1.0))
                                .rounded(px(3.0))
                                .bg(rgb(BG_SURFACE))
                                .text_size(px(10.0))
                                .font_family(FONT_MONO)
                                .text_color(rgb(INK_SECONDARY))
                                .child(if ent.visible {
                                    ent.kind_label()
                                } else {
                                    "HIDDEN"
                                }),
                        )
                }))
        })
        // Boundary Conditions
        .child(section_header("Boundaries"))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .px(px(6.0))
                .children(case.boundaries.iter().enumerate().map(|(idx, bc)| {
                    let bc_id = bc.id.clone();
                    div()
                        .id(("bc-item", idx))
                        .flex()
                        .items_center()
                        .justify_between()
                        .px(px(6.0))
                        .py(px(4.0))
                        .rounded(px(4.0))
                        .cursor_pointer()
                        .hover(|s| s.bg(rgb(BG_HOVER)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.state.cycle_boundary_kind(&bc_id);
                            cx.notify();
                        }))
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(rgb(INK_SECONDARY))
                                .child(bc.name.clone()),
                        )
                        .child(
                            div()
                                .px(px(5.0))
                                .py(px(1.0))
                                .rounded(px(3.0))
                                .bg(rgb(BG_SURFACE))
                                .border_1()
                                .border_color(rgb(BORDER_HAIRLINE))
                                .text_size(px(9.0))
                                .font_family(FONT_MONO)
                                .text_color(rgb(ACCENT))
                                .child(bc.kind.short_badge()),
                        )
                })),
        )
        // Solver Backend
        .child(section_header("Solver Backend"))
        .child(
            div()
                .flex()
                .gap(px(4.0))
                .px(px(10.0))
                .py(px(4.0))
                .children(
                    [
                        SolverBackend::GpuLbm,
                        SolverBackend::OpenFoam,
                        SolverBackend::PinnSurrogate,
                    ]
                    .into_iter()
                    .enumerate()
                    .map(|(i, backend)| {
                        let active = case.backend == backend;
                        div()
                            .id(("backend-btn", i))
                            .px(px(7.0))
                            .py(px(3.0))
                            .rounded(px(4.0))
                            .cursor_pointer()
                            .bg(rgb(if active { ACCENT } else { BG_SURFACE }))
                            .border_1()
                            .border_color(rgb(if active { ACCENT } else { BORDER_HAIRLINE }))
                            .text_size(px(10.0))
                            .text_color(rgb(if active { INK_PRIMARY } else { INK_SECONDARY }))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.state.set_backend(backend);
                                cx.notify();
                            }))
                            .child(backend.label())
                    }),
                ),
        )
        // Results Field Selector
        .child(section_header("Results Field"))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .px(px(6.0))
                .children(
                    [
                        FieldKind::VelocityMag,
                        FieldKind::Mach,
                        FieldKind::Pressure,
                        FieldKind::Vorticity,
                        FieldKind::Temperature,
                    ]
                    .into_iter()
                    .enumerate()
                    .map(|(i, field)| {
                        let active = state.active_field == field;
                        div()
                            .id(("field-btn", i))
                            .px(px(8.0))
                            .py(px(4.0))
                            .rounded(px(4.0))
                            .cursor_pointer()
                            .bg(rgb(if active { BG_HOVER } else { BG_CHROME }))
                            .text_size(px(12.0))
                            .text_color(rgb(if active {
                                INK_PRIMARY
                            } else {
                                INK_SECONDARY
                            }))
                            .hover(|s| s.bg(rgb(BG_HOVER)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.state.set_field(field);
                                cx.notify();
                            }))
                            .child(field.label())
                    }),
                ),
        )
}
