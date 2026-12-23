//! Vanitty: a native terminal on GPUI.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod colors;
mod fonts;
mod store;
mod terminal_view;

use gpui::{
    App, AppContext as _, Bounds, Focusable as _, TaskExt as _, WindowBounds, WindowOptions, px,
    size,
};
use gpui_platform::application;

use crate::store::Store;
use crate::terminal_view::TerminalView;

fn main() {
    application().run(|cx: &mut App| {
        fonts::load(cx);
        Store::init(cx);
        let term_config = Store::term_config(cx, None);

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
