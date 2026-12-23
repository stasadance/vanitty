use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use alacritty_terminal::event::{Event as TermEvent, EventListener, WindowSize};
use alacritty_terminal::event_loop::{EventLoop, EventLoopSender, Msg};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::{Config, Term};
use alacritty_terminal::tty::{self, Options, Shell};
use anyhow::Result;

/// Events a session reports to its view, already filtered to what the UI needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// The grid changed and should be repainted.
    Wakeup,
    Title(String),
    ResetTitle,
    Bell,
    /// The program asked to put text on the clipboard (OSC 52).
    ClipboardStore(String),
    /// The child process exited.
    Exit(Option<i32>),
}

/// Terminal size in cells plus the pixel size of one cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    pub cols: u16,
    pub rows: u16,
    pub cell_width: u16,
    pub cell_height: u16,
}

impl Size {
    fn window_size(self) -> WindowSize {
        WindowSize {
            num_lines: self.rows,
            num_cols: self.cols,
            cell_width: self.cell_width,
            cell_height: self.cell_height,
        }
    }
}

impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.screen_lines()
    }

    fn screen_lines(&self) -> usize {
        usize::from(self.rows.max(1))
    }

    fn columns(&self) -> usize {
        usize::from(self.cols.max(1))
    }
}

#[derive(Debug, Clone, Default)]
pub struct SpawnOptions {
    /// `None` uses the platform default shell.
    pub program: Option<String>,
    pub args: Vec<String>,
    pub cwd: Option<PathBuf>,
    pub env: HashMap<String, String>,
    pub scrollback: usize,
}

#[derive(Clone)]
pub struct Listener {
    on_event: Arc<dyn Fn(Event) + Send + Sync>,
    /// Where replies to the program (device attributes, cursor reports) go; set once the
    /// event loop exists.
    pty: Arc<OnceLock<EventLoopSender>>,
}

impl EventListener for Listener {
    fn send_event(&self, event: TermEvent) {
        let event = match event {
            TermEvent::Wakeup => Event::Wakeup,
            TermEvent::Title(title) => Event::Title(title),
            TermEvent::ResetTitle => Event::ResetTitle,
            TermEvent::Bell => Event::Bell,
            TermEvent::ClipboardStore(_, text) => Event::ClipboardStore(text),
            TermEvent::ChildExit(status) => Event::Exit(status.code()),
            TermEvent::Exit => Event::Exit(None),
            TermEvent::PtyWrite(text) => {
                if let Some(pty) = self.pty.get() {
                    let _ = pty.send(Msg::Input(text.into_bytes().into()));
                }
                return;
            }
            _ => return,
        };
        (self.on_event)(event);
    }
}

/// One running shell and its terminal state.
pub struct Session {
    term: Arc<FairMutex<Term<Listener>>>,
    pty: EventLoopSender,
    size: Size,
    pid: Option<u32>,
}

impl Session {
    /// Starts the shell. `on_event` runs on the PTY reader thread.
    pub fn spawn(
        options: SpawnOptions,
        size: Size,
        on_event: impl Fn(Event) + Send + Sync + 'static,
    ) -> Result<Self> {
        let pty_slot = Arc::new(OnceLock::new());
        let listener = Listener {
            on_event: Arc::new(on_event),
            pty: Arc::clone(&pty_slot),
        };
        let config = Config {
            scrolling_history: options.scrollback,
            ..Config::default()
        };
        let term = Arc::new(FairMutex::new(Term::new(config, &size, listener.clone())));
        let pty_options = Options {
            shell: options
                .program
                .map(|program| Shell::new(program, options.args)),
            working_directory: options.cwd,
            drain_on_exit: true,
            env: options.env,
            #[cfg(windows)]
            escape_args: true,
        };
        let pty = tty::new(&pty_options, size.window_size(), 0)?;
        #[cfg(unix)]
        let pid = Some(pty.child().id());
        #[cfg(not(unix))]
        let pid = None;
        let event_loop = EventLoop::new(Arc::clone(&term), listener, pty, true, false)?;
        let sender = event_loop.channel();
        let _ = pty_slot.set(event_loop.channel());
        event_loop.spawn();
        Ok(Self {
            term,
            pty: sender,
            size,
            pid,
        })
    }

    /// The shared terminal state. Lock it briefly: the PTY reader thread needs it too.
    pub fn term(&self) -> &Arc<FairMutex<Term<Listener>>> {
        &self.term
    }

    pub fn pid(&self) -> Option<u32> {
        self.pid
    }

    pub fn size(&self) -> Size {
        self.size
    }

    pub fn write(&self, bytes: impl Into<Vec<u8>>) {
        let _ = self.pty.send(Msg::Input(bytes.into().into()));
    }

    pub fn resize(&mut self, size: Size) {
        if size == self.size {
            return;
        }
        self.size = size;
        self.term.lock().resize(size);
        let _ = self.pty.send(Msg::Resize(size.window_size()));
    }

    /// Scrolls the viewport; positive moves up into history.
    pub fn scroll(&self, lines: i32) {
        self.term
            .lock()
            .scroll_display(alacritty_terminal::grid::Scroll::Delta(lines));
    }
}

impl Session {
    pub fn scroll_to_bottom(&self) {
        self.term
            .lock()
            .scroll_display(alacritty_terminal::grid::Scroll::Bottom);
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.pty.send(Msg::Shutdown);
    }
}
