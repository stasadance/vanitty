//! One terminal pane: a shell session, drawn on the character grid and sent
//! the user's keyboard and mouse input.

mod api;
mod bell;
mod boxdraw;
mod element;
mod frame;
mod glyphs;
mod images;
mod input;
mod links;
mod metrics;
mod mouse;
mod paint;
mod run;
mod scroll;
mod search;

use std::time::Duration;

use futures::StreamExt as _;
use futures::channel::{mpsc::UnboundedReceiver, oneshot};
use futures::future::select;
use gpui::{
    App, Context, ExternalPaths, FocusHandle, Focusable, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Styled as _, Subscription, Task, Window, div,
    prelude::FluentBuilder as _,
};
use vanitty_config::{CursorShape, TermConfig};
use vanitty_term::alacritty_terminal::term::TermMode;
use vanitty_term::alacritty_terminal::vte::ansi::CursorShape as TermCursorShape;
use vanitty_term::{Event, Session, Size, TermOptions};

pub use api::{SpawnRequest, TerminalEvent};

use self::element::TerminalElement;
use self::glyphs::RowCache;
use self::metrics::Layout;
use crate::colors::Palette;
use crate::fonts::TermFonts;
use crate::store::Store;

/// How long the cursor stays on, and off.
const BLINK: Duration = Duration::from_millis(530);

/// The longest wait for the screen to refresh. A hidden window may not.
const LONGEST_FRAME: Duration = Duration::from_millis(50);

/// Most events handled before drawing again.
const MAX_BATCH: usize = 256;

/// The size before the first layout.
const FIRST_SIZE: Size = Size {
    cols: 80,
    rows: 24,
    cell_width: 8,
    cell_height: 16,
};

/// A blinking cursor's state.
#[derive(Default)]
struct Blink {
    off: bool,
    /// Whether the cursor last drawn is one that blinks.
    wanted: bool,
    task: Option<Task<()>>,
}

pub struct TerminalView {
    request: SpawnRequest,
    profile: String,
    config: TermConfig,
    zoom: f32,
    palette: Palette,
    fonts: TermFonts,
    session: Session,
    run: run::Run,
    /// The title the program set.
    title: Option<String>,
    focus: FocusHandle,
    /// Focused, in the active window.
    active: bool,
    /// As last drawn; `None` before that.
    layout: Option<Layout>,
    rows: RowCache,
    images: images::ImageCache,
    blink: Blink,
    scroll: scroll::ScrollState,
    mouse: mouse::MouseState,
    hover: links::Hover,
    search: Option<search::SearchBox>,
    /// Text an input method is still composing.
    composing: Option<String>,
    _events: Task<()>,
    _subscriptions: Vec<Subscription>,
}

impl TerminalView {
    /// Opens a terminal. Its shell starts when it is first drawn, once the
    /// size is known.
    pub fn new(request: SpawnRequest, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let resolved = &Store::global(cx).resolved;
        let profile = resolved.profile(request.profile.as_deref()).name.clone();
        let config = resolved.profile_config(Some(&profile));
        let (sender, events) = futures::channel::mpsc::unbounded();
        let session = Session::new(term_options(&config), FIRST_SIZE, move |event| {
            let _ = sender.unbounded_send(event);
        });
        let palette = Palette::new(&config);
        session.set_palette(|index| palette.reported(index));
        let focus = cx.focus_handle();
        let subscriptions = vec![
            cx.observe_global::<Store>(Self::reload_config),
            cx.on_focus(&focus, window, |this, window, cx| {
                this.set_active(window.is_window_active(), cx);
            }),
            cx.on_blur(&focus, window, |this, _, cx| this.set_active(false, cx)),
            cx.observe_window_activation(window, |this, window, cx| {
                let focused = this.focus.is_focused(window);
                this.set_active(focused && window.is_window_active(), cx);
            }),
        ];
        Self {
            profile,
            zoom: 0.,
            palette,
            fonts: TermFonts::new(&config, cx),
            session,
            run: run::Run::default(),
            title: None,
            focus,
            active: false,
            layout: None,
            rows: RowCache::new(),
            images: images::ImageCache::default(),
            blink: Blink::default(),
            scroll: scroll::ScrollState::default(),
            mouse: mouse::MouseState::default(),
            hover: links::Hover::default(),
            search: None,
            composing: None,
            _events: Self::listen(events, window, cx),
            _subscriptions: subscriptions,
            config,
            request,
        }
    }

