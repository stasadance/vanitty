use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, App, IntoElement as _, ParentElement as _, Styled as _, div, px};
use gpui_kit::base::Switch;

use crate::settings::binding::Binding;
use crate::settings::theme::{self, BORDER2, FocusRing as _, RAIL, SOFT};

pub fn toggle(binding: &Binding, label: &'static str, inverted: bool, cx: &App) -> AnyElement {
    let on = binding.value(cx).as_bool().unwrap_or_default() != inverted;
    let target = binding.clone();
    Switch::new(binding.id("toggle"))
        .checked(on)
        .accessibility_label(label)
        .on_change(move |on, _, _, cx| {
            target.set(on != inverted, cx);
        })
        .focus_ring()
        .flex()
        .flex_none()
        .items_center()
        .w(px(36.))
        .h(px(20.))
        .p(px(2.))
        .rounded(px(10.))
        .cursor_pointer()
        .map(|s| {
            if on {
                s.justify_end().bg(theme::brand())
            } else {
                s.bg(RAIL).border_1().p(px(1.)).border_color(BORDER2)
            }
        })
        .child(
            div()
                .size(px(16.))
                .rounded(px(8.))
                .bg(if on { gpui::white() } else { SOFT.into() })
                .shadow(theme::small_shadow()),
        )
        .into_any_element()
}
