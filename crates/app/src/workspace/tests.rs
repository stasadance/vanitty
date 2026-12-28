//! Terminal windows, used the way a person would.

use gpui::{TestAppContext, VisualTestContext, px};
use gpui_kit::component::WindowExt as _;
use tempfile::TempDir;
use vanitty_config::{Action, Command, ConfigDir, Profile};
use vanitty_host::session::SessionStore;

use super::actions::RunCommand;
use super::layout_picker::LayoutMode;
use super::panes::PaneRequest;
use super::windows::{self, Contents, Windows};
use super::*;
use crate::ui::dp;

fn start(cx: &mut TestAppContext) -> TempDir {
    // Terminals read their programs on threads of their own, which wake the test at any time.
    cx.executor().allow_parking();
    let dir = tempfile::tempdir().unwrap();
    cx.update(|cx| {
        cx.set_global(Store::load(ConfigDir::new(dir.path())));
        cx.set_global(Windows::new(SessionStore::load(dir.path())));
        gpui_kit::init(cx);
        actions::init(cx);
        crate::ui_theme::init(cx);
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
fn about_opens_a_tab_that_isnt_saved(cx: &mut TestAppContext) {
    let _dir = start(cx);
    let mut cx = open(cx);
    pick(Action::AppAbout, &mut cx);
    assert_eq!(tabs(&mut cx), 2);
    let workspace = workspace(&mut cx);
    workspace.update(&mut cx, |workspace, cx| {
        assert_eq!(workspace.snapshot(cx).panes.len(), 1);
    });
}

#[gpui::test]
fn checking_for_updates_always_answers(cx: &mut TestAppContext) {
    let _dir = start(cx);
    cx.update(updates::start);
    let mut cx = open(cx);
    // Debug builds can't update, which nobody is told unless they ask.
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(11));
    cx.run_until_parked();
    let toasts =
        |cx: &mut VisualTestContext| cx.update(|window, cx| window.notifications(cx).len());
    assert_eq!(toasts(&mut cx), 0);
    pick(Action::AppCheckForUpdates, &mut cx);
    assert_eq!(toasts(&mut cx), 2);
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

#[gpui::test]
fn arrow_keys_move_between_panes(cx: &mut TestAppContext) {
    let _dir = start(cx);
    let mut cx = open(cx);
    let workspace = workspace(&mut cx);
    let active = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| workspace.read(cx).tabs.active_pane().cloned().unwrap())
    };
    let press = |key: &str, cx: &mut VisualTestContext| {
        cx.simulate_keystrokes(key);
        active(cx)
    };
    let left = press("ctrl-shift-right", &mut cx);
    pick(Action::PaneSplitRight, &mut cx);
    let right = active(&mut cx);
    assert_ne!(left, right);
    assert_eq!(press("ctrl-shift-left", &mut cx), left);
    assert_eq!(press("ctrl-shift-left", &mut cx), left);
    assert_eq!(press("ctrl-shift-right", &mut cx), right);
    pick(Action::PaneSplitDown, &mut cx);
    let below = active(&mut cx);
    assert_eq!(press("ctrl-shift-up", &mut cx), right);
    assert_eq!(press("ctrl-shift-down", &mut cx), below);
}

fn titles(cx: &mut VisualTestContext) -> Vec<String> {
    let workspace = workspace(cx);
    cx.update(|_, cx| {
        workspace.update(cx, |workspace, cx| {
            let tabs: Vec<_> = workspace.tabs.iter().cloned().collect();
            tabs.iter()
                .map(|tab| workspace.tab_title(tab, cx))
                .collect()
        })
    })
}

#[gpui::test]
fn settings_are_a_tab(cx: &mut TestAppContext) {
    let _dir = start(cx);
    let mut cx = open(cx);
    pick(Action::WindowPreferences, &mut cx);
    pick(Action::WindowThemes, &mut cx);
    assert_eq!(titles(&mut cx)[1..], ["Settings"]);

    // It isn't saved with the window.
    let workspace = workspace(&mut cx);
    let saved = cx.update(|_, cx| workspace.update(cx, |this, cx| this.snapshot(cx)));
    assert_eq!((saved.tabs.len(), saved.panes.len()), (1, 1));

    // Escape drops the search, then closes the tab.
    cx.simulate_keystrokes("secondary-f");
    cx.simulate_input("font size");
    cx.simulate_keystrokes("escape");
    assert_eq!(tabs(&mut cx), 2);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(tabs(&mut cx), 1);

    // The command that closes any other tab does too.
    pick(Action::WindowPreferences, &mut cx);
    assert_eq!(tabs(&mut cx), 2);
    pick(Action::PaneClose, &mut cx);
    assert_eq!(tabs(&mut cx), 1);
}

#[gpui::test]
fn closing_the_settings_stores_what_was_typed(cx: &mut TestAppContext) {
    let _dir = start(cx);
    let mut cx = open(cx);
    pick(Action::WindowPreferences, &mut cx);
    cx.simulate_resize(gpui::size(px(1300.), px(900.)));
    let mut click = |name: &'static str, right: Option<f32>| {
        cx.run_until_parked();
        let bounds = cx.debug_bounds(name).unwrap();
        let x = right.map_or(bounds.center().x, |right| bounds.right() - dp(right));
        cx.simulate_click(
            gpui::point(x, bounds.center().y),
            gpui::Modifiers::default(),
        );
    };
    click("page:Text", None);
    click("setting:fontSize", Some(80.));
    cx.simulate_keystrokes("secondary-a");
    cx.simulate_input("17");
    let size = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| Store::global(cx).settings.term.font_size.to_string())
    };
    assert_ne!(size(&mut cx), "17");
    cx.simulate_keystrokes("secondary-w");
    cx.run_until_parked();
    assert_eq!(tabs(&mut cx), 1);
    assert_eq!(size(&mut cx), "17");
}

