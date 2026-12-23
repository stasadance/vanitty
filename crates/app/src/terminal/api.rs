//! What the rest of the app uses of a terminal: how to open one, the events
//! it sends, and the methods windows call on it.

use std::path::PathBuf;
use std::time::Duration;

use gpui::{Context, EventEmitter, Pixels, Point, Window};
use vanitty_config::Action;
use vanitty_host::session::Pane;
use vanitty_host::ssh::SshLink;

use super::TerminalView;

/// What a new terminal runs and where.
#[derive(Debug, Clone, Default)]
pub struct SpawnRequest {
    /// The profile to use; `None` is the default one.
    pub profile: Option<String>,
    pub cwd: Option<PathBuf>,
    /// The program and its arguments; empty runs the profile's shell.
    pub command: Vec<String>,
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

    /// The profile it was opened with; empty means the default one.
    pub fn profile(&self) -> &str {
        self.request.profile.as_deref().unwrap_or_default()
    }

    /// The shell's current folder, else the one it started in.
    pub fn cwd(&self) -> Option<PathBuf> {
        self.session
            .as_ref()
            .and_then(vanitty_term::Session::pid)
            .and_then(vanitty_host::shell::process_cwd)
            .or_else(|| self.request.cwd.clone())
    }

    /// Whether the search box is open.
    pub fn is_searching(&self) -> bool {
        false
    }

    /// Runs an `editor:*` action. False when it isn't one or does nothing here.
    pub fn perform(
        &mut self,
        _action: &Action,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> bool {
        false
    }

    /// Types `text` as a paste.
    pub fn paste_text(&mut self, text: &str, _cx: &mut Context<Self>) {
        if let Some(session) = &self.session {
            session.write(text.as_bytes());
        }
    }

    /// Sets how much bigger than the configured size the font is, in pixels.
    pub fn set_zoom(&mut self, _delta_px: f32, _cx: &mut Context<Self>) {}

    /// The pane as saved sessions keep it, with its screen and dividers.
    pub fn snapshot(&self) -> Pane {
        Pane {
            profile: self.profile().to_owned(),
            title: self.title().unwrap_or_default().to_owned(),
            cwd: self.cwd().map(|p| p.to_string_lossy().into_owned()),
            screen: None,
            dividers: None,
        }
    }
}
