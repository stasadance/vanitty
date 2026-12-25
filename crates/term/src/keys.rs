//! Turns key presses into the bytes a terminal program expects: xterm's, or
//! those of the kitty keyboard protocol for programs that turn it on.
//! <https://sw.kovidgoyal.net/kitty/keyboard-protocol/>

use alacritty_terminal::term::TermMode;
use alacritty_terminal::vte::ansi::KeyboardModes;

/// The parts of the kitty keyboard protocol that work here. Programs that ask
/// are told that the rest is off.
const KITTY: KeyboardModes = KeyboardModes::DISAMBIGUATE_ESC_CODES;

/// A key, independent of any UI toolkit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Key {
    /// Text produced by the key, already including shift/layout effects.
    Char(String),
    Enter,
    Backspace,
    Tab,
    Escape,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
    Insert,
    Delete,
    F(u8),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub struct Modifiers {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

impl Modifiers {
    /// xterm's modifier parameter (1 + shift + 2·alt + 4·ctrl), or `None` when unmodified.
    fn param(self) -> Option<u8> {
        let value = u8::from(self.shift) + 2 * u8::from(self.alt) + 4 * u8::from(self.ctrl);
        (value > 0).then_some(value + 1)
    }
}

/// `reply` without the keyboard modes that don't work here, if it's the answer
/// to a program asking which are on.
pub(crate) fn keyboard_modes_reply(reply: &str) -> Option<String> {
    let modes = reply.strip_prefix("\x1b[?")?.strip_suffix('u')?;
    let modes = KeyboardModes::from_bits_truncate(modes.parse().ok()?) & KITTY;
    Some(format!("\x1b[?{}u", modes.bits()))
}

/// Encodes a key press for a program that set the terminal to `term_mode`.
pub fn encode_key(key: &Key, mods: Modifiers, term_mode: TermMode) -> Option<Vec<u8>> {
    if term_mode.contains(TermMode::DISAMBIGUATE_ESC_CODES)
        && let Some(bytes) = encode_kitty(key, mods)
    {
        return Some(bytes);
    }
    let app_cursor = term_mode.contains(TermMode::APP_CURSOR);
    let csi = |final_byte: char, param: Option<u8>| match param {
        Some(m) => format!("\x1b[1;{m}{final_byte}").into_bytes(),
        None if app_cursor => format!("\x1bO{final_byte}").into_bytes(),
        None => format!("\x1b[{final_byte}").into_bytes(),
    };
    let tilde = |code: u8, param: Option<u8>| match param {
        Some(m) => format!("\x1b[{code};{m}~").into_bytes(),
        None => format!("\x1b[{code}~").into_bytes(),
    };
    let param = mods.param();
    let bytes = match key {
        Key::Char(text) => return encode_text(text, mods),
        Key::Enter => alt_prefixed(b"\r", mods.alt),
        Key::Tab if mods.shift => b"\x1b[Z".to_vec(),
        Key::Tab => b"\t".to_vec(),
        Key::Escape => b"\x1b".to_vec(),
        Key::Backspace if mods.ctrl => alt_prefixed(b"\x08", mods.alt),
        Key::Backspace => alt_prefixed(b"\x7f", mods.alt),
        Key::Up => csi('A', param),
        Key::Down => csi('B', param),
        Key::Right => csi('C', param),
        Key::Left => csi('D', param),
        Key::Home => csi('H', param),
        Key::End => csi('F', param),
        Key::Insert => tilde(2, param),
        Key::Delete => tilde(3, param),
        Key::PageUp => tilde(5, param),
        Key::PageDown => tilde(6, param),
        Key::F(n @ 1..=4) => {
            let final_byte = char::from(b'P' + n - 1);
            match param {
                Some(m) => format!("\x1b[1;{m}{final_byte}").into_bytes(),
                None => format!("\x1bO{final_byte}").into_bytes(),
            }
        }
        Key::F(n) => {
            let code = match n {
                5 => 15,
                6 => 17,
                7 => 18,
                8 => 19,
                9 => 20,
                10 => 21,
                11 => 23,
                12 => 24,
                _ => return None,
            };
            tilde(code, param)
        }
    };
    Some(bytes)
}

/// Keys that xterm sends as the bytes of another key, or not at all. `None`
/// for those that stay as they are.
fn encode_kitty(key: &Key, mods: Modifiers) -> Option<Vec<u8>> {
    let param = mods.param();
    let code = match key {
        Key::Escape => 27,
        // Unmodified, these work in a shell even after a program crashed
        // without turning the protocol off.
        Key::Enter if param.is_some() => 13,
        Key::Tab if param.is_some() => 9,
        Key::Backspace if param.is_some() => 127,
        Key::Char(text) if mods.ctrl || mods.alt => {
            // The key without Shift, which is in the modifiers.
            let mut chars = text.chars().flat_map(char::to_lowercase);
            let (Some(c), None) = (chars.next(), chars.next()) else {
                return None;
            };
            u32::from(c)
        }
        // With modifiers xterm's F3 looks like a cursor position report.
        Key::F(3) => {
            let param = param.map_or_default(|m| format!(";{m}"));
            return Some(format!("\x1b[13{param}~").into_bytes());
        }
        Key::F(n @ 13..=35) => 57376 + u32::from(n - 13),
        _ => return None,
    };
    let param = param.map_or_default(|m| format!(";{m}"));
    Some(format!("\x1b[{code}{param}u").into_bytes())
}

fn alt_prefixed(bytes: &[u8], alt: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len() + 1);
    if alt {
        out.push(0x1b);
    }
    out.extend_from_slice(bytes);
    out
}

