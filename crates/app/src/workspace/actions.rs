//! Runs commands, from keys, menus and buttons.

use std::rc::Rc;

use gpui::{
    Action as GpuiAction, App, Context, Global, KeyBinding, KeyBindingContextPredicate, NoAction,
    Subscription, Window,
};
use gpui_kit::component::{WindowExt as _, input};
use vanitty_config::keymap::TabJump;
use vanitty_config::{Action, Command, Keymap};
use vanitty_host::cli;

use super::layout_picker::LayoutMode;
use super::panes::PaneRequest;
use super::settings_tab::THEMES;
use super::tree::{Direction, Node, Side};
use super::{Workspace, menus, platform, toasts, updates, windows};
use crate::keys::{canonical_key, command_for, gpui_key};
use crate::settings::{self, Page};
use crate::store::Store;

/// The key context of terminal windows.
pub const CONTEXT: &str = "Workspace";
/// The key context terminals set inside it.
const TERMINAL: &str = "Terminal";
/// The smallest font size zooming out goes to.
const MIN_FONT_SIZE: f32 = 5.;

/// Runs a command on the window it was picked in.
#[derive(Debug, Clone, PartialEq, GpuiAction)]
#[action(namespace = vanitty, no_json)]
pub struct RunCommand(pub Command);

#[cfg(target_os = "macos")]
gpui::actions!(vanitty, [HideApp, HideOthers, ShowAll]);

/// The key bindings the UI components set up, kept to rebuild ours on top.
struct BaseBindings(Vec<KeyBinding>);

impl Global for BaseBindings {}

/// The keys and profiles the menus show now.
#[derive(PartialEq)]
struct Shown {
    keymap: Keymap,
    profiles: Vec<String>,
}

impl Global for Shown {}

/// Whether the key now being handled was looked up already and is on its way
/// to the program in the terminal.
struct KeyPassing(bool);

impl Global for KeyPassing {}

fn is_key_passing(cx: &App) -> bool {
    cx.global::<KeyPassing>().0
}

/// Lets the key now being handled go on to the terminal, although it has a
/// binding.
fn pass_key(cx: &mut App) {
    cx.set_global(KeyPassing(true));
    // Runs once GPUI is done with the key.
    cx.defer(|cx| cx.set_global(KeyPassing(false)));
}

pub fn init(cx: &mut App) {
    // Tab and Ctrl+C belong to the program in the terminal, not to the
    // focus and copy keys every window root has.
    let copy = if cfg!(target_os = "macos") {
        "cmd-c"
    } else {
        "ctrl-c"
    };
    cx.bind_keys(
        ["tab", "shift-tab", copy].map(|key| KeyBinding::new(key, NoAction, Some(TERMINAL))),
    );
    let base = cx.key_bindings().borrow().bindings().cloned().collect();
    cx.set_global(BaseBindings(base));
    cx.set_global(KeyPassing(false));

    // Menus also work on macOS without a window in front.
    cx.on_action(|RunCommand(command), cx| {
        if is_key_passing(cx) {
            cx.propagate();
            return;
        }
        let command = command.clone();
        cx.defer(move |cx| run_anywhere(&command, cx));
    });
    #[cfg(target_os = "macos")]
    {
        cx.on_action(|_: &HideApp, cx| cx.hide());
        cx.on_action(|_: &HideOthers, cx| cx.hide_other_apps());
        cx.on_action(|_: &ShowAll, cx| cx.unhide_other_apps());
    }
    sync(cx);
    cx.observe_global::<Store>(sync).detach();
}

/// Shows the current keys and profiles in the menus. [`intercept_keys`] runs
/// the keys; GPUI only knows them to print them.
fn sync(cx: &mut App) {
    let store = Store::global(cx);
    let profiles = &store.resolved.profiles;
    let shown = Shown {
        keymap: store.keymap.clone(),
        profiles: profiles.iter().map(|p| p.name.clone()).collect(),
    };
    if cx.try_global::<Shown>() == Some(&shown) {
        return;
    }
    let context = KeyBindingContextPredicate::parse(CONTEXT).ok().map(Rc::new);
    let mut bindings = cx.global::<BaseBindings>().0.clone();
    let mut keys: Vec<_> = shown.keymap.iter().collect();
    // The menu should show a command's first key. GPUI shows the last one,
    // but in the macOS menu bar the first.
    if !cfg!(target_os = "macos") {
        keys.reverse();
    }
    bindings.extend(keys.into_iter().filter_map(|(key, command)| {
        let action = Box::new(RunCommand(command.clone()));
        KeyBinding::load(&gpui_key(key)?, action, context.clone(), false, None, cx).ok()
    }));
    cx.set_global(shown);
    cx.clear_key_bindings();
    cx.bind_keys(bindings);
    menus::install(cx);
}