    /// Handles session events in batches, so a flood of output means one
    /// repaint per frame.
    fn listen(
        mut events: UnboundedReceiver<Event>,
        window: &Window,
        cx: &Context<Self>,
    ) -> Task<()> {
        cx.spawn_in(window, async move |this, cx| {
            while let Some(event) = events.next().await {
                let mut batch = vec![event];
                while batch.len() < MAX_BATCH
                    && let Ok(more) = events.try_recv()
                {
                    batch.push(more);
                }
                let handled = this.update_in(cx, |this, window, cx| {
                    for event in batch {
                        this.handle_event(event, cx);
                    }
                    cx.notify();
                    let (refreshed, refresh) = oneshot::channel();
                    window.on_next_frame(move |_, _| {
                        let _ = refreshed.send(());
                    });
                    refresh
                });
                let Ok(refresh) = handled else {
                    break;
                };
                // The first event is shown at once, more as fast as the
                // screen refreshes.
                select(refresh, cx.background_executor().timer(LONGEST_FRAME)).await;
            }
        })
    }

    fn handle_event(&mut self, event: Event, cx: &mut Context<Self>) {
        match event {
            Event::Wakeup => {
                self.session.take_wakeup();
                self.refresh_hover(cx);
                self.search_soon(cx);
                cx.emit(TerminalEvent::Output);
            }
            Event::Title(title) => self.set_title(Some(title), cx),
            Event::ResetTitle => self.set_title(None, cx),
            Event::Bell => {
                self.ring(cx);
                cx.emit(TerminalEvent::Bell);
            }
            Event::ClipboardStore(text) => {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
            }
            Event::Exit(code) => self.program_ended(code, cx),
        }
    }

    fn set_title(&mut self, title: Option<String>, cx: &mut Context<Self>) {
        let title = title.filter(|title| !title.is_empty() && !is_windows_program(title));
        if self.title != title {
            self.title = title;
            cx.emit(TerminalEvent::TitleChanged);
        }
    }

    fn reload_config(&mut self, cx: &mut Context<Self>) {
        let config = Store::term_config(cx, Some(&self.profile));
        if config == self.config {
            return;
        }
        self.config = config;
        self.session.set_options(term_options(&self.config));
        self.palette = Palette::new(&self.config);
        self.session
            .set_palette(|index| self.palette.reported(index));
        let fonts = TermFonts::new(&self.config, cx);
        if fonts != self.fonts {
            self.fonts = fonts;
            self.rows.clear();
        }
        cx.notify();
    }

    fn set_active(&mut self, active: bool, cx: &mut Context<Self>) {
        if self.active == active {
            return;
        }
        self.active = active;
        if self.mode().contains(TermMode::FOCUS_IN_OUT) {
            let report: &[u8] = if active { b"\x1b[I" } else { b"\x1b[O" };
            self.session.write(report);
        }
        self.restart_blink(cx);
        // GPUI reports focus while it draws, when notifying does nothing.
        let id = cx.entity_id();
        cx.defer(move |cx| cx.notify(id));
    }

    fn mode(&self) -> TermMode {
        *self.session.term().lock().mode()
    }

    /// Shows the cursor and starts its rhythm over, as when typing.
    fn restart_blink(&mut self, cx: &mut Context<Self>) {
        self.blink.off = false;
        self.blink.task = self.active.then(|| {
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(BLINK).await;
                    let updated = this.update(cx, |this, cx| {
                        if this.blink.wanted || this.blink.off {
                            this.blink.off = this.blink.wanted && !this.blink.off;
                            cx.notify();
                        }
                    });
                    if updated.is_err() {
                        break;
                    }
                }
            })
        });
    }
}

fn term_options(config: &TermConfig) -> TermOptions {
    TermOptions {
        scrollback: config.scrollback as usize,
        cursor_shape: match config.cursor_shape {
            CursorShape::Block => TermCursorShape::Block,
            CursorShape::Beam => TermCursorShape::Beam,
            CursorShape::Underline => TermCursorShape::Underline,
        },
        cursor_blink: config.cursor_blink,
        images: config.image_support,
    }
}

/// Windows announces a shell's path as the title before the shell sets one.
fn is_windows_program(title: &str) -> bool {
    let bytes = title.as_bytes();
    bytes.len() > 3
        && bytes[0].is_ascii_alphabetic()
        && &bytes[1..3] == b":\\"
        && title.to_ascii_lowercase().ends_with(".exe")
}

impl Focusable for TerminalView {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for TerminalView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let search = self.render_search(cx);
        div()
            .id("terminal")
            .relative()
            .size_full()
            .track_focus(&self.focus)
            .when(self.focus.is_focused(window), |this| {
                this.key_context("Terminal")
            })
            .on_key_down(cx.listener(Self::key_down))
            .on_modifiers_changed(cx.listener(|this, _, _, cx| this.refresh_hover(cx)))
            .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                this.drop_files(paths.paths(), cx);
                window.focus(&this.focus, cx);
            }))
            .child(TerminalElement::new(cx.entity()))
            .children(self.render_link_target())
            .children(search)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn program_paths_are_not_titles() {
        assert!(is_windows_program(r"C:\Program Files\Git\bin\bash.exe"));
        assert!(!is_windows_program("vim C:\\a.exe"));
        assert!(!is_windows_program("C:\\"));
    }
}
