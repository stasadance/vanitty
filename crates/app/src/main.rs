//! Vanitty: a native terminal on GPUI.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod colors;
mod fonts;
mod store;
mod terminal;

use gpui::{
    App, AppContext as _, Bounds, Focusable as _, Styled as _, TaskExt as _, WindowBounds,
    WindowOptions, px, size,
};
use gpui_kit::assets::AllAssets;
use gpui_kit::component::Root;
use gpui_platform::application;

use crate::store::Store;
use crate::terminal::{SpawnRequest, TerminalView};

fn main() {
    application().with_assets(AllAssets).run(|cx: &mut App| {
        fonts::load(cx);
        Store::init(cx);
        gpui_kit::component::init(cx);

        let background = Store::term_config(cx, None).background_color;
        let bounds = Bounds::centered(None, size(px(900.), px(600.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                app_id: Some("dev.vanitty.terminal".into()),
                ..Default::default()
            },
            move |window, cx| {
                let view = cx.new(|cx| TerminalView::new(SpawnRequest::default(), window, cx));
                let focus = view.read(cx).focus_handle(cx);
                window.focus(&focus, cx);
                cx.new(|cx| Root::new(view, window, cx).bg(colors::hsla(&background)))
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