/// Runs a command that no window's focus claimed.
fn run_anywhere(command: &Command, cx: &mut App) {
    let ran = windows::with_active(cx, |workspace, window, cx| {
        workspace.run_from_menu(command, window, cx);
    });
    if ran.is_none() && matches!(command.action(), Some(Action::WindowNew | Action::TabNew)) {
        let profile = command.profile().map(str::to_owned);
        windows::open(windows::Contents::Blank(profile), cx).detach();
    }
}

/// Looks up every key pressed in the window before anything else sees it.
pub fn intercept_keys(window: &Window, cx: &mut Context<Workspace>) -> Subscription {
    let handle = window.window_handle();
    let workspace = cx.weak_entity();
    cx.intercept_keystrokes(move |event, window, cx| {
        if window.window_handle() != handle {
            return;
        }
        let is_done = workspace.update(cx, |this, cx| this.on_key(&event.keystroke, window, cx));
        if is_done.unwrap_or(false) {
            cx.stop_propagation();
        }
    })
}

/// The text field version of an edit command.
fn input_action(action: Action) -> Option<Box<dyn GpuiAction>> {
    Some(match action {
        Action::EditorCopy => Box::new(input::Copy),
        Action::EditorCut => Box::new(input::Cut),
        Action::EditorPaste => Box::new(input::Paste),
        Action::EditorSelectAll => Box::new(input::SelectAll),
        _ => return None,
    })
}

impl Workspace {
    /// Handles a key press. False lets it through to whatever has focus.
    fn on_key(
        &mut self,
        stroke: &gpui::Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let key = canonical_key(stroke);
        if key.is_empty() {
            return false;
        }
        // The key is for a new shortcut.
        if self.is_recording_key(cx) {
            return false;
        }
        let command = command_for(&Store::global(cx).keymap, stroke).cloned();
        let is_typing = self.typing_pane(window, cx).is_some();
        if let Some(command) = command {
            let is_done = if is_typing {
                self.run(&command, window, cx)
            } else {
                self.run_in_input(&command, window, cx)
            };
            if is_done {
                return true;
            }
            pass_key(cx);
        }
        let Some((id, pane)) = self.typing_pane(window, cx) else {
            return false;
        };
        if pane.ended.is_some() {
            self.remove_pane(&id, window, cx);
            return true;
        }
        pane.is_used = true;
        false
    }

    /// Runs a command while a text field has focus.
    fn run_in_input(
        &mut self,
        command: &Command,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(action) = command.action().filter(|a| a.allowed_in_input()) else {
            return false;
        };
        if let Some(edit) = input_action(action) {
            window.dispatch_action(edit, cx);
            return true;
        }
        // A prompt has to be answered first.
        (action == Action::AppQuit || !window.has_active_dialog(cx))
            && self.run(command, window, cx)
    }

    pub(super) fn on_run_command(
        &mut self,
        RunCommand(command): &RunCommand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if is_key_passing(cx) {
            cx.propagate();
        } else {
            self.run_from_menu(command, window, cx);
        }
    }

    /// Runs a command picked in a menu. An open prompt has to be answered
    /// first, and a text field in use gets its edit commands.
    pub(super) fn run_from_menu(
        &mut self,
        command: &Command,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let is_edit = command.action().and_then(input_action).is_some();
        if window.has_active_dialog(cx) || (is_edit && window.has_focused_input(cx)) {
            self.run_in_input(command, window, cx);
        } else {
            self.run(command, window, cx);
        }
    }

