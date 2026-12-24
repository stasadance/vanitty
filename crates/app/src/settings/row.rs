//! One setting: name and description, control, where the value comes from,
//! and a reset button.

use gpui::{
    AnyElement, App, InteractiveElement as _, IntoElement as _, ParentElement as _, SharedString,
    Styled as _, Window, div, prelude::FluentBuilder as _,
};
use vanitty_config::{Field, Origin, Platform, Scope};

use super::binding::{Binding, view};
use super::controls::{Control, control};
use super::theme::{DANGER, FLASH, ROW_HOVER, TAG_GREY, TAG_PURPLE};
use super::ui::{
    IconName, column, description, dot, dp, icon, icon_button, medium, platform_tags, row, tag,
};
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
        return no_reset();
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

/// The space of a reset button when there's nothing to reset.
pub fn no_reset() -> AnyElement {
    div().size(dp(26.)).flex_none().into_any_element()
}

/// The mark and message of a refused value.
pub fn error_line(message: SharedString) -> gpui::Div {
    row()
        .gap(dp(6.))
        .mt(dp(5.))
        .text_size(dp(11.5))
        .text_color(DANGER)
        .child(icon(IconName::TriangleAlert, 12.).text_color(DANGER))
        .child(message)
}

/// What a row shows besides its control.
pub struct RowText {
    pub key: &'static str,
    pub label: SharedString,
    pub description: SharedString,
    pub platforms: &'static [Platform],
    pub origin: Origin,
    pub error: Option<SharedString>,
    pub is_set: bool,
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
    let text = RowText {
        key: field.key,
        label: field.label.into(),
        description: field.description.into(),
        platforms: field.platforms,
        origin: view(scope, cx).origin(field),
        error: binding.error(cx),
        is_set: binding.is_set(cx),
    };
    let reset = reset_button(&binding, text.is_set);
    Some(row_layout(text, control, reset, style))
}

/// Lays out a row around any control.
pub fn row_layout(
    text: RowText,
    control: Control,
    reset: AnyElement,
    style: RowStyle,
) -> AnyElement {
    let applies = text.platforms.is_empty() || text.platforms.contains(&PLATFORM);
    let (beside, below) = match control {
        Control::Beside(c) if style.stacked => (None, vec![c]),
        Control::Beside(c) => (Some(c), Vec::new()),
        Control::Below(c) => (None, vec![c]),
        Control::Split(a, b) if style.stacked => (None, vec![a, b]),
        Control::Split(a, b) => (Some(a), vec![b]),
    };
    let label = row()
        .flex_wrap()
        .gap(dp(7.))
        .text_size(dp(13.))
        .relative()
        .when(text.is_set, |d| {
            d.child(dot().absolute().left(dp(-12.)).top(dp(7.)))
        })
        .child(medium(text.label))
        .children(platform_tags(text.platforms))
        .children(origin_tag(text.origin));
    let head = row()
        .gap(dp(16.))
        .child(
            column()
                .flex_1()
                .min_w_0()
                .child(label)
                .child(description(text.description).mt(dp(2.)))
                .children(text.error.map(error_line)),
        )
        .children(beside.map(|c| div().flex_none().child(c)))
        .child(div().ml(dp(-8.)).child(reset));
    let key = text.key;
    column()
        .id(key)
        .debug_selector(move || format!("setting:{key}"))
        .min_h(dp(56.))
        .justify_center()
        .gap(dp(10.))
        .py(dp(11.))
        .pl(dp(16.))
        .pr(dp(10.))
        .when(!applies, |d| d.opacity(0.55))
        .when(style.flash, |d| d.bg(FLASH))
        .hover(|s| s.bg(if style.flash { FLASH } else { ROW_HOVER }))
        .child(head)
        .children(
            below
                .into_iter()
                .map(|c| div().w_full().pr(dp(34.)).child(c)),
        )
        .into_any_element()
}
