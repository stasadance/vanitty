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
    };
    std::thread::Builder::new()
        .name("terminal".into())
        .spawn(move || reader.run())?;
    Ok(Remote { sender, poller })
}

impl Reader {
    fn run(mut self) {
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
                Ok(_) => {}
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
        let _ = self.pty.deregister(&self.poller);
    }

    fn take_messages(&mut self) -> Flow {
        loop {
            match self.messages.try_recv() {
                Ok(Message::Input(bytes)) => self.output.extend(bytes),
                Ok(Message::Resize(size)) => {
                    self.size = size;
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
        if !self.shared.images_enabled() {
            let mut term = self.shared.term.lock();
            self.parser.advance(&mut *term, bytes);
            Self::dispatch(&self.shared, &term, self.size, &mut self.output);
            return;
        }
        // Decoding happens here, before the grid is locked.
        for piece in self.scanner.scan(bytes, self.size) {
            let mut term = self.shared.term.lock();
            match piece {
                Piece::Text(text) => self.parser.advance(&mut *term, &text),
                Piece::Image(image) => {
                    self.parser.stop_sync(&mut *term);
                    place(&mut term, &mut lock(&self.shared.images), image, self.size);
                }
            }
            Self::dispatch(&self.shared, &term, self.size, &mut self.output);
        }
    }

    /// Shows what a program held back with a synchronized update it never
    /// ended.
    fn end_sync(&mut self) {
        let mut term = self.shared.term.lock();
        self.parser.stop_sync(&mut *term);
        Self::dispatch(&self.shared, &term, self.size, &mut self.output);
    }

    /// Answers the program's queries, in order, and passes the rest on.
    fn dispatch(shared: &Shared, term: &Term<Listener>, size: Size, output: &mut VecDeque<u8>) {
        let events = std::mem::take(&mut *lock(&shared.queue));
        for event in events {
            let event = match event {
                TermEvent::PtyWrite(text) => {
                    output.extend(shared.device_attributes(text).into_bytes());
                    continue;
                }
                TermEvent::ColorRequest(index, format) => {
                    if let Some(color) = term.colors()[index].or_else(|| shared.color(index)) {
                        output.extend(format(color).into_bytes());
                    }
                    continue;
                }
                TermEvent::TextAreaSizeRequest(format) => {
                    output.extend(format(size.window_size()).into_bytes());
                    continue;
                }
                TermEvent::Title(title) => Event::Title(title),
                TermEvent::ResetTitle => Event::ResetTitle,
                TermEvent::Bell => Event::Bell,
                // The primary selection is left to the mouse. Reading the
                // clipboard (`ClipboardLoad`) is never answered.
                TermEvent::ClipboardStore(ClipboardType::Clipboard, text) => {
                    Event::ClipboardStore(text)
                }
                _ => continue,
            };
            (shared.on_event)(event);
        }
        shared.wake();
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
