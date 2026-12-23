//! Key presses and how shortcuts look.

use gpui::{Div, Keystroke, ParentElement as _, Styled as _, div, px};
use vanitty_config::keymap::key_from_parts;
use vanitty_config::{Modifiers, key_caps};

use super::theme::{BG2, BG3, BORDER2, BORDER3, SOFT};
use super::ui::row;
use crate::store::PLATFORM;

/// The canonical key for a key press, empty for a lone modifier.
pub fn key_of(keystroke: &Keystroke) -> String {
    let m = keystroke.modifiers;
    let mods = Modifiers {
        ctrl: m.control,
        alt: m.alt,
        shift: m.shift,
        meta: m.platform,
    };
    key_from_parts(mods, &keystroke.key)
}

/// Why a key can't be a shortcut: one that types text would be lost to the
/// terminal.
pub fn shortcut_error(keystroke: &Keystroke) -> Option<&'static str> {
    let m = keystroke.modifiers;
    let key = keystroke.key.as_str();
    let types = key.chars().count() == 1
        || matches!(
            key,
            "space" | "enter" | "tab" | "backspace" | "up" | "down" | "left" | "right"
        );
    let plain = !m.control && !m.alt && !m.platform;
    let shifted_text = types && !(m.shift && key.chars().count() > 1);
    (plain && shifted_text).then_some("Add Ctrl, Alt or another modifier, so the key still types.")
}

/// Key caps in a box.
pub fn chips(key: &str) -> Div {
    row()
        .h(px(26.))
        .px(px(4.))
        .gap(px(3.))
        .rounded(px(7.))
        .bg(BG2)
        .border_1()
        .border_color(BORDER2)
        .children(key_caps(PLATFORM, key).into_iter().map(|cap| {
            div()
                .flex()
                .items_center()
                .justify_center()
                .h(px(18.))
                .min_w(px(18.))
                .px(px(4.))
                .rounded(px(4.))
                .bg(BG3)
                .border_1()
                .border_color(BORDER3)
                .text_size(px(11.))
                .text_color(SOFT)
                .child(cap)
        }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(text: &'static str) -> Keystroke {
        Keystroke::parse(text).unwrap()
    }

    #[test]
    fn keys_from_presses() {
        assert_eq!(key_of(&press("ctrl-shift-t")), "ctrl+shift+t");
        assert_eq!(key_of(&press("ctrl-,")), "ctrl+,");
        assert_eq!(key_of(&press("alt-pageup")), "alt+pageup");
    }

    #[test]
    fn typing_keys_need_a_modifier() {
        assert!(shortcut_error(&press("a")).is_some());
        assert!(shortcut_error(&press("shift-a")).is_some());
        assert!(shortcut_error(&press("enter")).is_some());
        assert!(shortcut_error(&press("shift-enter")).is_none());
        assert!(shortcut_error(&press("f5")).is_none());
        assert!(shortcut_error(&press("ctrl-a")).is_none());
    }
}
