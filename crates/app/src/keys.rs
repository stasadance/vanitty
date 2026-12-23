//! Turns GPUI key presses into the key names keybindings use.

use gpui::{Keystroke, OperatingSystem};
use vanitty_config::keymap::{Modifiers, key_from_parts, normalize_key};
use vanitty_config::{Command, Keymap};

/// Symbols typed with Shift on a US keyboard, and the key they are on.
/// GPUI reports Ctrl+Shift+[ as Ctrl+{ with no Shift.
const SHIFTED: &[(&str, &str)] = &[
    ("~", "`"),
    ("!", "1"),
    ("@", "2"),
    ("#", "3"),
    ("$", "4"),
    ("%", "5"),
    ("^", "6"),
    ("&", "7"),
    ("*", "8"),
    ("(", "9"),
    (")", "0"),
    ("_", "-"),
    ("+", "="),
    ("{", "["),
    ("}", "]"),
    ("|", "\\"),
    (":", ";"),
    ("\"", "'"),
    ("<", ","),
    (">", "."),
    ("?", "/"),
];

fn modifiers(stroke: &Keystroke) -> Modifiers {
    Modifiers {
        ctrl: stroke.modifiers.control,
        alt: stroke.modifiers.alt,
        shift: stroke.modifiers.shift,
        meta: stroke.modifiers.platform,
    }
}

/// The canonical name of a key press, such as `"ctrl+shift+["`; `""` for a
/// lone modifier.
pub fn canonical_key(stroke: &Keystroke) -> String {
    if stroke.is_modifier_key() {
        return String::new();
    }
    let mut mods = modifiers(stroke);
    let base = SHIFTED.iter().find(|(symbol, _)| *symbol == stroke.key);
    let key = base.map_or(stroke.key.as_str(), |(_, key)| {
        mods.shift = true;
        key
    });
    key_from_parts(mods, key)
}

/// What a key press runs. A binding on a shifted symbol itself also counts,
/// so Ctrl++ zooms in like Ctrl+=.
pub fn command_for<'a>(keymap: &'a Keymap, stroke: &Keystroke) -> Option<&'a Command> {
    let key = canonical_key(stroke);
    keymap.get(&key).or_else(|| {
        if stroke.modifiers.shift || !SHIFTED.iter().any(|(symbol, _)| *symbol == stroke.key) {
            return None;
        }
        let symbol = if stroke.key == "+" { "=" } else { &stroke.key };
        keymap.get(&key_from_parts(modifiers(stroke), symbol))
    })
}

/// A canonical key as GPUI writes it: `"ctrl+shift+["` is `"ctrl-shift-["`.
/// None when GPUI has no such key.
pub fn gpui_key(key: &str) -> Option<String> {
    let key = normalize_key(key);
    let main = key.rsplit('+').next().filter(|k| !k.is_empty())?;
    let mut out: Vec<&str> = key[..key.len() - main.len()]
        .split('+')
        .filter(|m| !m.is_empty())
        .map(|m| if m == "meta" { "cmd" } else { m })
        .collect();
    out.push(match main {
        "esc" => "escape",
        " " => "space",
        other => other,
    });
    let out = out.join("-");
    // The system only matters for `secondary`, which this never writes.
    let valid = Keystroke::parse_with_os(&out, OperatingSystem::Linux).is_ok();
    valid.then_some(out)
}

#[cfg(test)]
mod tests {
    use vanitty_config::Platform;

    use super::*;

    fn stroke(source: &str) -> Keystroke {
        Keystroke::parse_with_os(source, OperatingSystem::Linux).unwrap()
    }

    #[test]
    fn names_key_presses() {
        for (pressed, expected) in [
            ("ctrl-shift-t", "ctrl+shift+t"),
            ("ctrl-{", "ctrl+shift+["),
            ("ctrl-shift-[", "ctrl+shift+["),
            ("escape", "esc"),
            ("ctrl-delete", "ctrl+delete"),
            ("cmd-,", "meta+,"),
            ("ctrl--", "ctrl+-"),
            ("ctrl-space", "ctrl+ "),
            ("f11", "f11"),
        ] {
            assert_eq!(canonical_key(&stroke(pressed)), expected, "{pressed}");
        }
        assert_eq!(canonical_key(&stroke("shift")), "");
    }

    #[test]
    fn finds_commands() {
        let keymap = Keymap::defaults(Platform::Linux);
        let run =
            |pressed: &str| command_for(&keymap, &stroke(pressed)).map(|c| c.id().into_owned());
        assert_eq!(run("ctrl-}").as_deref(), Some("tab:next"));
        assert_eq!(run("ctrl-+").as_deref(), Some("zoom:in"));
        assert_eq!(run("ctrl-=").as_deref(), Some("zoom:in"));
        assert_eq!(run("ctrl-pageup").as_deref(), Some("pane:next"));
        assert_eq!(run("a"), None);
        assert_eq!(run("+"), None);
    }

    #[test]
    fn writes_gpui_keys() {
        assert_eq!(gpui_key("command+shift+[").as_deref(), Some("shift-cmd-["));
        assert_eq!(gpui_key("esc").as_deref(), Some("escape"));
        assert_eq!(gpui_key("ctrl+-").as_deref(), Some("ctrl--"));
        assert_eq!(gpui_key(""), None);
    }

    #[test]
    fn every_default_key_round_trips() {
        for platform in [Platform::Linux, Platform::Macos, Platform::Windows] {
            for (key, _) in Keymap::defaults(platform).iter() {
                let gpui = gpui_key(key).unwrap_or_else(|| panic!("{key} has no GPUI name"));
                assert_eq!(canonical_key(&stroke(&gpui)), key);
            }
        }
    }
}
