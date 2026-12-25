//! Opening, closing and listening to the terminals of a window.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use gpui::{
    App, AppContext as _, ClickEvent, Context, Entity, Focusable as _, SharedString, Subscription,
    Window,
};
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::notification::NotificationType;
use vanitty_config::SYSTEM_SHELL;
use vanitty_host::session;
use vanitty_host::shell::{default_args, default_shell, is_shell};

use super::menus;
use super::snapshot::uid;
use super::tabs::{Tab, TabId};
use super::tree::{Direction, Node, PaneId};
use super::{Workspace, toasts, windows};
use crate::store::Store;
use crate::terminal::{SpawnRequest, TerminalEvent, TerminalView};

/// A shell that fails sooner than this never really started.
const FAILED_START: Duration = Duration::from_secs(1);
/// What `ssh` exits with when it can't connect or loses the connection. Other
/// codes are those of the last command run on the server.
const SSH_FAILED: i32 = 255;
/// Output this soon after a resize is the program redrawing, not news.
const REDRAW: Duration = Duration::from_secs(1);

/// What the pane was started to run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PaneKind {
    DefaultShell,
    /// The shell set in the settings.
    CustomShell,
    /// Another program set in the settings, such as `ssh`.
    CustomProgram,
    Command,
    /// A command that only prints something to read.
    Page,
}

pub struct Pane {
    pub view: Entity<TerminalView>,
    pub profile: String,
    program: String,
    kind: PaneKind,
    /// Typed in, or brought back from an earlier run: worth reopening.
    pub is_used: bool,
    pub has_activity: bool,
    /// Its program ended and its output is still there to read, until
    /// a key closes the pane.
    pub ended: Option<SharedString>,
    _subscriptions: [Subscription; 2],
}

/// What to open in a new pane. Unset fields follow the settings.
#[derive(Debug, Clone, Default)]
pub struct PaneRequest {
    /// The id of a saved pane, to get its shell history back.
    pub id: Option<PaneId>,
    pub profile: Option<String>,
    pub cwd: Option<PathBuf>,
    pub command: Vec<String>,
    pub restore: Option<session::Pane>,
    /// The title of a command that only prints something. Its pane stays open
    /// after it.
    pub page: Option<&'static str>,
    /// Runs the system's default shell, whatever the settings say.
    pub is_fallback: bool,
}

