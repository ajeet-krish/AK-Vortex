mod app;
mod components;
mod state;
mod theme;

use gpui::{px, size, App, AppContext, Application, Bounds, KeyBinding, WindowBounds, WindowOptions};

use crate::app::{
    CameraFit, CameraFront, CameraIso, CameraTop, ToggleAgentDrawer, ToggleCommandPalette,
    TogglePlayback, WorkbenchApp,
};

fn main() {
    Application::new().run(|cx: &mut App| {
        cx.bind_keys([
            KeyBinding::new("cmd-k", ToggleCommandPalette, None),
            KeyBinding::new("ctrl-k", ToggleCommandPalette, None),
            KeyBinding::new("cmd-j", ToggleAgentDrawer, None),
            KeyBinding::new("ctrl-j", ToggleAgentDrawer, None),
            KeyBinding::new("space", TogglePlayback, None),
            KeyBinding::new("1", CameraFront, None),
            KeyBinding::new("2", CameraTop, None),
            KeyBinding::new("3", CameraIso, None),
            KeyBinding::new("f", CameraFit, None),
        ]);

        let bounds = Bounds::centered(None, size(px(1440.0), px(900.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |_, cx| cx.new(WorkbenchApp::new),
        )
        .expect("Failed to open AK-Vortex 2.0 window");
    });
}