#[gpui::test]
fn shortcuts_can_be_recorded(cx: &mut TestAppContext) {
    let _dir = start(cx);
    let mut cx = open(cx);
    pick(Action::WindowKeybindings, &mut cx);
    let workspace = workspace(&mut cx);
    let recording = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| workspace.update(cx, |this, cx| this.is_recording_key(cx)))
    };
    let record = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            let view = workspace.read(cx).settings.as_ref().unwrap().view.clone();
            view.update(cx, |view, cx| view.find_by_keys(cx));
        });
    };
    record(&mut cx);
    assert!(recording(&mut cx));
    // The key for a new tab doesn't open one.
    let new_tab = if cfg!(target_os = "macos") {
        "cmd-t"
    } else {
        "ctrl-shift-t"
    };
    cx.simulate_keystrokes(new_tab);
    assert_eq!(tabs(&mut cx), 2);
    assert!(!recording(&mut cx));
    // Another tab takes the keys back.
    record(&mut cx);
    pick(Action::TabNext, &mut cx);
    assert!(!recording(&mut cx));
}

#[cfg(not(target_os = "macos"))]
#[gpui::test]
fn the_main_menu_searches_and_runs_commands(cx: &mut TestAppContext) {
    let _dir = start(cx);
    let mut cx = open(cx);
    let workspace = workspace(&mut cx);
    let is_open =
        |cx: &mut VisualTestContext| cx.update(|_, cx| workspace.read(cx).main_menu.is_some());
    pick(Action::WindowHamburgerMenu, &mut cx);
    assert!(is_open(&mut cx));
    cx.simulate_input("new tab");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(!is_open(&mut cx));
    assert_eq!(tabs(&mut cx), 2);

    // Changing the text size keeps it open, Escape closes it.
    pick(Action::WindowHamburgerMenu, &mut cx);
    pick(Action::ZoomIn, &mut cx);
    assert!(is_open(&mut cx));
    cx.simulate_keystrokes("escape");
    assert!(!is_open(&mut cx));

    // So does a shell that ends behind it, which takes the keyboard back.
    pick(Action::WindowHamburgerMenu, &mut cx);
    workspace.update_in(&mut cx, |workspace, window, cx| {
        workspace.close_active_pane(window, cx);
    });
    assert!(!is_open(&mut cx));
    assert_eq!(tabs(&mut cx), 1);
}

