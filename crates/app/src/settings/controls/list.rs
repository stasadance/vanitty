use std::rc::Rc;

use gpui::{
    AnyElement, App, InteractiveElement as _, IntoElement as _, KeyDownEvent, ParentElement as _,
    SharedString, Styled as _, Window, div, prelude::FluentBuilder as _,
};
use serde_json::Value;

use super::text::{TextOptions, text_input};
use crate::settings::binding::Binding;
use crate::settings::theme::{BG3, BORDER2, BORDER3, FOCUS, MUTED};
use crate::settings::ui::{IconName, icon, mono, pressable, row};
use crate::ui::dp;

pub fn string_list(binding: &Binding, window: &mut Window, cx: &mut App) -> AnyElement {
    let items = match binding.value(cx) {
        Value::Array(items) => items
            .iter()
            .filter_map(|i| i.as_str().map(str::to_owned))
            .collect(),
        _ => Vec::new(),
    };
    let write = binding.clone();
    chips(
        &binding.id("list"),
        &items,
        "+ add",
        move |items, cx| {
            write.set(items, cx);
        },
        window,
        cx,
    )
}

/// Texts as removable chips, then a field that adds one on Enter.
/// Backspace in the empty field removes the last.
pub fn chips(
    id: &SharedString,
    items: &[String],
    placeholder: &'static str,
    write: impl Fn(Vec<String>, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let write = Rc::new(write);
    // The field outlives this render, so it asks for the current items.
    let current = window.use_keyed_state(SharedString::from(format!("{id}:items")), cx, |_, _| {
        Vec::new()
    });
    if current.read(cx) != items {
        current.update(cx, |current, _| items.clone_into(current));
    }
    let add = {
        let (current, write) = (current.clone(), write.clone());
        text_input(
            SharedString::from(format!("{id}:add")),
            TextOptions {
                placeholder: placeholder.into(),
                label: placeholder.into(),
                clear: true,
                ..TextOptions::default()
            },
            |_| SharedString::default(),
            move |text, cx| {
                let text = text.trim();
                if !text.is_empty() {
                    let mut items = current.read(cx).clone();
                    items.push(text.to_owned());
                    write(items, cx);
                }
                true
            },
            window,
            cx,
        )
    };
    let focused = add.read(cx).is_focused(window, cx);
    let backspace = {
        let (add, items, write) = (add.clone(), items.to_vec(), write.clone());
        move |event: &KeyDownEvent, _: &mut Window, cx: &mut App| {
            if event.keystroke.key == "backspace"
                && add.read(cx).text(cx).is_empty()
                && !items.is_empty()
            {
                cx.stop_propagation();
                write(items[..items.len() - 1].to_vec(), cx);
            }
        }
    };
    let chip = |(i, text): (usize, &String)| {
        let (items, write) = (items.to_vec(), write.clone());
        mono()
            .flex()
            .items_center()
            .h(dp(24.))
            .max_w_full()
            .pl(dp(8.))
            .pr(dp(4.))
            .gap(dp(4.))
            .rounded(dp(6.))
            .bg(BG3)
            .border_1()
            .border_color(BORDER2)
            .text_size(dp(12.))
            .child(div().truncate().child(text.clone()))
            .child(
                pressable(
                    SharedString::from(format!("{id}:remove:{i}")),
                    format!("Remove {text}"),
                    move |_, _, cx| {
                        let mut items = items.clone();
                        items.remove(i);
                        write(items, cx);
                    },
                )
                .flex_none()
                .justify_center()
                .size(dp(16.))
                .rounded(dp(4.))
                .hover(|s| s.bg(BORDER3))
                .child(icon(IconName::X, 11.).text_color(MUTED)),
            )
    };
    row()
        .flex_wrap()
        .min_w_0()
        .gap(dp(6.))
        .children(items.iter().enumerate().map(chip))
        .child(
            row()
                .h(dp(24.))
                .w(dp(if focused { 160. } else { 90. }))
                .px(dp(8.))
                .rounded(dp(6.))
                .border_1()
                .border_color(if focused { FOCUS } else { BORDER3 })
                .when(!focused, gpui::Styled::border_dashed)
                .capture_key_down(backspace)
                .child(add),
        )
        .into_any_element()
}
