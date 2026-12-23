//! Vanitty: a native terminal on GPUI.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod colors;
mod fonts;
mod terminal_view;

use gpui::{
    App, AppContext as _, Bounds, Focusable as _, TaskExt as _, WindowBounds, WindowOptions, px,
    size,
};
use gpui_platform::application;
use vanitty_config::ConfigDir;

use crate::terminal_view::TerminalView;

fn main() {
    application().run(|cx: &mut App| {
        fonts::load(cx);
        let config = ConfigDir::locate();
        let settings = config
            .load_settings()
            .map(|loaded| loaded.value)
            .unwrap_or_default();
        let themes = config.load_themes();
        let (resolved, _notes) = settings.resolve(&themes, &[]);
        let term_config = resolved.profile_config(None);

        let bounds = Bounds::centered(None, size(px(900.), px(600.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                app_id: Some("dev.vanitty.terminal".into()),
                ..Default::default()
            },
            |window, cx| {
                let view = cx.new(|cx| TerminalView::new(term_config, window, cx));
                let focus = view.read(cx).focus_handle(cx);
                window.focus(&focus, cx);
                view
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
