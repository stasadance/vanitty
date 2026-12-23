use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, App, IntoElement as _, ParentElement as _, Styled as _, div};
use gpui_kit::base::Switch;

use crate::settings::binding::Binding;
use crate::settings::theme::{self, BORDER2, FocusRing as _, RAIL, SOFT};
use crate::ui::dp;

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
        .w(dp(36.))
        .h(dp(20.))
        .p(dp(2.))
        .rounded(dp(10.))
        .cursor_pointer()
        .map(|s| {
            if on {
                s.justify_end().bg(theme::brand())
            } else {
                s.bg(RAIL).border_1().p(dp(1.)).border_color(BORDER2)
            }
        })
        .child(
            div()
                .size(dp(16.))
                .rounded(dp(8.))
                .bg(if on { gpui::white() } else { SOFT.into() })
                .shadow(theme::small_shadow()),
        )
        .into_any_element()
}
