use std::time::Duration;
use gpui::{
    actions, div, prelude::*, px, rgb, Context, FocusHandle, Focusable, IntoElement, Window,
};
use vortex_render::CameraPreset;

use crate::components::{
    agent_drawer, browser_tree, command_palette, console_dock, ribbon, viewport_pane,
};
use crate::state::WorkbenchState;
use crate::theme::{BG_CHROME, FONT_UI, INK_PRIMARY};

actions!(
    vortex_app,
    [
        ToggleCommandPalette,
        ToggleAgentDrawer,
        ToggleRun,
        CameraFront,
        CameraTop,
        CameraIso,
        CameraFit,
    ]
);

pub struct WorkbenchApp {
    pub state: WorkbenchState,
    pub focus_handle: FocusHandle,
}

impl WorkbenchApp {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            state: WorkbenchState::new(),
            focus_handle: cx.focus_handle(),
        }
    }

    fn on_toggle_command_palette(
        &mut self,
        _: &ToggleCommandPalette,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.state.command_palette_open = !self.state.command_palette_open;
        cx.notify();
    }

    fn on_toggle_agent_drawer(
        &mut self,
        _: &ToggleAgentDrawer,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.state.agent_drawer_open = !self.state.agent_drawer_open;
        cx.notify();
    }

    fn on_toggle_run(
        &mut self,
        _: &ToggleRun,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.state.running {
            self.stop_run(cx);
        } else {
            self.start_run(cx);
        }
    }

    /// Begin a continuous run, stepping the solver in bounded chunks on a timer
    /// so the interface stays responsive, and stopping on cancel or divergence.
    pub fn start_run(&mut self, cx: &mut Context<Self>) {
        if self.state.running {
            return;
        }
        self.state.begin_run();
        cx.notify();
        cx.spawn(async move |this, cx| {
            loop {
                let keep_going = this.update(cx, |this, _| this.state.run_chunk(50));
                match keep_going {
                    Ok(true) => {}
                    Ok(false) | Err(_) => break,
                }
                cx.background_executor().timer(Duration::from_millis(16)).await;
            }
        })
        .detach();
    }

    pub fn stop_run(&mut self, cx: &mut Context<Self>) {
        self.state.end_run("cancelled by user");
        cx.notify();
    }

    fn on_camera_front(
        &mut self,
        _: &CameraFront,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.state.apply_camera_preset(CameraPreset::Front);
        cx.notify();
    }

    fn on_camera_top(&mut self, _: &CameraTop, _window: &mut Window, cx: &mut Context<Self>) {
        self.state.apply_camera_preset(CameraPreset::Top);
        cx.notify();
    }

    fn on_camera_iso(&mut self, _: &CameraIso, _window: &mut Window, cx: &mut Context<Self>) {
        self.state.apply_camera_preset(CameraPreset::Iso);
        cx.notify();
    }

    fn on_camera_fit(&mut self, _: &CameraFit, _window: &mut Window, cx: &mut Context<Self>) {
        self.state.apply_camera_preset(CameraPreset::Fit);
        cx.notify();
    }
}

impl Focusable for WorkbenchApp {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for WorkbenchApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::on_toggle_command_palette))
            .on_action(cx.listener(Self::on_toggle_agent_drawer))
            .on_action(cx.listener(Self::on_toggle_run))
            .on_action(cx.listener(Self::on_camera_front))
            .on_action(cx.listener(Self::on_camera_top))
            .on_action(cx.listener(Self::on_camera_iso))
            .on_action(cx.listener(Self::on_camera_fit))
            .flex()
            .flex_col()
            .size_full()
            .relative()
            .bg(rgb(BG_CHROME))
            .text_color(rgb(INK_PRIMARY))
            .font_family(FONT_UI)
            .text_size(px(12.0))
            .child(ribbon::render_ribbon(&self.state, cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .child(browser_tree::render_browser_tree(&self.state, cx))
                    .child(viewport_pane::render_viewport_pane(&self.state, cx))
                    .when(self.state.agent_drawer_open, |el| {
                        el.child(agent_drawer::render_agent_drawer(&self.state, cx))
                    }),
            )
            .child(console_dock::render_console_dock(&self.state, cx))
            .when(self.state.command_palette_open, |el| {
                el.child(command_palette::render_command_palette(&self.state, cx))
            })
    }
}
