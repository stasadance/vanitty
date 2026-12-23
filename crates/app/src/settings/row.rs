//! One setting: name and description, control, where the value comes from,
//! and a reset button.

use gpui::{
    AnyElement, App, InteractiveElement as _, IntoElement as _, ParentElement as _, SharedString,
    Styled as _, Window, div, prelude::FluentBuilder as _, px,
};
use vanitty_config::{Field, Origin, Scope};

use super::binding::{Binding, view};
use super::controls::{Control, control};
use super::theme::{DANGER, FLASH, MUTED, ROW_HOVER, TAG_GREY, TAG_PURPLE};
use super::ui::{IconName, column, description, dot, icon, icon_button, medium, platform_tags, row, tag};
use crate::store::PLATFORM;

/// How a row is laid out.
#[derive(Clone, Copy, Default)]
pub struct RowStyle {
    /// Put the control under the text, as the narrow profile editor does.
    pub stacked: bool,
    /// Lit up, after jumping to it.
    pub flash: bool,
}

/// The reset button's tooltip in a scope.
fn reset_label(scope: Scope) -> &'static str {
    match scope {
        Scope::Default => "Reset to default",
        Scope::Profile(_) => "Remove override",
    }
}

/// A tag saying where a profile gets the value from.
fn origin_tag(origin: Origin) -> Option<gpui::Div> {
    match origin {
        Origin::Default | Origin::Modified => None,
        Origin::Inherited => Some(tag("Inherited", TAG_GREY)),
        Origin::Overridden => Some(tag("Override", TAG_PURPLE)),
        Origin::Global => Some(tag("All profiles", TAG_GREY)),
    }
}

/// A button that resets a setting. It only takes up space when there's
/// nothing to reset, so controls stay in line.
pub fn reset_button(binding: &Binding, is_set: bool) -> AnyElement {
    if !is_set {
        return div().size(px(26.)).flex_none().into_any_element();
    }
    let target = binding.clone();
    icon_button(
        binding.id("reset"),
        IconName::RotateCcw,
        reset_label(binding.scope),
        move |_, _, cx| target.reset(cx),
    )
    .into_any_element()
}

/// The mark and message of a refused value.
pub fn error_line(message: SharedString) -> gpui::Div {
    row()
        .gap(px(6.))
        .mt(px(5.))
        .text_size(px(11.5))
        .text_color(DANGER)
        .child(icon(IconName::TriangleAlert, 12.).text_color(DANGER))
        .child(message)
}

/// A setting's row. `None` for kinds with a section of their own.
pub fn setting_row(
    field: &'static Field,
    scope: Scope,
    style: RowStyle,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    let binding = Binding::new(scope, field.key);
    let control = control(field, &binding, window, cx)?;
    let origin = view(scope, cx).origin(field);
    let is_set = binding.is_set(cx);
    let applies = field.applies_to(PLATFORM);
    let (beside, below) = match control {
        Control::Beside(c) if style.stacked => (None, vec![c]),
        Control::Beside(c) => (Some(c), Vec::new()),
        Control::Below(c) => (None, vec![c]),
        Control::Split(a, b) if style.stacked => (None, vec![a, b]),
        Control::Split(a, b) => (Some(a), vec![b]),
    };
    let label = row()
        .flex_wrap()
        .gap(px(7.))
        .text_size(px(13.))
        .relative()
        .when(is_set, |d| {
            d.child(dot().absolute().left(px(-12.)).top(px(7.)))
        })
        .child(medium(field.label))
        .children(platform_tags(field.platforms))
        .children(origin_tag(origin));
    let head = row()
        .gap(px(16.))
        .child(
            column()
                .flex_1()
                .min_w_0()
                .child(label)
                .child(description(field.description).mt(px(2.)))
                .children(binding.error(cx).map(error_line)),
        )
        .children(beside.map(|c| div().flex_none().child(c)))
        .child(div().ml(px(-8.)).child(reset_button(&binding, is_set)));
    let element = column()
        .id(field.key)
        .debug_selector(|| format!("setting:{}", field.key))
        .min_h(px(56.))
        .justify_center()
        .gap(px(10.))
        .pt(px(11.))
        .pb(px(11.))
        .pl(px(16.))
        .pr(px(10.))
        .text_color(if applies { super::theme::TEXT } else { MUTED })
        .when(!applies, |d| d.opacity(0.55))
        .when(style.flash, |d| d.bg(FLASH))
        .hover(|s| s.bg(if style.flash { FLASH } else { ROW_HOVER }))
        .child(head)
        .children(below.into_iter().map(|c| div().w_full().pr(px(34.)).child(c)));
    Some(element.into_any_element())
}
