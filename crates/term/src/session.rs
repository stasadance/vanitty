//! One terminal: its grid, and the program running in it.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use alacritty_terminal::event::{Event as TermEvent, EventListener, WindowSize};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::color::COUNT;
use alacritty_terminal::term::{Config, Osc52, Term};
use alacritty_terminal::tty::{self, Options, Shell};
use alacritty_terminal::vte::ansi::{
    ClearMode, CursorShape, CursorStyle, Handler as _, Processor, Rgb,
};
use anyhow::Result;
use parking_lot::MutexGuard;

use crate::image::{Image, ImageId, ImageStore, Piece, Scanner, place};
use crate::keys::keyboard_modes_reply;
use crate::reader::{self, Message, Remote, lock};
use crate::search::Searcher;

/// Characters that end a word when double-clicking, as xterm.js has them.
const WORD_SEPARATORS: &str = " \t()[]{}',\"`│";

/// Events a session reports to its view, already filtered to what the UI needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// The grid changed. Not sent again until [`Session::take_wakeup`].
    Wakeup,
    Title(String),
    ResetTitle,
    Bell,
    /// The program asked to put text on the clipboard (OSC 52).
    ClipboardStore(String),
    /// The program ended, with its exit code unless a signal ended it.
    Exit(Option<i32>),
}

/// Terminal size in cells plus the size of one cell in device pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    pub cols: u16,
    pub rows: u16,
    pub cell_width: u16,
    pub cell_height: u16,
}

impl Size {
    pub(crate) fn window_size(self) -> WindowSize {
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

/// What to run.
#[derive(Debug, Clone, Default)]
pub struct SpawnOptions {
    pub program: String,
    pub args: Vec<String>,
    pub cwd: Option<PathBuf>,
    /// Changes to the inherited environment: `Some` sets a variable, `None`
    /// removes it.
    pub env: BTreeMap<String, Option<String>>,
}

/// How the terminal itself behaves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TermOptions {
    pub scrollback: usize,
    /// The cursor programs get until they pick another.
    pub cursor_shape: CursorShape,
    pub cursor_blink: bool,
    pub images: bool,
}

impl TermOptions {
    fn config(self) -> Config {
        Config {
            scrolling_history: self.scrollback,
            default_cursor_style: CursorStyle {
                shape: self.cursor_shape,
                blinking: self.cursor_blink,
            },
            semantic_escape_chars: WORD_SEPARATORS.to_owned(),
            osc52: Osc52::OnlyCopy,
            kitty_keyboard: true,
            ..Config::default()
        }
    }
}

/// Collects what the parser reports; the reader thread handles it right after
/// parsing, while it still holds the grid.
#[derive(Clone)]
pub struct Listener {
    queue: Arc<Mutex<Vec<TermEvent>>>,
}

impl EventListener for Listener {
    fn send_event(&self, event: TermEvent) {
        if !matches!(
            event,
            TermEvent::MouseCursorDirty | TermEvent::CursorBlinkingChange | TermEvent::Wakeup
        ) {
            lock(&self.queue).push(event);
        }
    }
}

/// What the view and the reader thread share.
pub(crate) struct Shared {
    pub term: Arc<FairMutex<Term<Listener>>>,
    pub queue: Arc<Mutex<Vec<TermEvent>>>,
    pub images: Mutex<ImageStore>,
    pub on_event: Box<dyn Fn(Event) + Send + Sync>,
    palette: Mutex<Vec<Rgb>>,
    images_enabled: AtomicBool,
    awake: AtomicBool,
    /// Held while the program's output changes the grid. A search holds it so
    /// lines stay put, without keeping the view from drawing.
    pub output: FairMutex<()>,
    /// Goes up when anything else changes the grid.
    revision: AtomicU64,
}

impl Shared {
    /// Locks the grid to change it from outside the reader thread.
    fn change(&self) -> MutexGuard<'_, Term<Listener>> {
        let term = self.term.lock();
        self.revision.fetch_add(1, Ordering::Relaxed);
        term
    }

