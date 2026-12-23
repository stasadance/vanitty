//! Terminal windows, used the way a person would.

use gpui::{TestAppContext, VisualTestContext};
use tempfile::TempDir;
use vanitty_config::{Action, Command, ConfigDir};
use vanitty_host::session::SessionStore;

use super::actions::RunCommand;
use super::layout_picker::LayoutMode;
use super::windows::{self, Contents, Windows};
use super::*;

fn start(cx: &mut TestAppContext) -> TempDir {
    // Terminals read their programs on threads of their own, which wake the test at any time.
    cx.executor().allow_parking();
    let dir = tempfile::tempdir().unwrap();
    cx.update(|cx| {
        cx.set_global(Store::load(ConfigDir::new(dir.path())));
        cx.set_global(Windows::new(SessionStore::load(dir.path())));
        gpui_kit::init(cx);
        actions::init(cx);
    });
    dir
}

/// Opens a window whose program does nothing.
fn open(cx: &mut TestAppContext) -> VisualTestContext {
    let launch = Launch {
        cwd: None,
        command: ["sleep", "100"].map(str::to_owned).into(),
        new_window: false,
    };
    cx.update(|cx| windows::open(Contents::Launch(launch), cx).detach());
    cx.run_until_parked();
    let window = *cx.windows().last().unwrap();
    VisualTestContext::from_window(window, cx)
}

fn workspace(cx: &mut VisualTestContext) -> gpui::Entity<Workspace> {
    cx.update(|window, cx| {
        let root = window
            .root::<gpui_kit::component::Root>()
            .flatten()
            .unwrap();
        root.read(cx).view().clone().downcast().unwrap()
    })
}

fn tabs(cx: &mut VisualTestContext) -> usize {
    let workspace = workspace(cx);
    cx.update(|_, cx| workspace.read(cx).tabs.len())
}

fn pick(action: Action, cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        window.dispatch_action(Box::new(RunCommand(Command::Action(action))), cx);
    });
    cx.run_until_parked();
}

#[gpui::test]
fn menus_wait_for_an_open_prompt(cx: &mut TestAppContext) {
    let _dir = start(cx);
    let mut cx = open(cx);
    pick(Action::TabNew, &mut cx);
    assert_eq!(tabs(&mut cx), 2);
    let workspace = workspace(&mut cx);
    cx.update(|window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.pick_layout(LayoutMode::Open, window, cx);
        });
    });
    cx.run_until_parked();
    pick(Action::TabNew, &mut cx);
    pick(Action::PaneClose, &mut cx);
    assert_eq!(tabs(&mut cx), 2);
}

#[gpui::test]
fn launches_go_to_the_window_used_last(cx: &mut TestAppContext) {
    let _dir = start(cx);
    let mut first = open(cx);
    let mut second = open(cx);
    first.update(|window, _| window.activate_window());
    first.run_until_parked();
    first.deactivate_window();
    cx.run_until_parked();
    let is_first = |cx: &mut TestAppContext, first: &mut VisualTestContext| {
        let used = cx.update(|cx| windows::with_active(cx, |_, window, _| window.window_handle()));
        used == Some(first.update(|window, _| window.window_handle()))
    };
    assert!(is_first(cx, &mut first));
    second.update(|window, _| window.activate_window());
    second.run_until_parked();
    assert!(is_first(cx, &mut second));
}

#[gpui::test]
fn resizing_a_split_gets_saved(cx: &mut TestAppContext) {
    let _dir = start(cx);
    let mut cx = open(cx);
    pick(Action::PaneSplitRight, &mut cx);
    let workspace = workspace(&mut cx);
    cx.update(|window, cx| {
        workspace.update(cx, |workspace, cx| {
            workspace.save_soon = None;
            workspace.resize_split(&tree::Path::new(), window, cx, |split| {
                split.drag_divider(0, 0.3);
            });
            assert!(workspace.save_soon.is_some());
        });
    });
}

#[gpui::test]
fn only_new_keys_and_profiles_change_the_menus(cx: &mut TestAppContext) {
    let _dir = start(cx);
    let keys = |cx: &mut TestAppContext| cx.update(|cx| cx.key_bindings().borrow().version());
    let before = keys(cx);
    cx.update(|cx| Store::update(cx, |settings| settings.term.font_size = 20.));
    assert!(keys(cx) == before);
    let binding = vanitty_config::UserBinding::new("f5", "tab:new");
    cx.update(|cx| Store::update_keybindings(cx, vec![binding]));
    assert!(keys(cx) != before);
}
