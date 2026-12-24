//! Vanitty: a native terminal on GPUI.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod colors;
mod fonts;
mod keys;
mod layouts;
mod settings;
mod store;
mod terminal;
mod ui;
mod ui_theme;
mod workspace;

use gpui::{App, QuitMode};
use gpui_kit::assets::AllAssets;
use gpui_platform::application;
use vanitty_config::ConfigDir;
use vanitty_host::cli;

use crate::store::Store;

fn main() {
    // Answers --help, or hands the launch to a running Vanitty, and exits.
    let launch = cli::start(ConfigDir::locate().path());
    application().with_assets(AllAssets).run(|cx: &mut App| {
        cx.set_quit_mode(QuitMode::LastWindowClosed);
        fonts::load(cx);
        Store::init(cx);
        gpui_kit::init(cx);
        ui_theme::init(cx);
        workspace::start(launch, cx);
    });
}
