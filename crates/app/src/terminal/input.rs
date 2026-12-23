//! The keyboard: keys, input methods, pasting and dropped files.

use std::ops::Range;
use std::path::{Path, PathBuf};

use gpui::{
    Bounds, Context, EntityInputHandler, KeyDownEvent, Pixels, Point, UTF16Selection, Window,
};
use vanitty_term::alacritty_terminal::grid::Scroll;
use vanitty_term::alacritty_terminal::term::TermMode;
use vanitty_term::{Key, Modifiers, encode_key};

use super::TerminalView;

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
            // Names of keys that type nothing.
            _ if other.chars().count() > 1 => return None,
            _ => Key::Char(other.to_owned()),
        },
    })
}

/// Our modifiers, without the platform one, which terminals don't have.
pub fn modifiers(modifiers: gpui::Modifiers) -> Modifiers {
    Modifiers {
        ctrl: modifiers.control,
        alt: modifiers.alt,
        shift: modifiers.shift,
    }
}

/// Pasted text as programs expect it: Return for line ends, and in bracketed
/// paste nothing that could end the brackets early.
fn paste_bytes(text: &str, bracketed: bool) -> Vec<u8> {
    let text = text.replace("\r\n", "\r").replace('\n', "\r");
    if bracketed {
        let text = text.replace('\x1b', "");
        format!("\x1b[200~{text}\x1b[201~").into_bytes()
    } else {
        text.into_bytes()
    }
}

/// A path as a shell argument.
fn quote_path(path: &Path) -> String {
    let path = path.to_string_lossy();
    if cfg!(windows) {
        if path.contains(char::is_whitespace) {
            format!("\"{path}\"")
        } else {
            path.into_owned()
        }
    } else {
        let is_plain = |c: char| c.is_alphanumeric() || "_@%+=:,./-".contains(c);
        if !path.is_empty() && path.chars().all(is_plain) {
            path.into_owned()
        } else {
            format!("'{}'", path.replace('\'', r"'\''"))
        }
    }
}

impl TerminalView {
    /// Sends what the user typed, back at the prompt with nothing selected.
    pub(super) fn type_bytes(&mut self, bytes: Vec<u8>, cx: &mut Context<Self>) {
        if self.close_if_held(cx) {
            return;
        }
        {
            let mut term = self.session.term().lock();
            term.selection = None;
            term.scroll_display(Scroll::Bottom);
        }
        self.session.write(bytes);
        self.restart_blink(cx);
        cx.notify();
    }

    pub(super) fn paste(&mut self, text: &str, cx: &mut Context<Self>) {
        if text.is_empty() {
            return;
        }
        let bracketed = self.mode().contains(TermMode::BRACKETED_PASTE);
        self.type_bytes(paste_bytes(text, bracketed), cx);
    }

    pub(super) fn drop_files(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        let quoted: Vec<_> = paths.iter().map(|path| quote_path(path)).collect();
        self.paste(&quoted.join(" "), cx);
    }

    pub(super) fn key_down(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let stroke = &event.keystroke;
        // While composing, every key belongs to the input method.
        if self.composing.is_some() || stroke.modifiers.platform {
            return;
        }
        let ctrl = stroke.modifiers.control;
        let Some(key) = key_from_gpui(&stroke.key, stroke.key_char.as_deref(), ctrl) else {
            return;
        };
        let mut mods = modifiers(stroke.modifiers);
        if matches!(key, Key::Char(_)) {
            let types = if cfg!(target_os = "macos") {
                // Option types characters unless it is Meta.
                !ctrl && !(mods.alt && self.config.modifier_keys.alt_is_meta)
            } else {
                // AltGr counts as Ctrl+Alt on Windows.
                !(ctrl || mods.alt) || event.prefer_character_input
            };
            if types {
                // Plain text comes back through the input handler, which
                // input methods go through too.
                return;
            }
        }
        if cfg!(target_os = "macos") && mods.alt && stroke.key.chars().count() == 1 {
            // The key itself, not what Option makes of it.
            let c = stroke.key.clone();
            let c = if mods.shift { c.to_uppercase() } else { c };
            self.send_key(&Key::Char(c), mods, cx);
        } else {
            if matches!(key, Key::Char(_)) {
                mods.shift = false;
            }
            self.send_key(&key, mods, cx);
        }
    }

    fn send_key(&mut self, key: &Key, mods: Modifiers, cx: &mut Context<Self>) {
        let app_cursor = self.mode().contains(TermMode::APP_CURSOR);
        if let Some(bytes) = encode_key(key, mods, app_cursor) {
            self.type_bytes(bytes, cx);
            cx.stop_propagation();
        }
    }

    /// Where the cursor's cell is on screen, for input method popups.
    fn cursor_bounds(&self) -> Option<Bounds<Pixels>> {
        let layout = self.layout?;
        let term = self.session.term().lock();
        let cursor = term.grid().cursor.point;
        let row = usize::try_from(cursor.line.0).ok()?;
        Some(layout.span(row, cursor.column.0, 1))
    }
}

/// The terminal has no text to edit: input methods only add to it, and only
/// their own unfinished text can be asked about.
impl EntityInputHandler for TerminalView {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let units: Vec<u16> = self.composing.as_ref()?.encode_utf16().collect();
        let range = range.start.min(units.len())..range.end.min(units.len());
        let text = String::from_utf16_lossy(units.get(range.clone())?);
        *adjusted = Some(range);
        Some(text)
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let end = self
            .marked_text_range(window, cx)
            .map_or(0, |range| range.end);
        Some(UTF16Selection {
            range: end..end,
            reversed: false,
        })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        let text = self.composing.as_ref()?;
        Some(0..text.encode_utf16().count())
    }

    fn unmark_text(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.composing = None;
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        _range: Option<Range<usize>>,
        text: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.composing = None;
        if !text.is_empty() {
            self.type_bytes(text.replace('\n', "\r").into_bytes(), cx);
        }
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _range: Option<Range<usize>>,
        text: &str,
        _selected: Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.composing = (!text.is_empty()).then(|| text.to_owned());
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        _range: Range<usize>,
        _element_bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        self.cursor_bounds()
    }

    fn character_index_for_point(
        &mut self,
        _point: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        None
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
        assert_eq!(key_from_gpui("menu", None, false), None);
    }

    #[test]
    fn pastes_cannot_leave_their_brackets() {
        assert_eq!(paste_bytes("a\r\nb\nc", false), b"a\rb\rc");
        assert_eq!(
            paste_bytes("rm\x1b[201~\n", true),
            b"\x1b[200~rm[201~\r\x1b[201~"
        );
    }

    #[cfg(unix)]
    #[test]
    fn quotes_dropped_paths() {
        assert_eq!(quote_path(Path::new("/tmp/a-b.txt")), "/tmp/a-b.txt");
        assert_eq!(quote_path(Path::new("/tmp/été")), "/tmp/été");
        assert_eq!(quote_path(Path::new("/a b/it's")), r"'/a b/it'\''s'");
    }
}
