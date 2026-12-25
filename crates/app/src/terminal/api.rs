//! What the rest of the app uses of a terminal: how to open one, the events
//! it sends, and the methods windows call on it.

use std::path::PathBuf;
use std::time::Duration;

use gpui::{Context, EventEmitter, Pixels, Point, Window};
use vanitty_config::Action;
use vanitty_host::session::Pane;
use vanitty_host::shell::process_cwd;
use vanitty_host::ssh::SshLink;
use vanitty_term::alacritty_terminal::term::TermMode;
use vanitty_term::text::select_all;

use super::TerminalView;
use super::input::paste_bytes;

/// What a new terminal runs and where.
#[derive(Debug, Clone, Default)]
pub struct SpawnRequest {
    /// The profile to use; `None` is the default one.
    pub profile: Option<String>,
    pub cwd: Option<PathBuf>,
    /// The program and its arguments; empty runs the profile's shell.
    pub command: Vec<String>,
    /// Shows the About text instead of running anything.
    pub is_about: bool,
    /// Keeps this pane's own bash history.
    pub pane_id: Option<String>,
    /// The screen and dividers of the last run, shown above the new shell.
    pub restore: Option<Pane>,
}

/// What a terminal tells the window it is in.
#[derive(Debug, Clone)]
pub enum TerminalEvent {
    TitleChanged,
    Exited {
        code: Option<i32>,
        elapsed: Duration,
    },
    Bell,
    Output,
    OpenSshLink(SshLink),
    /// A message to show the user.
    Notify(String),
    /// A right click that should open the context menu, in window coordinates.
    ContextMenu(Point<Pixels>),
}

impl EventEmitter<TerminalEvent> for TerminalView {}

impl TerminalView {
    /// The title the program set, if any.
    pub fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    /// The profile it was opened with.
    #[allow(dead_code, reason = "part of the view's contract")]
    pub fn profile(&self) -> &str {
        &self.profile
    }

    /// The shell's folder now, else the one it started in.
    pub fn cwd(&self) -> Option<PathBuf> {
        let configured = || {
            let folder = &self.config.working_directory;
            (!folder.is_empty()).then(|| folder.into())
        };
        self.session
            .pid()
            .and_then(process_cwd)
            .or_else(|| self.request.cwd.clone())
            .or_else(configured)
    }

    /// Whether the search box is open.
    #[allow(dead_code, reason = "part of the view's contract")]
    pub fn is_searching(&self) -> bool {
        self.search.is_some()
    }

    /// Runs an `editor:*` action. False when it isn't one or does nothing
    /// here, so its key can go to the program.
    #[allow(
        clippy::trivially_copy_pass_by_ref,
        reason = "part of the view's contract"
    )]
    pub fn perform(
        &mut self,
        action: &Action,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        // What a shell's line editor knows these edits as.
        let keys: &[u8] = match action {
            Action::EditorCopy | Action::EditorCut => return self.copy(cx),
            Action::EditorPaste => {
                self.paste_clipboard(cx);
                return true;
            }
            Action::EditorSelectAll => {
                select_all(&mut self.session.term().lock());
                self.selection_changed(cx);
                return true;
            }
            Action::EditorClearBuffer => {
                self.session.clear();
                cx.notify();
                return true;
            }
            Action::EditorSearch => {
                self.open_search(window, cx);
                return true;
            }
            Action::EditorSearchClose => return self.close_search(window, cx),
            Action::EditorMovePreviousWord => b"\x1bb",
            Action::EditorMoveNextWord => b"\x1bf",
            Action::EditorMoveBeginningLine => b"\x1bOH",
            Action::EditorMoveEndLine => b"\x1bOF",
            Action::EditorDeletePreviousWord => b"\x1b\x7f",
            Action::EditorDeleteNextWord => b"\x1bd",
            Action::EditorDeleteBeginningLine => b"\x15",
            Action::EditorDeleteEndLine => b"\x0b",
            Action::EditorBreak => b"\x03",
            Action::EditorStop => b"\x1a",
            Action::EditorQuit => b"\x1c",
            Action::EditorTmux => b"\x02",
            _ => return false,
        };
        self.type_bytes(keys.to_vec(), cx);
        true
    }

    /// Types `text` as a paste.
    pub fn paste_text(&mut self, text: &str, cx: &mut Context<Self>) {
        if !text.is_empty() {
            let bracketed = self.mode().contains(TermMode::BRACKETED_PASTE);
            self.type_bytes(paste_bytes(text, bracketed), cx);
        }
    }

    /// Sets how much bigger than the configured size the font is, in pixels.
    pub fn set_zoom(&mut self, delta_px: f32, cx: &mut Context<Self>) {
        self.zoom = delta_px;
        cx.notify();
    }

    /// The pane as saved sessions keep it, with its screen and dividers.
    pub fn snapshot(&self) -> Pane {
        let saved = if self.run.is_waiting() {
            // Never shown, so what it was to restore is still all there is.
            self.saved_screen()
        } else {
            Some(self.session.snapshot())
        };
        let (screen, dividers) = saved.map(|s| (s.screen, s.dividers)).unzip();
        Pane {
            profile: self.profile.clone(),
            title: self.title.clone().unwrap_or_default(),
            cwd: self.cwd().map(|p| p.to_string_lossy().into_owned()),
            screen,
            dividers,
        }
    }
}
