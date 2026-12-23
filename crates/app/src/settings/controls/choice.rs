use std::rc::Rc;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, FontWeight, InteractiveElement as _, IntoElement as _, ParentElement as _,
    SharedString,
};
use gpui::{Styled as _, Window};
use vanitty_config::ChoiceOption;

use super::select::{SelectItem, select};
use crate::settings::binding::Binding;
use crate::settings::theme::{BG0, BG3, BORDER, BORDER3, CLEAR, MUTED, TEXT, small_shadow};
use crate::settings::ui::{IconName, icon, pressable, row};
use crate::ui::dp;

/// Most choices that fit side by side; more go in a dropdown.
const MAX_SEGMENTS: usize = 4;

pub fn choice(
    binding: &Binding,
    label: &'static str,
    options: &'static [ChoiceOption],
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let target = binding.clone();
    if options.len() > MAX_SEGMENTS {
        let items = options
            .iter()
            .map(|o| SelectItem::new(o.value.to_value(), o.label))
            .collect();
        return select(binding, label, items, 180., window, cx);
    }
    let value = binding.value(cx);
    let segments: Vec<_> = options
        .iter()
        .map(|o| (o.label, icon_for(o.label), o.value.matches(&value)))
        .collect();
    segmented(&binding.id("choice"), &segments, move |i, cx| {
        target.set(options[i].value.to_value(), cx);
    })
}

/// Some choices are easier to tell apart by a picture.
fn icon_for(label: &str) -> Option<IconName> {
    Some(match label {
        "Block" => IconName::RectangleVertical,
        "Beam" => IconName::TextCursor,
        "Underline" => IconName::Underline,
        "Dark" => IconName::Moon,
        "Light" => IconName::Sun,
        _ => return None,
    })
}

/// Choices side by side: label, icon and whether it's the current one.
pub fn segmented(
    id: &SharedString,
    options: &[(&'static str, Option<IconName>, bool)],
    pick: impl Fn(usize, &mut App) + 'static,
) -> AnyElement {
    let pick = Rc::new(pick);
    row()
        .flex_none()
        .p(dp(2.))
        .gap(dp(2.))
        .rounded(dp(8.))
        .bg(BG0)
        .border_1()
        .border_color(BORDER)
        .children(options.iter().enumerate().map(|(i, (label, image, on))| {
            let pick = pick.clone();
            let color = if *on { TEXT } else { MUTED };
            pressable(
                SharedString::from(format!("{id}:{i}")),
                *label,
                move |_, _, cx| {
                    pick(i, cx);
                },
            )
            .selected(*on)
            .h(dp(24.))
            .px(dp(10.))
            .gap(dp(6.))
            .rounded(dp(6.))
            .border_1()
            .border_color(CLEAR)
            .text_size(dp(12.))
            .font_weight(FontWeight::MEDIUM)
            .whitespace_nowrap()
            .text_color(color)
            .map(|b| {
                if *on {
                    b.bg(BG3).border_color(BORDER3).shadow(small_shadow())
                } else {
                    b.hover(|s| s.text_color(TEXT))
                }
            })
            .when_some(*image, |b, name| b.child(icon(name, 13.).text_color(color)))
            .child(*label)
        }))
        .into_any_element()
}
