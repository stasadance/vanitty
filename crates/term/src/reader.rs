//! The thread that reads a program's output into the grid and writes input
//! back. Unlike alacritty's own loop it sees the raw stream, so it can take
//! out images and answer queries with the grid at hand.

use std::collections::VecDeque;
use std::io::{ErrorKind, Read as _, Write as _};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use alacritty_terminal::event::{Event as TermEvent, OnResize as _};
use alacritty_terminal::term::{ClipboardType, Term};
use alacritty_terminal::tty::{ChildEvent, EventedPty as _, EventedReadWrite as _, Pty};
use alacritty_terminal::vte::ansi::Processor;
use anyhow::Result;
use polling::{Event as PollEvent, Events, PollMode, Poller};

use crate::image::{Piece, Scanner, place};
use crate::session::{Event, Listener, Shared, Size};

/// Most bytes parsed before the window gets a chance to draw.
const CHUNK: usize = 64 * 1024;
/// How long a program may take to end once its terminal closes.
#[cfg(unix)]
const GRACE: Duration = Duration::from_secs(2);
/// The poller key of the PTY itself on every platform is not this one.
const CHILD_EVENT: usize = 1;
#[cfg(unix)]
const PTY_KEY: usize = 0;
#[cfg(windows)]
const PTY_KEY: usize = alacritty_terminal::tty::PTY_READ_WRITE_TOKEN;

pub(crate) enum Message {
    Input(Vec<u8>),
    Resize(Size),
    Shutdown,
}

/// Sends input to the reader thread.
#[derive(Clone)]
pub(crate) struct Remote {
    sender: Sender<Message>,
    poller: Arc<Poller>,
}

impl Remote {
    pub fn send(&self, message: Message) {
        if self.sender.send(message).is_ok() {
            let _ = self.poller.notify();
        }
    }
}

pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Reader {
    pty: Pty,
    shared: Arc<Shared>,
    poller: Arc<Poller>,
    messages: Receiver<Message>,
    parser: Processor,
    scanner: Scanner,
    size: Size,
    output: VecDeque<u8>,
    /// The program ended by itself.
    exited: bool,
}

enum Flow {
    Continue,
    Stop,
}

/// Starts reading `pty` into the terminal until the program ends or
/// [`Message::Shutdown`] arrives.
pub(crate) fn spawn(pty: Pty, shared: Arc<Shared>, size: Size) -> Result<Remote> {
    let (sender, messages) = channel();
    let poller = Arc::new(Poller::new()?);
    let reader = Reader {
        pty,
        shared,
        poller: Arc::clone(&poller),
        messages,
        parser: Processor::new(),
        scanner: Scanner::default(),
        size,
        output: VecDeque::new(),
        exited: false,
    };
    std::thread::Builder::new()
        .name("terminal".into())
        .spawn(move || reader.run())?;
    Ok(Remote { sender, poller })
}

