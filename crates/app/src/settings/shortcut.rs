//! Key presses and how shortcuts look.

use gpui::{Div, Keystroke, ParentElement as _, Styled as _, div};
use vanitty_config::key_caps;

use super::theme::{BG2, BG3, BORDER2, BORDER3, SOFT};
use super::ui::row;
use crate::store::PLATFORM;
use crate::ui::dp;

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

/// A shortcut in a sentence, such as "Ctrl + T".
pub fn key_text(key: &str) -> String {
    key_caps(PLATFORM, key).join(" + ")
}

/// Key caps in a box.
pub fn chips(key: &str) -> Div {
    row()
        .h(dp(26.))
        .px(dp(4.))
        .gap(dp(3.))
        .rounded(dp(7.))
        .bg(BG2)
        .border_1()
        .border_color(BORDER2)
        .children(key_caps(PLATFORM, key).into_iter().map(|cap| {
            div()
                .flex()
                .items_center()
                .justify_center()
                .h(dp(18.))
                .min_w(dp(18.))
                .px(dp(4.))
                .rounded(dp(4.))
                .bg(BG3)
                .border_1()
                .border_color(BORDER3)
                .text_size(dp(11.))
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
    fn typing_keys_need_a_modifier() {
        assert!(shortcut_error(&press("a")).is_some());
        assert!(shortcut_error(&press("shift-a")).is_some());
        assert!(shortcut_error(&press("enter")).is_some());
        assert!(shortcut_error(&press("shift-enter")).is_none());
        assert!(shortcut_error(&press("f5")).is_none());
        assert!(shortcut_error(&press("ctrl-a")).is_none());
    }
}
