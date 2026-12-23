//! Turns key presses into the bytes a terminal program expects (xterm conventions).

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

/// Encodes a key press. `app_cursor` is DECCKM (application cursor keys) from the terminal mode.
pub fn encode_key(key: &Key, mods: Modifiers, app_cursor: bool) -> Option<Vec<u8>> {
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
        encode_key(key, mods, false).unwrap()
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
            encode_key(&Key::Up, Modifiers::default(), true).unwrap(),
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
}