    /// Read it with the grid locked.
    pub fn revision(&self) -> u64 {
        self.revision.load(Ordering::Relaxed)
    }

    pub fn images_enabled(&self) -> bool {
        self.images_enabled.load(Ordering::Relaxed)
    }

    pub fn color(&self, index: usize) -> Option<Rgb> {
        lock(&self.palette).get(index).copied()
    }

    /// Reports a change unless the view already has one to look at.
    pub fn wake(&self) {
        if !self.awake.swap(true, Ordering::AcqRel) {
            (self.on_event)(Event::Wakeup);
        }
    }

    /// The terminal's answer to a query, changed to say what Vanitty can do:
    /// whether sixels are drawn, and which keyboard modes work.
    pub fn reply(&self, reply: String) -> String {
        if let Some(modes) = keyboard_modes_reply(&reply) {
            modes
        } else if reply == "\x1b[?6c" && self.images_enabled() {
            "\x1b[?62;4;22c".to_owned()
        } else {
            reply
        }
    }
}

/// One terminal and, while it runs, its program.
pub struct Session {
    shared: Arc<Shared>,
    remote: Option<Remote>,
    options: TermOptions,
    size: Size,
    pid: Option<u32>,
}

impl Session {
    /// An empty terminal with nothing running. `on_event` is called on the
    /// reader thread.
    pub fn new(
        options: TermOptions,
        size: Size,
        on_event: impl Fn(Event) + Send + Sync + 'static,
    ) -> Self {
        let queue = Arc::new(Mutex::new(Vec::new()));
        let listener = Listener {
            queue: Arc::clone(&queue),
        };
        let term = Term::new(options.config(), &size, listener);
        Self {
            shared: Arc::new(Shared {
                term: Arc::new(FairMutex::new(term)),
                queue,
                images: Mutex::default(),
                on_event: Box::new(on_event),
                palette: Mutex::default(),
                images_enabled: AtomicBool::new(options.images),
                awake: AtomicBool::new(false),
                output: FairMutex::new(()),
                revision: AtomicU64::new(0),
            }),
            remote: None,
            options,
            size,
            pid: None,
        }
    }

    /// Runs a program in the terminal, below what it already shows.
    pub fn start(&mut self, options: SpawnOptions) -> Result<()> {
        self.stop();
        // Consoles expect to start with an empty screen, and place text by
        // its row. What's there scrolls up into the history.
        #[cfg(windows)]
        self.feed(b"\x1b[2J\x1b[H");
        let pty = tty::new(&pty_options(options), self.size.window_size(), 0)?;
        #[cfg(unix)]
        {
            self.pid = Some(pty.child().id());
        }
        self.remote = Some(reader::spawn(pty, Arc::clone(&self.shared), self.size)?);
        Ok(())
    }

    /// Ends the program, if one runs; the grid stays.
    pub fn stop(&mut self) {
        self.pid = None;
        if let Some(remote) = self.remote.take() {
            remote.send(Message::Shutdown);
        }
    }

    /// The shared terminal state. Lock it briefly: the reader thread needs it too.
    pub fn term(&self) -> &Arc<FairMutex<Term<Listener>>> {
        &self.shared.term
    }

    /// The program's process, where the platform tells.
    pub fn pid(&self) -> Option<u32> {
        self.pid
    }

    pub fn size(&self) -> Size {
        self.size
    }

    /// Lets the next change be reported. Call it before reading the grid.
    pub fn take_wakeup(&self) {
        self.shared.awake.store(false, Ordering::Release);
    }

    /// Sends input to the program.
    pub fn write(&self, bytes: impl Into<Vec<u8>>) {
        let bytes = bytes.into();
        if let Some(remote) = self.remote.as_ref().filter(|_| !bytes.is_empty()) {
            remote.send(Message::Input(bytes));
        }
    }

    /// Shows bytes as if the program had printed them. Queries in them go
    /// unanswered.
    pub fn feed(&self, bytes: &[u8]) {
        let mut term = self.shared.change();
        let mut parser: Processor = Processor::new();
        parser.advance(&mut *term, bytes);
        parser.stop_sync(&mut *term);
        lock(&self.shared.queue).clear();
        drop(term);
        self.shared.wake();
    }

