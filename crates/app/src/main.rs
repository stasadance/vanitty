//! Vanitty: a native terminal on GPUI.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod colors;
mod fonts;
mod store;
mod terminal;

use gpui::{
    App, AppContext as _, Bounds, Focusable as _, TaskExt as _, WindowBounds, WindowOptions, px,
    size,
};
use gpui_platform::application;

use crate::store::Store;
use crate::terminal::{SpawnRequest, TerminalView};

fn main() {
    application().run(|cx: &mut App| {
        fonts::load(cx);
        Store::init(cx);

        let bounds = Bounds::centered(None, size(px(900.), px(600.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                app_id: Some("dev.vanitty.terminal".into()),
                ..Default::default()
            },
            |window, cx| {
                let view = cx.new(|cx| TerminalView::new(SpawnRequest::default(), window, cx));
                let focus = view.read(cx).focus_handle(cx);
                window.focus(&focus, cx);
                view
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
