//! Turns GPUI key presses into the key names keybindings use.

use gpui::{Keystroke, OperatingSystem};
use vanitty_config::keymap::{Modifiers, key_from_parts, normalize_key};
use vanitty_config::{Command, Keymap};

fn modifiers(stroke: &Keystroke) -> Modifiers {
    Modifiers {
        ctrl: stroke.modifiers.control,
        alt: stroke.modifiers.alt,
        shift: stroke.modifiers.shift,
        meta: stroke.modifiers.platform,
    }
}

/// The canonical name of a key press, such as `"ctrl+shift+["`, which GPUI
/// reports as Ctrl+{ with no Shift; `""` for a lone modifier.
pub fn canonical_key(stroke: &Keystroke) -> String {
    if stroke.is_modifier_key() {
        return String::new();
    }
    key_from_parts(modifiers(stroke), &stroke.key)
}

/// What a key press runs. Ctrl++ also zooms in where Ctrl+= does.
pub fn command_for<'a>(keymap: &'a Keymap, stroke: &Keystroke) -> Option<&'a Command> {
    keymap.get(&canonical_key(stroke)).or_else(|| {
        let is_plus = stroke.key == "+" && !stroke.modifiers.shift;
        let equals = || keymap.get(&key_from_parts(modifiers(stroke), "="));
        is_plus.then(equals).flatten()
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
        assert_eq!(run("ctrl-shift-up").as_deref(), Some("pane:focusUp"));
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
