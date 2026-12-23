//! A GPUI view that draws one terminal session and sends it keyboard and mouse input.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use alacritty_terminal::grid::Dimensions as _;
use alacritty_terminal::term::TermMode;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::vte::ansi::CursorShape as AnsiCursorShape;
use futures::StreamExt as _;
use gpui::{
    App, Bounds, Context, EventEmitter, FocusHandle, Focusable, Font, FontStyle, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Pixels, Point, Render,
    ScrollEvent, SharedString, Styled as _, TextRun, Window, canvas, div, fill, font, point, px,
    size,
};
use vanitty_config::{Action, CursorShape, TermConfig};
use vanitty_host::session::Pane;
use vanitty_host::ssh::SshLink;
use vanitty_term::{Event, Key, Modifiers, Session, Size, SpawnOptions, encode_key};

use crate::colors::{Palette, dim};
use crate::fonts::first_family;
use crate::store::Store;

/// Cell metrics for the current font, measured once per font change.
#[derive(Clone, Copy)]
struct Metrics {
    cell: gpui::Size<Pixels>,
    font_size: Pixels,
}

/// What a new pane runs.
#[derive(Debug, Clone, Default)]
pub struct SpawnRequest {
    /// None for the default profile.
    pub profile: Option<String>,
    pub cwd: Option<PathBuf>,
    /// Runs instead of the profile's shell when not empty.
    pub command: Vec<String>,
    /// Names the pane's shell history.
    pub pane_id: Option<String>,
    /// The screen to bring back from an earlier run.
    pub restore: Option<Pane>,
}

#[derive(Debug, Clone)]
#[allow(dead_code)] // The terminal builder's view sends the rest.
pub enum TerminalEvent {
    TitleChanged,
    Exited {
        code: Option<i32>,
        elapsed: Duration,
    },
    Bell,
    Output,
    OpenSshLink(SshLink),
    /// Something went wrong that the user should know.
    Notify(String),
    /// A right click that wants the menu, in window coordinates.
    ContextMenu(Point<Pixels>),
}

impl EventEmitter<TerminalEvent> for TerminalView {}

pub struct TerminalView {
    request: SpawnRequest,
    profile: String,
    zoom: f32,
    started: Instant,
    session: Option<Session>,
    config: TermConfig,
    palette: Palette,
    font: Font,
    font_bold: Font,
    focus: FocusHandle,
    title: Option<String>,
    exited: bool,
}

impl TerminalView {
    pub fn new(request: SpawnRequest, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let resolved = &Store::global(cx).resolved;
        let profile = resolved.profile(request.profile.as_deref()).name.clone();
        let config = resolved.profile_config(Some(&profile));
        cx.observe_global::<Store>(|this, cx| {
            this.config = Store::term_config(cx, Some(&this.profile));
            this.palette = Palette::new(&this.config);
            cx.notify();
        })
        .detach();
        let family = first_family(&config.font_family);
        let font = font(family.clone());
        let font_bold = Font {
            weight: FontWeight::BOLD,
            ..font.clone()
        };
        let mut view = Self {
            request,
            profile,
            zoom: 0.,
            started: Instant::now(),
            session: None,
            palette: Palette::new(&config),
            config,
            font,
            font_bold,
            focus: cx.focus_handle(),
            title: None,
            exited: false,
        };
        view.spawn(window, cx);
        view
    }

    pub fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    pub fn profile(&self) -> &str {
        &self.profile
    }

    /// The shell's current folder.
    pub fn cwd(&self) -> Option<PathBuf> {
        vanitty_host::shell::process_cwd(self.session.as_ref()?.pid()?)
    }

    #[allow(clippy::unused_self)] // Stands in for the terminal builder's search.
    pub fn is_searching(&self) -> bool {
        false
    }

    /// Runs an `editor:*` action. False when it doesn't apply, so the key
    /// that ran it goes to the program instead.
    pub fn perform(
        &mut self,
        action: &Action,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        match action {
            Action::EditorPaste => {
                let text = cx.read_from_clipboard().and_then(|item| item.text());
                self.paste_text(&text.unwrap_or_default(), cx);
                true
            }
            _ => false,
        }
    }

