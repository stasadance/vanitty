//! Runs commands, from keys, menus and buttons.

use gpui::{
    Action as GpuiAction, App, Context, Global, KeyBinding, NoAction, Subscription, Window,
};
use gpui_kit::component::input;
use vanitty_config::keymap::TabJump;
use vanitty_config::{Action, Command};
use vanitty_host::cli;

use super::modal::LayoutMode;
use super::panes::PaneRequest;
use super::toasts::Toast;
use super::tree::Direction;
use super::{Workspace, menus, platform, windows};
use crate::keys::{canonical_key, command_for, gpui_key};
use crate::settings;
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
gpui::actions!(vanitty, [About, HideApp, HideOthers, ShowAll]);

/// The key bindings the UI components set up, kept to rebuild ours on top.
struct BaseBindings(Vec<KeyBinding>);

impl Global for BaseBindings {}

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

    // Menus also work while a settings window is in front, or on macOS none.
    cx.on_action(|RunCommand(command), cx| {
        let command = command.clone();
        cx.defer(move |cx| run_anywhere(&command, cx));
    });
    #[cfg(target_os = "macos")]
    {
        cx.on_action(|_: &About, cx| {
            let text = format!("Vanitty {}", env!("CARGO_PKG_VERSION"));
            windows::with_active(cx, |workspace, _, cx| {
                workspace.toast(Toast::info(text), cx)
            });
        });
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
    let keymap = &Store::global(cx).keymap;
    let mut bindings = cx.global::<BaseBindings>().0.clone();
    // GPUI shows a command's last key, and we want the first.
    let keys: Vec<_> = keymap.iter().collect();
    bindings.extend(keys.into_iter().rev().filter_map(|(key, command)| {
        let key: &'static str = gpui_key(key)?.leak();
        Some(KeyBinding::new(
            key,
            RunCommand(command.clone()),
            Some(CONTEXT),
        ))
    }));
    cx.clear_key_bindings();
    cx.bind_keys(bindings);
    menus::install(cx);
}

/// Runs a command that no window's focus claimed.
fn run_anywhere(command: &Command, cx: &mut App) {
    let ran = windows::with_active(cx, |workspace, window, cx| {
        workspace.run(command, window, cx);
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
        self.is_key_passing = false;
        let key = canonical_key(stroke);
        if key.is_empty() {
            return false;
        }
        if self.modal_key(&key, window, cx) {
            return true;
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
            self.is_key_passing = true;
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
        if let Some(action) = input_action(action) {
            window.dispatch_action(action, cx);
            return true;
        }
        self.run(command, window, cx)
    }

    pub(super) fn on_run_command(
        &mut self,
        RunCommand(command): &RunCommand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if std::mem::take(&mut self.is_key_passing) {
            cx.propagate();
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
            Action::WindowZoom => window.zoom_window(),
            Action::WindowToggleFullScreen => window.toggle_fullscreen(),
            Action::WindowToggleKeepOnTop => self.toggle_on_top(window, cx),
            Action::WindowReload => cx.defer(|cx| cx.set_global(Store::load())),
            Action::WindowPreferences | Action::WindowKeybindings | Action::WindowThemes => {
                cx.defer(settings::open);
            }
            Action::WindowHamburgerMenu => return Self::open_hamburger(window, cx),
            Action::WindowReopenSession => self.reopen_session(window, cx),
            Action::WindowSaveLayout => self.pick_layout(LayoutMode::Save, window, cx),
            Action::WindowOpenLayout => self.pick_layout(LayoutMode::Open, window, cx),
            Action::AppQuit => cx.defer(windows::quit),
            Action::AppInstallCommand => self.install_command(cx),
            Action::AppImportHyper => self.import_hyper(cx),
            Action::ZoomReset => self.set_zoom(0., cx),
            Action::ZoomIn => self.set_zoom(self.zoom + 1., cx),
            Action::ZoomOut => self.set_zoom(self.zoom - 1., cx),
            Action::TabNew => self.new_tab(PaneRequest::profile(profile), window, cx),
            Action::TabNext => self.cycle_tab(1, window, cx),
            Action::TabPrev => self.cycle_tab(-1, window, cx),
            Action::PaneNext => self.cycle_pane(1, window, cx),
            Action::PanePrev => self.cycle_pane(-1, window, cx),
            Action::PaneSplitRight => self.split(Direction::Vertical, profile, window, cx),
            Action::PaneSplitDown => self.split(Direction::Horizontal, profile, window, cx),
            Action::PaneClose => self.close_active_pane(window, cx),
            Action::WindowDevtools
            | Action::WindowReloadFull
            | Action::WindowDefaultKeybindings => return false,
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

    fn set_zoom(&mut self, zoom: f32, cx: &mut Context<Self>) {
        #[allow(clippy::cast_possible_truncation)]
        let font_size = Store::global(cx).resolved.term.font_size as f32;
        self.zoom = zoom.max((MIN_FONT_SIZE - font_size).min(0.));
        for pane in self.panes.values() {
            pane.view
                .update(cx, |view, cx| view.set_zoom(self.zoom, cx));
        }
    }

    fn toggle_on_top(&mut self, window: &Window, cx: &mut Context<Self>) {
        let on = !self.is_on_top;
        if platform::set_always_on_top(window, on) {
            self.is_on_top = on;
        } else {
            self.toast(
                Toast::info("This desktop doesn't let apps stay on top. Use the window menu's own option instead."),
                cx,
            );
        }
    }

    fn install_command(&mut self, cx: &mut Context<Self>) {
        let toast = match cli::install_command() {
            Ok(path) => Toast::info(format!(
                "Installed the vanitty command at {}. Run vanitty --help to see what it does.",
                path.display()
            )),
            Err(error) => Toast::error(error.to_string()),
        };
        self.toast(toast, cx);
    }

    fn import_hyper(&mut self, cx: &mut Context<Self>) {
        let store = Store::global(cx);
        match store.dir.import_hyper(&store.themes) {
            Ok(Some(imported)) => {
                self.toast(
                    Toast::info(format!(
                        "Imported {}. Your previous settings are in {}.",
                        imported.from.display(),
                        vanitty_config::storage::SETTINGS_BACKUP
                    )),
                    cx,
                );
                for note in imported.notes {
                    self.toast(Toast::error(note), cx);
                }
                cx.defer(|cx| cx.set_global(Store::load()));
            }
            Ok(None) => self.toast(Toast::info("No Hyper config found."), cx),
            Err(error) => self.toast(
                Toast::error(format!("Couldn't import your Hyper config: {error:#}")),
                cx,
            ),
        }
    }
}