fn encode_text(text: &str, mods: Modifiers) -> Option<Vec<u8>> {
    if text.is_empty() {
        return None;
    }
    if mods.ctrl {
        let mut chars = text.chars();
        let (Some(c), None) = (chars.next(), chars.next()) else {
            return Some(alt_prefixed(text.as_bytes(), mods.alt));
        };
        let byte = match c.to_ascii_lowercase() {
            c @ 'a'..='z' => c as u8 - b'a' + 1,
            '@' | ' ' | '2' => 0,
            '[' | '3' => 0x1b,
            '\\' | '4' => 0x1c,
            ']' | '5' => 0x1d,
            '^' | '6' => 0x1e,
            '_' | '-' | '7' => 0x1f,
            '?' | '8' => 0x7f,
            _ => return Some(alt_prefixed(text.as_bytes(), mods.alt)),
        };
        return Some(alt_prefixed(&[byte], mods.alt));
    }
    Some(alt_prefixed(text.as_bytes(), mods.alt))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn enc(key: &Key, mods: Modifiers) -> Vec<u8> {
        encode_key(key, mods, TermMode::empty()).unwrap()
    }

    #[test]
    fn plain_and_control_characters() {
        assert_eq!(enc(&Key::Char("a".into()), Modifiers::default()), b"a");
        let ctrl = Modifiers {
            ctrl: true,
            ..Default::default()
        };
        assert_eq!(enc(&Key::Char("c".into()), ctrl), [3]);
        assert_eq!(enc(&Key::Char("[".into()), ctrl), [0x1b]);
        let alt = Modifiers {
            alt: true,
            ..Default::default()
        };
        assert_eq!(enc(&Key::Char("b".into()), alt), b"\x1bb");
    }

    #[test]
    fn cursor_keys_follow_mode_and_modifiers() {
        assert_eq!(enc(&Key::Up, Modifiers::default()), b"\x1b[A");
        assert_eq!(
            encode_key(&Key::Up, Modifiers::default(), TermMode::APP_CURSOR).unwrap(),
            b"\x1bOA"
        );
        let ctrl = Modifiers {
            ctrl: true,
            ..Default::default()
        };
        assert_eq!(enc(&Key::Right, ctrl), b"\x1b[1;5C");
        assert_eq!(enc(&Key::Delete, Modifiers::default()), b"\x1b[3~");
        assert_eq!(enc(&Key::F(1), Modifiers::default()), b"\x1bOP");
        assert_eq!(enc(&Key::F(5), Modifiers::default()), b"\x1b[15~");
        let shift = Modifiers {
            shift: true,
            ..Default::default()
        };
        assert_eq!(enc(&Key::Tab, shift), b"\x1b[Z");
    }

    #[test]
    fn kitty_protocol_tells_keys_apart() {
        let none = Modifiers::default();
        let shift = Modifiers {
            shift: true,
            ..none
        };
        let ctrl = Modifiers { ctrl: true, ..none };
        let alt_shift = Modifiers { alt: true, ..shift };
        let a = || Key::Char("a".into());
        for (key, mods, expected) in [
            (Key::Enter, none, "\r"),
            (Key::Enter, shift, "\x1b[13;2u"),
            (Key::Enter, ctrl, "\x1b[13;5u"),
            (Key::Tab, none, "\t"),
            (Key::Tab, shift, "\x1b[9;2u"),
            (Key::Backspace, none, "\x7f"),
            (Key::Backspace, ctrl, "\x1b[127;5u"),
            (Key::Escape, none, "\x1b[27u"),
            (a(), none, "a"),
            (a(), ctrl, "\x1b[97;5u"),
            (Key::Char("A".into()), alt_shift, "\x1b[97;4u"),
            (Key::Char(" ".into()), ctrl, "\x1b[32;5u"),
            (Key::Up, none, "\x1b[A"),
            (Key::Up, shift, "\x1b[1;2A"),
            (Key::F(3), none, "\x1b[13~"),
            (Key::F(3), shift, "\x1b[13;2~"),
            (Key::F(13), none, "\x1b[57376u"),
        ] {
            let sent = encode_key(&key, mods, TermMode::DISAMBIGUATE_ESC_CODES).unwrap();
            assert_eq!(sent, expected.as_bytes(), "{key:?} {mods:?}");
        }
        assert_eq!(enc(&Key::Enter, shift), b"\r");
    }

    #[test]
    fn programs_hear_only_of_modes_that_work() {
        assert_eq!(keyboard_modes_reply("\x1b[?0u").unwrap(), "\x1b[?0u");
        assert_eq!(keyboard_modes_reply("\x1b[?31u").unwrap(), "\x1b[?1u");
        assert_eq!(keyboard_modes_reply("\x1b[?6c"), None);
    }
}