    pub fn paste_text(&mut self, text: &str, _cx: &mut Context<Self>) {
        if let Some(session) = &self.session {
            session.write(text.as_bytes());
        }
    }

    /// Adds `delta_px` to the configured font size.
    pub fn set_zoom(&mut self, delta_px: f32, cx: &mut Context<Self>) {
        self.zoom = delta_px;
        cx.notify();
    }

    /// What to save so this pane can come back later.
    pub fn snapshot(&self) -> Pane {
        Pane {
            profile: self.profile.clone(),
            title: self.title.clone().unwrap_or_default(),
            cwd: self.cwd().map(|p| p.to_string_lossy().into_owned()),
            screen: None,
            dividers: None,
        }
    }

    fn spawn(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (tx, mut rx) = futures::channel::mpsc::unbounded();
        let (program, args) = match self.request.command.split_first() {
            Some((program, args)) => (Some(program.clone()), args.to_vec()),
            None if self.config.shell.is_empty() => (None, Vec::new()),
            None => (
                Some(self.config.shell.clone()),
                self.config.shell_args.clone(),
            ),
        };
        let options = SpawnOptions {
            program,
            args,
            cwd: self.request.cwd.clone().or_else(|| {
                (!self.config.working_directory.is_empty())
                    .then(|| self.config.working_directory.clone().into())
            }),
            env: [
                ("TERM", "xterm-256color"),
                ("COLORTERM", "truecolor"),
                ("TERM_PROGRAM", "Vanitty"),
            ]
            .into_iter()
            .map(|(k, v)| (k.to_owned(), v.to_owned()))
            .chain(self.config.env.clone())
            .collect(),
            scrollback: self.config.scrollback as usize,
        };
        let metrics = self.metrics(window);
        let initial = Size {
            cols: 80,
            rows: 24,
            cell_width: cell_px(metrics.cell.width),
            cell_height: cell_px(metrics.cell.height),
        };
        match Session::spawn(options, initial, move |event| {
            let _ = tx.unbounded_send(event);
        }) {
            Ok(session) => self.session = Some(session),
            Err(error) => {
                log::error!("failed to start shell: {error:#}");
                self.exited = true;
                cx.defer_in(window, |_, _, cx| {
                    cx.emit(TerminalEvent::Exited {
                        code: Some(127),
                        elapsed: Duration::ZERO,
                    });
                });
                return;
            }
        }
        cx.spawn(async move |this, cx| {
            while let Some(event) = rx.next().await {
                // Coalesce bursts of output into one repaint.
                let mut events = vec![event];
                while let Ok(more) = rx.try_recv() {
                    events.push(more);
                }
                let alive = this.update(cx, |this, cx| {
                    for event in events {
                        this.handle_event(event, cx);
                    }
                    cx.notify();
                });
                if alive.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    fn handle_event(&mut self, event: Event, cx: &mut Context<Self>) {
        match event {
            Event::Wakeup => cx.emit(TerminalEvent::Output),
            Event::Bell => cx.emit(TerminalEvent::Bell),
            Event::Title(title) => {
                self.title = Some(title);
                cx.emit(TerminalEvent::TitleChanged);
            }
            Event::ResetTitle => {
                self.title = None;
                cx.emit(TerminalEvent::TitleChanged);
            }
            Event::ClipboardStore(text) => {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
            }
            Event::Exit(_) if self.exited => {}
            Event::Exit(code) => {
                self.exited = true;
                cx.emit(TerminalEvent::Exited {
                    code,
                    elapsed: self.started.elapsed(),
                });
            }
        }
    }

    fn metrics(&self, window: &Window) -> Metrics {
        #[allow(clippy::cast_possible_truncation)]
        let font_size = px((self.config.font_size as f32 + self.zoom).max(5.));
        let text = window.text_system();
        let font_id = text.resolve_font(&self.font);
        let width = text
            .advance(font_id, font_size, 'm')
            .map_or(font_size * 0.6, |advance| advance.width);
        #[allow(clippy::cast_possible_truncation)]
        let letter = px(self.config.letter_spacing as f32);
        #[allow(clippy::cast_possible_truncation)]
        let height = (text.ascent(font_id, font_size) + text.descent(font_id, font_size).abs())
            * self.config.line_height as f32;
        Metrics {
            cell: size((width + letter).ceil(), height.ceil()),
            font_size,
        }
    }

    fn resize(&mut self, bounds: Bounds<Pixels>, metrics: Metrics) {
        let Some(session) = &mut self.session else {
            return;
        };
        let cols = (bounds.size.width / metrics.cell.width).floor().max(2.);
        let rows = (bounds.size.height / metrics.cell.height).floor().max(1.);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        session.resize(Size {
            cols: cols as u16,
            rows: rows as u16,
            cell_width: cell_px(metrics.cell.width),
            cell_height: cell_px(metrics.cell.height),
        });
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = &self.session else {
            return;
        };
        let stroke = &event.keystroke;
        let Some(key) = key_from_gpui(
            &stroke.key,
            stroke.key_char.as_deref(),
            stroke.modifiers.control,
        ) else {
            return;
        };
        if stroke.modifiers.platform {
            return;
        }
        let mods = Modifiers {
            ctrl: stroke.modifiers.control,
            alt: stroke.modifiers.alt
                && (cfg!(not(target_os = "macos")) || self.config.modifier_keys.alt_is_meta),
            shift: stroke.modifiers.shift,
        };
        let app_cursor = session.term().lock().mode().contains(TermMode::APP_CURSOR);
        if let Some(bytes) = encode_key(&key, mods, app_cursor) {
            session.scroll_to_bottom();
            session.write(bytes);
            cx.stop_propagation();
        }
    }

    fn on_scroll(&mut self, event: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = &self.session else {
            return;
        };
        let metrics = self.metrics(window);
        let delta = event.delta.pixel_delta(metrics.cell.height);
        #[allow(clippy::cast_possible_truncation)]
        let lines = (delta.y / metrics.cell.height).round() as i32;
        if lines != 0 {
            session.scroll(lines);
            cx.notify();
        }
    }
}

fn cell_px(value: Pixels) -> u16 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let px = f32::from(value).round().clamp(1., f32::from(u16::MAX)) as u16;
    px
}

/// Maps a GPUI key name to a terminal key. Returns `None` for bare modifiers.
fn key_from_gpui(key: &str, key_char: Option<&str>, ctrl: bool) -> Option<Key> {
    Some(match key {
        "enter" => Key::Enter,
        "backspace" => Key::Backspace,
        "tab" => Key::Tab,
        "escape" => Key::Escape,
        "up" => Key::Up,
        "down" => Key::Down,
        "left" => Key::Left,
        "right" => Key::Right,
        "home" => Key::Home,
        "end" => Key::End,
        "pageup" => Key::PageUp,
        "pagedown" => Key::PageDown,
        "insert" => Key::Insert,
        "delete" => Key::Delete,
        "space" => Key::Char(" ".into()),
        "shift" | "control" | "alt" | "platform" | "function" | "capslock" => return None,
        f if f.len() > 1 && f.starts_with('f') && f[1..].parse::<u8>().is_ok() => {
            Key::F(f[1..].parse().ok()?)
        }
        other => match key_char {
            Some(text) if !ctrl => Key::Char(text.to_owned()),
            _ => Key::Char(other.to_owned()),
        },
    })
}

impl Focusable for TerminalView {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// A snapshot of what to draw, taken under the terminal lock and painted without it.
struct Frame {
    rows: Vec<Row>,
    backgrounds: Vec<(Point<Pixels>, Pixels, Hsla)>,
    cursor: Option<(Point<Pixels>, Hsla, AnsiCursorShape)>,
}

struct Row {
    origin: Point<Pixels>,
    text: String,
    runs: Vec<TextRun>,
}

impl TerminalView {
    #[allow(clippy::too_many_lines)]
    fn frame(&self, origin: Point<Pixels>, metrics: Metrics, focused: bool) -> Option<Frame> {
        let session = self.session.as_ref()?;
        let term = session.term().lock();
        let content = term.renderable_content();
        let colors = content.colors;
        let offset = content.display_offset;
        let screen_lines = term.screen_lines();
        let columns = term.columns();
        let selection = content.selection;
        let cell = metrics.cell;
        let mut rows: Vec<Row> = (0..screen_lines)
            .map(|row| Row {
                #[allow(clippy::cast_precision_loss)]
                origin: point(origin.x, origin.y + cell.height * row as f32),
                text: String::with_capacity(columns),
                runs: Vec::new(),
            })
            .collect();
        let mut backgrounds = Vec::new();
        for indexed in content.display_iter {
            let cell_data = indexed.cell;
            if cell_data.flags.contains(Flags::WIDE_CHAR_SPACER) {
                continue;
            }
            #[allow(clippy::cast_sign_loss)]
            let row_index = (indexed.point.line.0 + offset as i32) as usize;
            let Some(row) = rows.get_mut(row_index) else {
                continue;
            };
            let mut fg = self.palette.resolve(cell_data.fg, colors);
            let mut bg = self.palette.resolve(cell_data.bg, colors);
            if cell_data.flags.contains(Flags::INVERSE) {
                std::mem::swap(&mut fg, &mut bg);
            }
            if cell_data.flags.contains(Flags::DIM) {
                fg = dim(fg);
            }
            let selected = selection.is_some_and(|range| range.contains(indexed.point));
            #[allow(clippy::cast_precision_loss)]
            let x = origin.x + cell.width * indexed.point.column.0 as f32;
            let width = if cell_data.flags.contains(Flags::WIDE_CHAR) {
                cell.width * 2.
            } else {
                cell.width
            };
            if selected {
                backgrounds.push((point(x, row.origin.y), width, self.palette.selection));
            } else if bg != self.palette.background {
                backgrounds.push((point(x, row.origin.y), width, bg));
            }
            let ch = if cell_data.flags.contains(Flags::HIDDEN) || cell_data.c == '\0' {
                ' '
            } else {
                cell_data.c
            };
            let start = row.text.len();
            row.text.push(ch);
            if let Some(zerowidth) = cell_data.zerowidth() {
                row.text.extend(zerowidth);
            }
            let len = row.text.len() - start;
            let bold = cell_data.flags.contains(Flags::BOLD);
            let italic = cell_data.flags.contains(Flags::ITALIC);
            let underline =
                cell_data
                    .flags
                    .intersects(Flags::ALL_UNDERLINES)
                    .then(|| gpui::UnderlineStyle {
                        thickness: px(1.),
                        color: Some(fg),
                        wavy: cell_data.flags.contains(Flags::UNDERCURL),
                    });
            let strikethrough =
                cell_data
                    .flags
                    .contains(Flags::STRIKEOUT)
                    .then(|| gpui::StrikethroughStyle {
                        thickness: px(1.),
                        color: Some(fg),
                    });
            let mut run_font = if bold {
                self.font_bold.clone()
            } else {
                self.font.clone()
            };
            if italic {
                run_font.style = FontStyle::Italic;
            }
            match row.runs.last_mut() {
                Some(last)
                    if last.color == fg
                        && last.font == run_font
                        && last.underline == underline
                        && last.strikethrough == strikethrough =>
                {
                    last.len += len;
                }
                _ => row.runs.push(TextRun {
                    len,
                    font: run_font,
                    color: fg,
                    background_color: None,
                    underline,
                    strikethrough,
                }),
            }
        }
        let cursor = (offset == 0 && content.cursor.shape != AnsiCursorShape::Hidden).then(|| {
            let point_ = content.cursor.point;
            #[allow(clippy::cast_precision_loss, clippy::cast_sign_loss)]
            let at = point(
                origin.x + cell.width * point_.column.0 as f32,
                origin.y + cell.height * point_.line.0.max(0) as f32,
            );
            let shape = if focused {
                match (content.cursor.shape, self.config.cursor_shape) {
                    (AnsiCursorShape::Block, CursorShape::Beam) => AnsiCursorShape::Beam,
                    (AnsiCursorShape::Block, CursorShape::Underline) => AnsiCursorShape::Underline,
                    (shape, _) => shape,
                }
            } else {
                AnsiCursorShape::HollowBlock
            };
            (at, self.palette.cursor, shape)
        });
        drop(term);
        Some(Frame {
            rows,
            backgrounds,
            cursor,
        })
    }
}

impl Render for TerminalView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let metrics = self.metrics(window);
        let view = cx.entity();
        let padding = self.config.padding;
        #[allow(clippy::cast_possible_truncation)]
        let (pad_top, pad_right, pad_bottom, pad_left) = (
            px(padding.top as f32),
            px(padding.right as f32),
            px(padding.bottom as f32),
            px(padding.left as f32),
        );
        let focused = self.focus.is_focused(window);
        div()
            .id("terminal")
            .track_focus(&self.focus)
            .key_context("Terminal")
            .on_key_down(cx.listener(Self::on_key_down))
            .on_scroll(cx.listener(Self::on_scroll))
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(|this, _, window, cx| window.focus(&this.focus, cx)),
            )
            .on_mouse_down(
                gpui::MouseButton::Right,
                cx.listener(|_, event: &gpui::MouseDownEvent, _, cx| {
                    cx.emit(TerminalEvent::ContextMenu(event.position));
                }),
            )
            .size_full()
            .pt(pad_top)
            .pr(pad_right)
            .pb(pad_bottom)
            .pl(pad_left)
            .child(
                canvas(
                    move |bounds, _window, cx| {
                        view.update(cx, |this, _| {
                            this.resize(bounds, metrics);
                            this.frame(bounds.origin, metrics, focused)
                        })
                    },
                    move |_bounds, frame, window, cx| {
                        let Some(frame) = frame else {
                            return;
                        };
                        paint_frame(&frame, metrics, window, cx);
                    },
                )
                .size_full(),
            )
    }
}

fn paint_frame(frame: &Frame, metrics: Metrics, window: &mut Window, cx: &mut App) {
    let cell = metrics.cell;
    for (at, width, color) in &frame.backgrounds {
        window.paint_quad(fill(Bounds::new(*at, size(*width, cell.height)), *color));
    }
    if let Some((at, color, shape)) = frame.cursor {
        let cursor_bounds = match shape {
            AnsiCursorShape::Beam => Bounds::new(at, size(px(2.), cell.height)),
            AnsiCursorShape::Underline => Bounds::new(
                point(at.x, at.y + cell.height - px(2.)),
                size(cell.width, px(2.)),
            ),
            _ => Bounds::new(at, cell),
        };
        if shape == AnsiCursorShape::HollowBlock {
            window.paint_quad(gpui::outline(
                cursor_bounds,
                color,
                gpui::BorderStyle::Solid,
            ));
        } else {
            window.paint_quad(fill(cursor_bounds, color));
        }
    }
    let text = window.text_system().clone();
    for row in &frame.rows {
        if row.text.trim_end().is_empty() {
            continue;
        }
        let shaped = text.shape_line(
            SharedString::from(row.text.clone()),
            metrics.font_size,
            &row.runs,
            Some(cell.width),
        );
        let _ = shaped.paint(
            row.origin,
            cell.height,
            gpui::TextAlign::Left,
            None,
            window,
            cx,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_gpui_keys() {
        assert_eq!(key_from_gpui("enter", None, false), Some(Key::Enter));
        assert_eq!(key_from_gpui("f5", None, false), Some(Key::F(5)));
        assert_eq!(
            key_from_gpui("a", Some("A"), false),
            Some(Key::Char("A".into()))
        );
        assert_eq!(key_from_gpui("c", None, true), Some(Key::Char("c".into())));
        assert_eq!(key_from_gpui("shift", None, false), None);
    }
}
