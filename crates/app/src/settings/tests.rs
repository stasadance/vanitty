//! The settings, used the way a person would.

use std::time::Duration;

use gpui::{AppContext as _, Modifiers, TestAppContext, VisualTestContext, point, size};
use gpui_kit::component::Root;
use tempfile::TempDir;
use vanitty_config::{ConfigDir, FIELDS};

use super::SettingsView;
use super::page::Page;
use crate::store::Store;
use crate::ui::dp;

/// Shows the settings of a new config folder.
fn open(cx: &mut TestAppContext) -> (TempDir, VisualTestContext) {
    let dir = tempfile::tempdir().unwrap();
    cx.update(|cx| {
        crate::fonts::load(cx);
        cx.set_global(Store::load(ConfigDir::new(dir.path())));
        gpui_kit::init(cx);
        crate::ui_theme::init(cx);
    });
    let window = cx.add_window(|window, cx| {
        let settings = cx.new(|cx| SettingsView::new(window, cx));
        Root::new(settings, window, cx)
    });
    let cx = VisualTestContext::from_window(window.into(), cx);
    cx.simulate_resize(size(dp(960.), dp(660.)));
    cx.run_until_parked();
    (dir, cx)
}

fn is_shown(selector: String, cx: &mut VisualTestContext) -> bool {
    cx.debug_bounds(Box::leak(selector.into_boxed_str()))
        .is_some()
}

/// Presses what `selector` names, `right` pixels from its right edge or in
/// its middle.
fn press(selector: String, right: Option<f32>, cx: &mut VisualTestContext) {
    let name: &'static str = Box::leak(selector.into_boxed_str());
    let bounds = cx
        .debug_bounds(name)
        .unwrap_or_else(|| panic!("{name} isn't shown"));
    let x = right.map_or(bounds.center().x, |right| bounds.right() - dp(right));
    cx.simulate_click(point(x, bounds.center().y), Modifiers::default());
    cx.run_until_parked();
}

fn go(page: Page, cx: &mut VisualTestContext) {
    press(format!("page:{}", page.info().title), None, cx);
}

#[gpui::test]
fn every_setting_can_be_reached(cx: &mut TestAppContext) {
    let (_dir, mut cx) = open(cx);
    for page in Page::ALL {
        go(page, &mut cx);
        let own = FIELDS.iter().filter(|f| page == Page::Settings(f.category));
        // Legacy settings only show up once they're set.
        for field in own.filter(|f| !f.legacy) {
            let is_shown = is_shown(format!("setting:{}", field.key), &mut cx);
            assert!(is_shown, "{} isn't on its page", field.key);
        }
    }
}

#[gpui::test]
fn a_switch_saves_after_a_moment(cx: &mut TestAppContext) {
    let (dir, mut cx) = open(cx);
    let saved = || std::fs::read_to_string(dir.path().join("settings.json")).unwrap_or_default();
    go(Page::Settings(vanitty_config::Category::Terminal), &mut cx);
    press("setting:copyOnSelect".into(), Some(60.), &mut cx);
    cx.update(|_, cx| assert!(Store::global(cx).settings.term.copy_on_select));
    assert!(!saved().contains("copyOnSelect"));
    cx.executor().advance_clock(Duration::from_secs(1));
    cx.run_until_parked();
    assert!(saved().contains("\"copyOnSelect\": true"));
}