    /// Runs a command. False when it does nothing here, so its key can go to
    /// the program in the terminal.
    pub(super) fn run(
        &mut self,
        command: &Command,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(action) = command.action() else {
            return false;
        };
        // Escape, which the menu handles itself.
        if action == Action::EditorSearchClose && self.main_menu.is_some() {
            return false;
        }
        if !matches!(
            action,
            Action::WindowHamburgerMenu | Action::ZoomReset | Action::ZoomIn | Action::ZoomOut
        ) {
            self.close_main_menu(window, cx);
        }
        let profile = command.profile();
        if let Some(jump) = action.tab_jump() {
            let index = match jump {
                TabJump::Index(index) => Some(index),
                TabJump::Last => None,
            };
            self.tabs.jump(index);
            self.shown(window, cx);
            self.focus_active(window, cx);
            return true;
        }
        match action {
            Action::WindowNew => Self::new_window(profile, cx),
            Action::WindowClose => self.close_window(window, cx),
            Action::WindowMinimize => window.minimize_window(),
            Action::WindowZoom => platform::toggle_zoom(window),
            Action::WindowToggleFullScreen => window.toggle_fullscreen(),
            Action::WindowToggleKeepOnTop => self.toggle_on_top(window, cx),
            Action::WindowReload => cx.defer(Store::reload),
            Action::WindowPreferences => self.open_settings(None, window, cx),
            Action::WindowKeybindings => self.open_settings(Some(Page::Keybindings), window, cx),
            Action::WindowThemes => self.open_settings(Some(THEMES), window, cx),
            Action::WindowHamburgerMenu => return self.toggle_main_menu(window, cx),
            Action::WindowReopenSession => self.reopen_session(window, cx),
            Action::WindowSaveLayout => self.pick_layout(LayoutMode::Save, window, cx),
            Action::WindowOpenLayout => self.pick_layout(LayoutMode::Open, window, cx),
            Action::AppQuit => cx.defer(windows::quit),
            Action::AppAbout => self.show_about(window, cx),
            Action::AppCheckForUpdates => cx.defer(updates::check_now),
            Action::AppInstallCommand => Self::install_command(window, cx),
            Action::AppImportHyper => Self::import_hyper(window, cx),
            Action::ZoomReset => self.set_zoom(0., cx),
            Action::ZoomIn => self.set_zoom(self.zoom + 1., cx),
            Action::ZoomOut => self.set_zoom(self.zoom - 1., cx),
            Action::TabNew => self.new_tab(PaneRequest::profile(profile), window, cx),
            Action::TabNext => self.cycle_tab(1, window, cx),
            Action::TabPrev => self.cycle_tab(-1, window, cx),
            Action::PaneFocusLeft => return self.focus_beside(Side::Left, window, cx),
            Action::PaneFocusRight => return self.focus_beside(Side::Right, window, cx),
            Action::PaneFocusUp => return self.focus_beside(Side::Up, window, cx),
            Action::PaneFocusDown => return self.focus_beside(Side::Down, window, cx),
            Action::PaneNext => self.cycle_pane(1, window, cx),
            Action::PanePrev => self.cycle_pane(-1, window, cx),
            Action::PaneSplitRight => self.split(Direction::Vertical, profile, window, cx),
            Action::PaneSplitDown => self.split(Direction::Horizontal, profile, window, cx),
            Action::PaneClose => self.close_active_pane(window, cx),
            editor => return self.perform(editor, window, cx),
        }
        true
    }

    /// Hands an `editor:*` action to the active terminal.
    fn perform(&self, action: Action, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(view) = self.active_terminal().cloned() else {
            return false;
        };
        view.update(cx, |view, cx| view.perform(&action, window, cx))
    }

    fn cycle_tab(&mut self, delta: isize, window: &mut Window, cx: &mut Context<Self>) {
        self.tabs.cycle(delta);
        self.shown(window, cx);
        self.focus_active(window, cx);
    }

    fn cycle_pane(&mut self, delta: isize, window: &mut Window, cx: &mut Context<Self>) {
        self.tabs.cycle_pane(delta);
        self.shown(window, cx);
        self.focus_active(window, cx);
    }

    /// False in a tab without splits, where programs can use the keys.
    fn focus_beside(&mut self, side: Side, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self
            .tabs
            .active()
            .is_none_or(|tab| matches!(tab.root, Node::Pane(_)))
        {
            return false;
        }
        if self.tabs.focus_beside(side) {
            self.shown(window, cx);
            self.focus_active(window, cx);
        }
        true
    }

    fn set_zoom(&mut self, zoom: f32, cx: &mut Context<Self>) {
        #[allow(clippy::cast_possible_truncation)]
        let font_size = Store::global(cx).resolved.term.font_size as f32;
        self.zoom = zoom.max((MIN_FONT_SIZE - font_size).min(0.));
        for pane in self.panes.values() {
            pane.view
                .update(cx, |view, cx| view.set_zoom(self.zoom, cx));
        }
    }

    fn toggle_on_top(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let on = !self.is_on_top;
        if platform::set_always_on_top(window, on) {
            self.is_on_top = on;
        } else {
            toasts::info(
                "This desktop doesn't let apps stay on top. Use the window menu's own option instead.",
                window,
                cx,
            );
        }
    }

    fn install_command(window: &mut Window, cx: &mut Context<Self>) {
        match cli::install_command() {
            Ok(path) => toasts::info(
                format!(
                    "Installed the vanitty command at {}. Run vanitty --help to see what it does.",
                    path.display()
                ),
                window,
                cx,
            ),
            Err(error) => toasts::error(error.to_string(), window, cx),
        }
    }

    fn import_hyper(window: &mut Window, cx: &mut Context<Self>) {
        match settings::import_hyper(cx) {
            Ok((text, notes)) => {
                toasts::info(text, window, cx);
                for note in notes {
                    toasts::error(note, window, cx);
                }
            }
            Err(error) => toasts::error(error, window, cx),
        }
    }
}