impl PaneRequest {
    pub fn profile(name: Option<&str>) -> Self {
        Self {
            profile: name.map(str::to_owned),
            ..Self::default()
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum AfterExit {
    Close,
    /// Keep the pane so its output can be read.
    Hold,
    /// Start the default shell instead.
    Fallback,
}

fn after_exit(kind: PaneKind, code: Option<i32>, elapsed: Duration) -> AfterExit {
    let has_failed = code != Some(0);
    let never_started = code.is_some_and(|c| c > 0) && elapsed < FAILED_START;
    match kind {
        PaneKind::Page => AfterExit::Hold,
        PaneKind::Command if has_failed => AfterExit::Hold,
        PaneKind::CustomProgram
            if code == Some(SSH_FAILED) || (has_failed && elapsed < FAILED_START) =>
        {
            AfterExit::Hold
        }
        PaneKind::CustomShell if never_started => AfterExit::Fallback,
        PaneKind::DefaultShell if never_started => AfterExit::Hold,
        _ => AfterExit::Close,
    }
}

/// Windows names a console after the program's path until the shell sets a
/// title, such as `C:\Program Files\Git\bin\bash.exe`. That's no title.
fn is_exe_path(title: &str) -> bool {
    let mut chars = title.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.as_str().starts_with(":\\")
        && title.to_ascii_lowercase().ends_with(".exe")
}

/// A tab's text: the title its program set, else the profile, else the name
/// of the program.
fn pane_title(title: Option<&str>, profile: &str, program: &str) -> String {
    let program = program.rsplit(['/', '\\']).next().unwrap_or_default();
    let program = program
        .strip_suffix(".exe")
        .or_else(|| program.strip_suffix(".EXE"))
        .unwrap_or(program);
    [
        title.unwrap_or_default(),
        if profile == SYSTEM_SHELL { "" } else { profile },
        program,
    ]
    .into_iter()
    .find(|t| !t.is_empty() && !is_exe_path(t))
    .unwrap_or("Shell")
    .to_owned()
}

impl Workspace {
    fn active_pane(&self) -> Option<&Pane> {
        self.panes.get(self.tabs.active_pane()?)
    }

    pub(super) fn active_terminal(&self) -> Option<&Entity<TerminalView>> {
        self.active_pane().map(|pane| &pane.view)
    }

    /// The active pane, when what was typed goes to its program.
    pub(super) fn typing_pane(
        &mut self,
        window: &Window,
        cx: &Context<Self>,
    ) -> Option<(PaneId, &mut Pane)> {
        let id = self.tabs.active_pane()?.clone();
        let pane = self.panes.get_mut(&id)?;
        let is_focused = pane.view.focus_handle(cx).is_focused(window);
        is_focused.then_some((id, pane))
    }

    /// Where a new tab or split opens: the active pane's folder, when the
    /// settings say so.
    fn inherited_cwd(&self, cx: &Context<Self>) -> Option<PathBuf> {
        if !Store::global(cx).settings.preserve_cwd {
            return None;
        }
        self.active_terminal()?.read(cx).cwd()
    }

    /// Starts a terminal. The caller puts its id in the tabs.
    pub(super) fn open_pane(
        &mut self,
        mut request: PaneRequest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> PaneId {
        let store = Store::global(cx);
        let profile = store.resolved.profile(request.profile.as_deref());
        let profile = profile.name.clone();
        let shell = store.resolved.profile_config(Some(&profile)).shell;
        let (kind, program) = if request.is_fallback {
            request.command = vec![default_shell()];
            request.command.extend(default_args());
            (PaneKind::DefaultShell, default_shell())
        } else if let Some(program) = request.command.first() {
            match request.page {
                Some(title) => (PaneKind::Page, title.to_owned()),
                None => (PaneKind::Command, program.clone()),
            }
        } else if shell.is_empty() {
            (PaneKind::DefaultShell, default_shell())
        } else if is_shell(&shell) {
            (PaneKind::CustomShell, shell)
        } else {
            (PaneKind::CustomProgram, shell)
        };
        let keeps_history = store.settings.restore_pane_history
            && !matches!(kind, PaneKind::Command | PaneKind::Page);
        let id = request
            .id
            .filter(|id| !self.panes.contains_key(id))
            .unwrap_or_else(|| PaneId::new(&uid("s")));
        let is_used = request.restore.is_some();
        let spawn = SpawnRequest {
            profile: Some(profile.clone()),
            cwd: request.cwd,
            command: request.command,
            pane_id: keeps_history.then(|| id.as_str().to_owned()),
            restore: request.restore,
        };
        let zoom = self.zoom;
        let view = cx.new(|cx| {
            let mut view = TerminalView::new(spawn, window, cx);
            view.set_zoom(zoom, cx);
            view
        });
        let events = {
            let id = id.clone();
            cx.subscribe_in(&view, window, move |this, _, event, window, cx| {
                this.on_terminal_event(&id, event, window, cx);
            })
        };
        let focused = {
            let id = id.clone();
            cx.on_focus_in(&view.focus_handle(cx), window, move |this, window, cx| {
                if this.tabs.focus_pane(&id) {
                    this.shown(window, cx);
                }
            })
        };
        let pane = Pane {
            view,
            profile,
            program,
            kind,
            is_used,
            has_activity: false,
            ended: None,
            _subscriptions: [events, focused],
        };
        self.panes.insert(id.clone(), pane);
        id
    }

    pub(super) fn new_tab(
        &mut self,
        mut request: PaneRequest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        request.cwd = request.cwd.or_else(|| self.inherited_cwd(cx));
        let pane = self.open_pane(request, window, cx);
        if let Some(tab) = self.tabs.push(Node::Pane(pane), None) {
            self.select_tab(tab, window, cx);
        }
    }

    /// Opens a tab with what `vanitty --about` prints.
    pub(super) fn show_about(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let app = match std::env::current_exe() {
            Ok(app) => app.to_string_lossy().into_owned(),
            Err(error) => return toasts::error(error.to_string(), window, cx),
        };
        let request = PaneRequest {
            command: vec![app, "--about".to_owned()],
            page: Some("About Vanitty"),
            ..PaneRequest::default()
        };
        self.new_tab(request, window, cx);
    }

    /// Splits the active pane.
    pub(super) fn split(
        &mut self,
        direction: Direction,
        profile: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(target) = self.tabs.active_pane().cloned() else {
            return;
        };
        let request = PaneRequest {
            cwd: self.inherited_cwd(cx),
            ..PaneRequest::profile(profile)
        };
        let pane = self.open_pane(request, window, cx);
        self.tabs.split(&target, &pane, direction);
        self.resized_at = Instant::now();
        self.shown(window, cx);
        self.focus_active(window, cx);
    }

    pub(super) fn close_active_pane(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(pane) = self.tabs.active_pane().cloned() {
            self.remove_pane(&pane, window, cx);
        }
    }

    pub(super) fn close_tab(&mut self, id: TabId, window: &mut Window, cx: &mut Context<Self>) {
        for pane in self.tabs.get(id).map_or_else(Vec::new, |t| t.root.panes()) {
            self.remove_pane(&pane, window, cx);
        }
    }

    /// Ends a pane's program and drops it. The window closes with its last one.
    pub(super) fn remove_pane(&mut self, id: &PaneId, window: &mut Window, cx: &mut Context<Self>) {
        self.tabs.close_pane(id);
        self.panes.remove(id);
        self.settings.take_if(|settings| settings.id == *id);
        self.resized_at = Instant::now();
        if self.tabs.is_empty() {
            self.close_window(window, cx);
            return;
        }
        self.shown(window, cx);
        // The focus goes to what's left, so the menu can't keep the keys.
        self.main_menu = None;
        self.focus_active(window, cx);
    }

    pub(super) fn select_tab(&mut self, id: TabId, window: &mut Window, cx: &mut Context<Self>) {
        self.tabs.select(id);
        self.shown(window, cx);
        self.focus_active(window, cx);
    }

    /// The tab or pane on show changed.
    pub(super) fn shown(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let panes = self.tabs.active().map(|tab| tab.root.panes());
        for id in panes.into_iter().flatten() {
            if let Some(pane) = self.panes.get_mut(&id) {
                pane.has_activity = false;
            }
        }
        self.stop_recording_elsewhere(cx);
        self.tab_scroll.scroll_to_item(self.tabs.active_index());
        self.changed(window, cx);
    }

    /// Gives the keyboard back to the terminal at once when a prompt closes.
    pub(super) fn refocus(
        cx: &mut Context<Self>,
    ) -> impl Fn(&ClickEvent, &mut Window, &mut App) + Clone + 'static {
        let workspace = cx.weak_entity();
        move |_, window, cx| {
            let workspace = workspace.clone();
            window.defer(cx, move |window, cx| {
                let _ = workspace.update(cx, |this, cx| this.focus_active(window, cx));
            });
        }
    }

    /// Gives the keyboard to the active pane, unless a prompt has it.
    pub(super) fn focus_active(&self, window: &mut Window, cx: &mut Context<Self>) {
        if !window.has_active_dialog(cx)
            && let Some(id) = self.tabs.active_pane()
        {
            let focus = match (self.panes.get(id), self.settings_at(id)) {
                (Some(pane), _) => pane.view.focus_handle(cx),
                (None, Some(settings)) => settings.view.focus_handle(cx),
                (None, None) => return,
            };
            focus.focus(window, cx);
        }
    }

    pub(super) fn tab_title(&self, tab: &Tab, cx: &Context<Self>) -> String {
        if self.settings_at(&tab.active).is_some() {
            return "Settings".to_owned();
        }
        let Some(pane) = self.panes.get(&tab.active) else {
            return String::new();
        };
        if pane.kind == PaneKind::Page {
            return pane.program.clone();
        }
        pane_title(pane.view.read(cx).title(), &pane.profile, &pane.program)
    }

    pub(super) fn update_window_title(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.active() else {
            return;
        };
        let title = self.tab_title(tab, cx);
        if self.window_title != title {
            window.set_window_title(&title);
            self.window_title = title.into();
        }
    }

    fn on_terminal_event(
        &mut self,
        id: &PaneId,
        event: &TerminalEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            TerminalEvent::TitleChanged => self.changed(window, cx),
            TerminalEvent::Exited { code, elapsed } => {
                self.on_exit(id, *code, *elapsed, window, cx);
            }
            TerminalEvent::Output => {
                self.mark_dirty(window, cx);
                if self.resized_at.elapsed() > REDRAW {
                    self.mark_activity(id, cx);
                }
            }
            TerminalEvent::Bell => self.mark_activity(id, cx),
            TerminalEvent::OpenSshLink(link) => {
                let profile = self.panes.get(id).map(|pane| pane.profile.clone());
                Self::ask_ssh(link, profile, window, cx);
            }
            TerminalEvent::Notify(text) => toasts::error(text.clone(), window, cx),
            TerminalEvent::ContextMenu(position) => {
                self.tabs.focus_pane(id);
                self.shown(window, cx);
                self.focus_active(window, cx);
                menus::show_terminal(*position, window, cx);
            }
        }
    }

    /// Marks a pane in a tab that isn't on show.
    fn mark_activity(&mut self, id: &PaneId, cx: &mut Context<Self>) {
        if self.tabs.active().is_some_and(|tab| tab.root.contains(id)) {
            return;
        }
        if let Some(pane) = self.panes.get_mut(id)
            && !pane.has_activity
        {
            pane.has_activity = true;
            cx.notify();
        }
    }

    fn on_exit(
        &mut self,
        id: &PaneId,
        code: Option<i32>,
        elapsed: Duration,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(pane) = self.panes.get_mut(id) else {
            return;
        };
        let program = pane.program.clone();
        match after_exit(pane.kind, code, elapsed) {
            AfterExit::Close => self.remove_pane(id, window, cx),
            AfterExit::Hold => {
                let how = match code {
                    Some(0) => String::new(),
                    Some(code) => format!("Exited with code {code}. "),
                    None => "The program was stopped. ".to_owned(),
                };
                pane.ended = Some(format!("{how}Press any key to close.").into());
                cx.notify();
            }
            AfterExit::Fallback => {
                let text = format!(
                    "{program} exited right away with code {}, so the default shell is running instead.",
                    code.unwrap_or_default()
                );
                self.replace_with_default_shell(id, window, cx);
                let workspace = cx.weak_entity();
                let open = move |window: &mut Window, cx: &mut App| {
                    // Only fails when the window is gone.
                    let _ = workspace.update(cx, |this, cx| this.open_settings(None, window, cx));
                };
                toasts::with_action(NotificationType::Error, text, "Settings", open, window, cx);
            }
        }
    }

    /// Runs the system's default shell in place of the pane's own.
    fn replace_with_default_shell(
        &mut self,
        id: &PaneId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(failed) = self.panes.remove(id) else {
            return;
        };
        let request = PaneRequest {
            id: Some(id.clone()),
            cwd: failed.view.read(cx).cwd(),
            is_fallback: true,
            // Not the name and colors of a server, say, for this computer.
            ..PaneRequest::profile(Some(SYSTEM_SHELL))
        };
        let had_focus = self.tabs.active_pane() == Some(id);
        self.open_pane(request, window, cx);
        if had_focus {
            self.focus_active(window, cx);
        }
        self.changed(window, cx);
    }

    /// Opens a window running `profile`.
    pub(super) fn new_window(profile: Option<&str>, cx: &mut Context<Self>) {
        let profile = profile.map(str::to_owned);
        cx.defer(move |cx| windows::open(windows::Contents::Blank(profile), cx).detach());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_fall_back() {
        let bash = "/usr/bin/bash";
        assert_eq!(pane_title(Some("vim"), "work", bash), "vim");
        assert_eq!(pane_title(Some(""), "work", bash), "work");
        assert_eq!(pane_title(None, SYSTEM_SHELL, bash), "bash");
        assert_eq!(pane_title(None, SYSTEM_SHELL, ""), "Shell");
        let exe = r"C:\Program Files\Git\bin\bash.exe";
        assert_eq!(pane_title(Some(exe), SYSTEM_SHELL, exe), "bash");
        assert_eq!(pane_title(Some("C:\\src"), SYSTEM_SHELL, exe), "C:\\src");
    }

    #[test]
    fn exits_are_handled_by_kind() {
        use AfterExit::{Close, Fallback, Hold};
        use PaneKind::{Command, CustomProgram, CustomShell, DefaultShell, Page};
        let (fast, slow) = (Duration::from_millis(50), Duration::from_secs(5));
        for (kind, code, elapsed, expected) in [
            (Command, Some(0), fast, Close),
            (Page, Some(0), fast, Hold),
            (Command, Some(2), slow, Hold),
            (Command, None, slow, Hold),
            (CustomShell, Some(1), fast, Fallback),
            (CustomShell, Some(1), slow, Close),
            (CustomShell, Some(0), fast, Close),
            (CustomShell, None, fast, Close),
            (CustomProgram, Some(255), fast, Hold),
            (CustomProgram, Some(255), slow, Hold),
            (CustomProgram, Some(-1), fast, Hold),
            (CustomProgram, None, fast, Hold),
            (CustomProgram, Some(1), slow, Close),
            (CustomProgram, Some(0), fast, Close),
            (DefaultShell, Some(127), fast, Hold),
            (DefaultShell, Some(1), slow, Close),
        ] {
            assert_eq!(
                after_exit(kind, code, elapsed),
                expected,
                "{kind:?} {code:?} {elapsed:?}"
            );
        }
    }
}