#[cfg(not(target_os = "macos"))]
#[gpui::test]
fn the_main_menu_opens_profiles_next_to_it(cx: &mut TestAppContext) {
    let _dir = start(cx);
    cx.update(|cx| {
        Store::update(cx, |settings| {
            for index in 1..30 {
                settings
                    .profiles
                    .push(Profile::named(format!("Shell {index}")));
            }
        });
    });
    let mut cx = open(cx);
    let workspace = workspace(&mut cx);
    let is_open =
        |cx: &mut VisualTestContext| cx.update(|_, cx| workspace.read(cx).main_menu.is_some());
    let no_keys = gpui::Modifiers::default();
    cx.simulate_resize(gpui::size(px(900.), px(600.)));
    pick(Action::WindowHamburgerMenu, &mut cx);

    // The last row shows without scrolling, however many profiles there are.
    let menu = cx.debug_bounds("main-menu").unwrap();
    let about = cx.debug_bounds(Action::AppAbout.id()).unwrap();
    assert!(about.bottom() <= menu.bottom());

    // Hovering the row opens them, inside the window.
    let row = cx.debug_bounds("profiles").unwrap().center();
    assert!(cx.debug_bounds("flyout").is_none());
    cx.simulate_mouse_move(row, None, no_keys);
    cx.run_until_parked();
    let flyout = cx.debug_bounds("flyout").unwrap();
    assert!(flyout.left() >= menu.right());
    assert!(flyout.bottom() <= px(600.));

    // They stay while the pointer is on them, and close when it's elsewhere.
    let wait = |cx: &mut VisualTestContext| {
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(1));
        cx.run_until_parked();
    };
    let first = cx.debug_bounds("profile:0").unwrap().center();
    cx.simulate_mouse_move(first, None, no_keys);
    wait(&mut cx);
    assert!(cx.debug_bounds("flyout").is_some());
    cx.simulate_mouse_move(about.center(), None, no_keys);
    wait(&mut cx);
    assert!(cx.debug_bounds("flyout").is_none());

    // Escape closes them first, then the menu.
    cx.simulate_click(row, no_keys);
    assert!(cx.debug_bounds("flyout").is_some());
    cx.simulate_keystrokes("escape");
    assert!(cx.debug_bounds("flyout").is_none());
    assert!(is_open(&mut cx));
    cx.simulate_keystrokes("escape");
    assert!(!is_open(&mut cx));

    // Without room next to the menu they go over it.
    cx.simulate_resize(gpui::size(px(400.), px(600.)));
    pick(Action::WindowHamburgerMenu, &mut cx);
    cx.simulate_click(row, no_keys);
    let flyout = cx.debug_bounds("flyout").unwrap();
    assert!(flyout.left() >= px(0.) && flyout.right() <= px(400.));

    // Picking one opens a tab and closes everything.
    let second = cx.debug_bounds("profile:1").unwrap().center();
    cx.simulate_click(second, no_keys);
    cx.run_until_parked();
    assert!(!is_open(&mut cx));
    assert_eq!(tabs(&mut cx), 2);
}

#[gpui::test]
fn failed_programs_of_a_profile_stay_on_screen(cx: &mut TestAppContext) {
    let _dir = start(cx);
    cx.update(|cx| {
        Store::update(cx, |settings| {
            let mut server = Profile::named("Server");
            // Fails with the code of `ssh`, which holds the pane however slowly it
            // started, and isn't a shell either.
            server.config.shell = Some("env".into());
            server.config.shell_args = Some(["sh", "-c", "exit 255"].map(str::to_owned).into());
            settings.profiles.push(server);
        });
    });
    let mut cx = open(cx);
    let workspace = workspace(&mut cx);
    workspace.update_in(&mut cx, |workspace, window, cx| {
        workspace.new_tab(PaneRequest::profile(Some("Server")), window, cx);
    });
    let ended = |cx: &mut VisualTestContext| {
        // Test windows draw no frames, which terminals wait for between events, up to a point.
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(1));
        cx.run_until_parked();
        cx.update(|_, cx| {
            let workspace = workspace.read(cx);
            let pane = &workspace.panes[workspace.tabs.active_pane().unwrap()];
            assert_eq!(pane.profile, "Server");
            pane.ended.is_some()
        })
    };
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while !ended(&mut cx) {
        assert!(std::time::Instant::now() < deadline, "still running");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(tabs(&mut cx), 2);
    cx.simulate_keystrokes("a");
    assert_eq!(tabs(&mut cx), 1);
}

#[gpui::test]
fn tabs_close_with_their_button(cx: &mut TestAppContext) {
    let _dir = start(cx);
    let mut cx = open(cx);
    pick(Action::TabNew, &mut cx);
    pick(Action::TabNew, &mut cx);
    // One on show, and one that only has its button under the pointer.
    for (button, left) in [("close-tab:2", 2), ("close-tab:0", 1)] {
        let at = cx.debug_bounds(button).unwrap().center();
        cx.simulate_mouse_move(at, None, gpui::Modifiers::default());
        cx.run_until_parked();
        cx.simulate_click(at, gpui::Modifiers::default());
        cx.run_until_parked();
        assert_eq!(tabs(&mut cx), left);
    }
}