/// Closes the terminal and waits for its program to end, for a while. Dropping
/// a PTY waits without end, and with it this thread.
#[cfg(unix)]
fn hang_up(pty: &mut Pty) {
    use rustix::process::{Pid, Signal, WaitId, WaitIdOptions, kill_process_group, waitid};

    // Closing the last handle tells the programs in the terminal.
    match std::fs::File::open("/dev/null") {
        Ok(nothing) => *pty.reader() = nothing,
        Err(error) => log::warn!("can't close the terminal: {error}"),
    }
    let Some(pid) = i32::try_from(pty.child().id()).ok().and_then(Pid::from_raw) else {
        return;
    };
    let _ = kill_process_group(pid, Signal::HUP);
    let ended = || {
        // Leaves the program's status for the PTY to take.
        let look = WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT;
        !matches!(waitid(WaitId::Pid(pid), look), Ok(None))
    };
    let deadline = Instant::now() + GRACE;
    while !ended() {
        if Instant::now() >= deadline {
            let _ = kill_process_group(pid, Signal::KILL);
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Windows closes what runs in a terminal along with it.
#[cfg(windows)]
fn hang_up(_pty: &mut Pty) {}

impl Reader {
    fn run(mut self) {
        eprintln!("DBG reader runs");
        let mode = PollMode::Level;
        let mut interest = PollEvent::readable(PTY_KEY);
        // SAFETY: the PTY is deregistered below, before it is dropped.
        if let Err(error) = unsafe { self.pty.register(&self.poller, interest, mode) } {
            log::error!("can't watch the terminal: {error}");
            return;
        }
        let mut buffer = vec![0u8; CHUNK];
        let mut events = Events::new();
        loop {
            events.clear();
            let deadline = self.parser.sync_timeout().sync_timeout();
            let timeout = deadline.map(|at| at.saturating_duration_since(Instant::now()));
            match self.poller.wait(&mut events, timeout) {
                Err(error) if error.kind() == ErrorKind::Interrupted => continue,
                Err(error) => {
                    log::error!("can't wait for the terminal: {error}");
                    break;
                }
                Ok(n) => eprintln!("DBG poll {n} {:?}", events.iter().collect::<Vec<_>>()),
            }
            if deadline.is_some_and(|at| at <= Instant::now()) {
                self.end_sync();
            }
            if matches!(self.take_messages(), Flow::Stop)
                || matches!(self.handle(&events, &mut buffer), Flow::Stop)
            {
                break;
            }
            if interest.writable == self.output.is_empty() {
                interest.writable = !self.output.is_empty();
                if let Err(error) = self.pty.reregister(&self.poller, interest, mode) {
                    log::error!("can't watch the terminal: {error}");
                    break;
                }
            }
        }
        eprintln!("DBG reader ends");
        let _ = self.pty.deregister(&self.poller);
        if !self.exited {
            hang_up(&mut self.pty);
        }
    }

    fn take_messages(&mut self) -> Flow {
        loop {
            match self.messages.try_recv() {
                Ok(Message::Input(bytes)) => self.output.extend(bytes),
                Ok(Message::Resize(size)) => {
                    self.size = size;
                    eprintln!("DBG resize {size:?}");
                    self.pty.on_resize(size.window_size());
                }
                Ok(Message::Shutdown) | Err(TryRecvError::Disconnected) => return Flow::Stop,
                Err(TryRecvError::Empty) => return Flow::Continue,
            }
        }
    }

    fn handle(&mut self, events: &Events, buffer: &mut [u8]) -> Flow {
        for event in events.iter() {
            if event.key == CHILD_EVENT {
                if let Some(ChildEvent::Exited(status)) = self.pty.next_child_event() {
                    while self.read(buffer) == buffer.len() {}
                    self.end_sync();
                    self.exited = true;
                    let code = status.and_then(|s| s.code());
                    (self.shared.on_event)(Event::Exit(code));
                    return Flow::Stop;
                }
                continue;
            }
            if event.readable {
                self.read(buffer);
            }
            if event.writable && !self.write() {
                return Flow::Stop;
            }
        }
        Flow::Continue
    }

    /// Reads and parses up to one buffer of output; returns its length.
    fn read(&mut self, buffer: &mut [u8]) -> usize {
        let mut length = 0;
        while length < buffer.len() {
            match self.pty.reader().read(&mut buffer[length..]) {
                Ok(0) => break,
                Ok(count) => length += count,
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(error) if error.kind() == ErrorKind::WouldBlock => break,
                Err(_) => {
                    // Linux reports the program closing its side as an error.
                    // The child's exit follows; don't spin until then.
                    if length == 0 {
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    break;
                }
            }
        }
        if length > 0 {
            self.parse(&buffer[..length]);
        }
        length
    }

    fn parse(&mut self, bytes: &[u8]) {
        eprintln!("DBG parse {:?}", String::from_utf8_lossy(bytes));
        let mut notices = Notices::default();
        // Decoding happens here, before the grid is locked.
        let pieces = if self.shared.images_enabled() {
            self.scanner.scan(bytes, self.size)
        } else {
            vec![Piece::Text(bytes.into())]
        };
        let _turn = self.shared.output.lock();
        for piece in pieces {
            let mut term = self.shared.term.lock();
            match piece {
                Piece::Text(text) => self.parser.advance(&mut *term, &text),
                Piece::Image(image) => {
                    self.parser.stop_sync(&mut *term);
                    place(&mut term, &mut lock(&self.shared.images), image, self.size);
                }
            }
            notices.collect(&self.shared, &term, self.size, &mut self.output);
        }
        notices.send(&self.shared);
        eprintln!("DBG parsed");
    }

    /// Shows what a program held back with a synchronized update it never
    /// ended.
    fn end_sync(&mut self) {
        let _turn = self.shared.output.lock();
        let mut term = self.shared.term.lock();
        self.parser.stop_sync(&mut *term);
        let mut notices = Notices::default();
        notices.collect(&self.shared, &term, self.size, &mut self.output);
        drop(term);
        notices.send(&self.shared);
    }

    /// Writes queued input; false when the terminal is gone.
    fn write(&mut self) -> bool {
        while !self.output.is_empty() {
            let (front, _) = self.output.as_slices();
            match self.pty.writer().write(front) {
                Ok(0) => break,
                Ok(count) => drop(self.output.drain(..count)),
                Err(error) => match error.kind() {
                    ErrorKind::Interrupted => {}
                    ErrorKind::WouldBlock => break,
                    _ => {
                        log::error!("can't write to the terminal: {error}");
                        return false;
                    }
                },
            }
        }
        true
    }
}

/// What one chunk of output tells the view, the last of each kind: a program
/// that rings or renames without end must not flood it.
#[derive(Default)]
struct Notices {
    title: Option<Event>,
    bell: Option<Event>,
    clipboard: Option<Event>,
}

impl Notices {
    /// Answers the program's queries, in order, and keeps the rest.
    fn collect(
        &mut self,
        shared: &Shared,
        term: &Term<Listener>,
        size: Size,
        output: &mut VecDeque<u8>,
    ) {
        let events = std::mem::take(&mut *lock(&shared.queue));
        for event in events {
            match event {
                TermEvent::PtyWrite(text) => {
                    output.extend(shared.reply(text).into_bytes());
                }
                TermEvent::ColorRequest(index, format) => {
                    if let Some(color) = term.colors()[index].or_else(|| shared.color(index)) {
                        output.extend(format(color).into_bytes());
                    }
                }
                TermEvent::TextAreaSizeRequest(format) => {
                    output.extend(format(size.window_size()).into_bytes());
                }
                TermEvent::Title(title) => self.title = Some(Event::Title(title)),
                TermEvent::ResetTitle => self.title = Some(Event::ResetTitle),
                TermEvent::Bell => self.bell = Some(Event::Bell),
                // The primary selection is left to the mouse. Reading the
                // clipboard (`ClipboardLoad`) is never answered.
                TermEvent::ClipboardStore(ClipboardType::Clipboard, text) => {
                    self.clipboard = Some(Event::ClipboardStore(text));
                }
                _ => {}
            }
        }
    }

    fn send(self, shared: &Shared) {
        for event in [self.title, self.bell, self.clipboard] {
            event.into_iter().for_each(&shared.on_event);
        }
        shared.wake();
    }
}

#[cfg(all(test, unix))]
mod tests {
    use alacritty_terminal::vte::ansi::CursorShape;

    use super::*;
    use crate::session::{Session, SpawnOptions, TermOptions};

    fn run(script: &str) -> (Session, Receiver<Event>) {
        let options = TermOptions {
            scrollback: 100,
            cursor_shape: CursorShape::Block,
            cursor_blink: false,
            images: true,
        };
        let size = Size {
            cols: 80,
            rows: 24,
            cell_width: 8,
            cell_height: 16,
        };
        let (sender, events) = channel();
        let mut session = Session::new(options, size, move |event| {
            let _ = sender.send(event);
        });
        let spawn = SpawnOptions {
            program: "/bin/sh".into(),
            args: vec!["-c".into(), script.into()],
            ..SpawnOptions::default()
        };
        session.start(spawn).unwrap();
        (session, events)
    }

    #[test]
    fn floods_of_bells_and_titles_are_joined() {
        let script = "i=0; while [ $i -lt 5000 ]; do printf '\\a\\033]0;t%d\\a' $i; i=$((i+1)); done \
            | cat > /tmp/$$; cat /tmp/$$; rm /tmp/$$";
        let (_session, events) = run(script);
        let mut events: Vec<_> = events
            .iter()
            .take_while(|event| !matches!(event, Event::Exit(_)))
            .collect();
        events.retain(|event| *event != Event::Wakeup);
        assert!(events.contains(&Event::Title("t4999".into())));
        assert!(events.contains(&Event::Bell));
        assert!(events.len() < 500, "{} events", events.len());
    }

    #[test]
    fn programs_that_ignore_hanging_up_are_killed() {
        let (session, events) = run("trap '' HUP TERM INT; echo; while :; do sleep 0.1; done");
        assert_eq!(events.recv(), Ok(Event::Wakeup));
        let pid = session.pid().unwrap();
        let is_running = || std::path::Path::new(&format!("/proc/{pid}")).exists();
        drop(session);
        // The channel closes when the thread is gone.
        let deadline = Duration::from_secs(20);
        while events.recv_timeout(deadline).is_ok() {}
        if cfg!(target_os = "linux") {
            assert!(!is_running());
        }
        assert_eq!(events.try_recv(), Err(TryRecvError::Disconnected));
    }
}

/// These need the console host that ships with Vanitty, from
/// `cargo xtask conpty target/conpty`, with that folder on the PATH.
#[cfg(all(test, windows))]
mod windows_tests {
    use alacritty_terminal::grid::Dimensions as _;
    use alacritty_terminal::index::Column;
    use alacritty_terminal::term::TermMode;
    use alacritty_terminal::vte::ansi::CursorShape;

    use super::*;
    use crate::image::image_cell;
    use crate::session::{Session, SpawnOptions, TermOptions};

    /// Runs a PowerShell script below `before`, until it ends.
    fn run(before: &str, script: &str) -> Session {
        let options = TermOptions {
            scrollback: 100,
            cursor_shape: CursorShape::Block,
            cursor_blink: false,
            images: true,
        };
        let size = Size {
            cols: 80,
            rows: 24,
            cell_width: 8,
            cell_height: 16,
        };
        let (sender, events) = channel();
        let mut session = Session::new(options, size, move |event| {
            let _ = sender.send(event);
        });
        session.feed(before.as_bytes());
        let script = format!("$e = [string][char]27; {script}");
        let spawn = SpawnOptions {
            program: "powershell.exe".into(),
            args: ["-NoLogo", "-NoProfile", "-Command", &script]
                .map(str::to_owned)
                .into(),
            ..SpawnOptions::default()
        };
        session.start(spawn).unwrap();
        while !matches!(
            events.recv_timeout(Duration::from_secs(60)).unwrap(),
            Event::Exit(_)
        ) {}
        session
    }

    fn lines(session: &Session) -> Vec<String> {
        let term = session.term().lock();
        let grid = term.grid();
        (grid.topmost_line().0..=grid.bottommost_line().0)
            .map(|line| {
                let row = &grid[alacritty_terminal::index::Line(line)];
                let text: String = (0..80).map(|column| row[Column(column)].c).collect();
                text.trim_end().to_owned()
            })
            .collect()
    }

    #[test]
    #[ignore = "needs the console host"]
    fn sixels_get_through() {
        let session = run(
            "",
            "[Console]::Write($e + 'Pq#0;2;100;0;0#0~~~~' + $e + '\\')",
        );
        let term = session.term().lock();
        let mut cells = term.grid().display_iter();
        assert!(cells.any(|cell| image_cell(&cell).is_some()));
    }

    #[test]
    #[ignore = "needs the console host"]
    fn programs_can_turn_on_the_kitty_keyboard() {
        let session = run("", "[Console]::Write($e + '[>1u')");
        let mode = *session.term().lock().mode();
        assert!(mode.contains(TermMode::DISAMBIGUATE_ESC_CODES));
    }

    #[test]
    #[ignore = "needs the console host"]
    fn earlier_text_is_not_written_over() {
        let session = run(
            "one\r\ntwo\r\n",
            "[Console]::SetCursorPosition(0, 1); [Console]::Write('new')",
        );
        let lines = lines(&session);
        let at = |text| lines.iter().position(|line| line == text);
        assert!(at("one") < at("two") && at("two") < at("new"), "{lines:?}");
        assert!(at("one").is_some(), "{lines:?}");
    }
}