    /// Like [`feed`](Self::feed), and draws the images in it.
    pub fn print(&self, bytes: &[u8]) {
        let mut parser: Processor = Processor::new();
        for piece in Scanner::default().scan(bytes, self.size) {
            let mut term = self.shared.change();
            match piece {
                Piece::Text(text) => parser.advance(&mut *term, &text),
                Piece::Image(image) => {
                    place(&mut term, &mut lock(&self.shared.images), image, self.size);
                }
            }
            lock(&self.shared.queue).clear();
        }
        self.shared.wake();
    }

    pub fn resize(&mut self, size: Size) {
        if size == self.size {
            return;
        }
        self.size = size;
        self.shared.change().resize(size);
        if let Some(remote) = &self.remote {
            remote.send(Message::Resize(size));
        }
    }

    pub fn set_options(&mut self, options: TermOptions) {
        if options == self.options {
            return;
        }
        self.options = options;
        self.shared.change().set_options(options.config());
        self.shared
            .images_enabled
            .store(options.images, Ordering::Relaxed);
        if !options.images {
            lock(&self.shared.images).clear();
        }
    }

    /// Sets the colors reported to programs that ask, by palette index.
    pub fn set_palette(&self, color: impl Fn(usize) -> Rgb) {
        *lock(&self.shared.palette) = (0..COUNT).map(color).collect();
    }

    /// For searching the terminal on another thread.
    pub fn searcher(&self) -> Searcher {
        Searcher::new(Arc::clone(&self.shared))
    }

    pub fn image(&self, id: ImageId) -> Option<Arc<Image>> {
        lock(&self.shared.images).get(id)
    }

    /// Scrolls the viewport; [`Scroll::Delta`] moves up into history when positive.
    pub fn scroll(&self, scroll: Scroll) {
        self.shared.term.lock().scroll_display(scroll);
    }

    /// Clears the screen and scrollback but keeps the cursor's line, moved to
    /// the top.
    pub fn clear(&self) {
        let mut term = self.shared.change();
        let cursor = term.grid().cursor.point;
        if cursor.line.0 > 0 {
            let region = alacritty_terminal::index::Line(0)
                ..alacritty_terminal::index::Line(self.size.rows.into());
            let lines = usize::try_from(cursor.line.0).unwrap_or(0);
            term.grid_mut().scroll_up(&region, lines);
            term.grid_mut().cursor.point.line.0 = 0;
        }
        term.clear_screen(ClearMode::Saved);
        term.selection = None;
        drop(term);
        self.shared.wake();
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(unix)]
fn pty_options(options: SpawnOptions) -> Options {
    // Set by alacritty_terminal; Vanitty isn't Alacritty.
    const FOREIGN: [&str; 2] = ["ALACRITTY_WINDOW_ID", "WINDOWID"];
    // The PTY layer can only set variables, so `env` removes them. It then
    // becomes the program, keeping the process id.
    let removed = options
        .env
        .iter()
        .filter(|(_, value)| value.is_none())
        .map(|(name, _)| name.as_str())
        .chain(FOREIGN);
    let args = removed
        .flat_map(|name| ["-u", name])
        .map(str::to_owned)
        .chain([options.program])
        .chain(options.args)
        .collect();
    Options {
        shell: Some(Shell::new("/usr/bin/env".to_owned(), args)),
        working_directory: options.cwd,
        drain_on_exit: true,
        env: set_variables(options.env),
    }
}

/// Windows needs no removals: only the Linux `AppImage` asks for them.
#[cfg(windows)]
fn pty_options(options: SpawnOptions) -> Options {
    Options {
        shell: Some(Shell::new(options.program, options.args)),
        working_directory: options.cwd,
        drain_on_exit: true,
        env: set_variables(options.env),
        escape_args: true,
    }
}

fn set_variables(
    env: BTreeMap<String, Option<String>>,
) -> std::collections::HashMap<String, String> {
    env.into_iter()
        .filter_map(|(name, value)| Some((name, value?)))
        .collect()
}
