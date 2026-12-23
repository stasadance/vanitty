//! Small pieces the settings pages are built from.

use gpui::{
    AnyElement, App, ClickEvent, Div, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Rgba, SharedString, Stateful, StatefulInteractiveElement as _, Styled as _,
    Svg, Window, div, prelude::FluentBuilder as _, px, svg,
};
pub use gpui_kit::assets::IconName;
use gpui_kit::base::Button;
use gpui_kit::component::tooltip::Tooltip;
use vanitty_config::Platform;

use super::theme::{
    self, BG1, BG2, BG3, BORDER, BORDER2, CLEAR, DANGER, FocusRing as _, MUTED, TAG_DANGER,
    TAG_GREY, TEXT,
};

/// A bundled Lucide icon.
pub fn icon(name: IconName, size: f32) -> Svg {
    svg().path(name.path()).size(px(size)).flex_none()
}

pub fn row() -> Div {
    div().flex().items_center()
}

pub fn column() -> Div {
    div().flex().flex_col()
}

pub fn mono() -> Div {
    div().font_family(crate::fonts::BUNDLED_MONO)
}

pub fn medium(text: impl Into<SharedString>) -> Div {
    div().font_weight(FontWeight::MEDIUM).child(text.into())
}

/// The dot that marks a changed setting.
pub fn dot() -> Div {
    div()
        .size(px(6.))
        .rounded(px(3.))
        .flex_none()
        .bg(theme::brand())
}

pub fn card() -> Div {
    column()
        .bg(BG1)
        .border_1()
        .border_color(BORDER)
        .rounded(px(10.))
        .overflow_hidden()
}

/// A line between the rows of a card.
pub fn divide(rows: impl IntoIterator<Item = AnyElement>) -> impl Iterator<Item = AnyElement> {
    rows.into_iter().enumerate().map(|(i, row)| {
        div()
            .when(i > 0, |d| d.border_t_1().border_color(BORDER))
            .child(row)
            .into_any_element()
    })
}

/// A heading over a card, with room for something on the right.
pub fn heading(title: &str) -> Div {
    row()
        .gap(px(8.))
        .mx(px(2.))
        .mt(px(18.))
        .mb(px(8.))
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(MUTED)
        .child(title.to_uppercase())
}

/// A dim caption in small capitals.
pub fn caption(text: &str) -> Div {
    div()
        .text_size(px(10.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme::DIM)
        .child(text.to_uppercase())
}

pub fn description(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(12.))
        .line_height(px(17.))
        .text_color(MUTED)
        .child(text.into())
}

/// A small rounded label.
pub fn tag(text: impl Into<SharedString>, [color, fill, border]: [Rgba; 3]) -> Div {
    div()
        .flex_none()
        .px(px(6.))
        .rounded(px(4.))
        .border_1()
        .border_color(border)
        .bg(fill)
        .text_color(color)
        .text_size(px(10.))
        .line_height(px(15.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text.into())
}

pub const fn platform_name(platform: Platform) -> &'static str {
    match platform {
        Platform::Macos => "macOS",
        Platform::Windows => "Windows",
        Platform::Linux => "Linux",
    }
}

/// Badges of the platforms a setting works on, amber when not on this one.
pub fn platform_tags(platforms: &'static [Platform]) -> impl Iterator<Item = Div> {
    let here = platforms.contains(&crate::store::PLATFORM);
    let colors = if here { TAG_GREY } else { theme::TAG_AMBER };
    platforms
        .iter()
        .map(move |p| tag(platform_name(*p), colors))
}

/// A focusable box that runs `on_click` for the mouse, Enter and Space.
pub fn pressable(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    Button::new(id)
        .accessibility_label(label)
        .on_click(on_click)
        // The kit's is as low as the letters, which cuts off descenders.
        .line_height(px(18.))
        .flex()
        .items_center()
        .cursor_pointer()
        .focus_ring()
}

/// How much a button stands out.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Normal,
    Ghost,
    Primary,
    Danger,
}

pub fn button(
    id: impl Into<ElementId>,
    tone: Tone,
    icon_name: Option<IconName>,
    label: impl Into<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    let label = label.into();
    let (color, fill, border) = match tone {
        Tone::Normal => (TEXT, BG2, BORDER2),
        Tone::Ghost => (MUTED, CLEAR, CLEAR),
        Tone::Primary => (TEXT, CLEAR, CLEAR),
        Tone::Danger => (DANGER, TAG_DANGER[1], TAG_DANGER[2]),
    };
    pressable(id, label.clone(), on_click)
        .flex_none()
        .h(px(28.))
        .px(px(11.))
        .gap(px(6.))
        .rounded(px(7.))
        .border_1()
        .border_color(border)
        .text_color(color)
        .text_size(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .map(|b| match tone {
            Tone::Primary => b.bg(theme::brand()).hover(|s| s.opacity(0.9)),
            Tone::Normal | Tone::Danger => b.bg(fill).hover(|s| s.bg(BG3)),
            Tone::Ghost => b.hover(|s| s.bg(BG3).text_color(TEXT)),
        })
        .when_some(icon_name, |b, name| {
            b.child(icon(name, 13.).text_color(color))
        })
        .child(label)
}

/// A square button with only an icon. `label` is its tooltip.
pub fn icon_button(
    id: impl Into<ElementId>,
    name: IconName,
    label: &'static str,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    pressable(id, label, on_click)
        .flex_none()
        .justify_center()
        .size(px(26.))
        .rounded(px(6.))
        .hover(|s| s.bg(BG3))
        .child(icon(name, 14.).text_color(MUTED))
        .tooltip(tooltip(label))
}

pub fn tooltip(
    text: impl Into<SharedString>,
) -> impl Fn(&mut Window, &mut App) -> gpui::AnyView + 'static {
    let text = text.into();
    move |window, cx| {
        let text = text.clone();
        Tooltip::element(move |_, _| div().text_size(px(12.)).child(text.clone())).build(window, cx)
    }
}

/// The frame of text fields and dropdowns.
pub fn field_frame(focused: bool, invalid: bool) -> Div {
    row()
        .h(px(28.))
        .rounded(px(7.))
        .border_1()
        .bg(theme::BG0)
        .border_color(match (invalid, focused) {
            (true, _) => DANGER,
            (false, true) => theme::FOCUS,
            (false, false) => BORDER,
        })
        .when(focused, |d| d.shadow(theme::ring()))
}

/// A color shown over a checkered pattern when it's see-through.
pub fn swatch(color: vanitty_config::Color) -> Div {
    let fill = crate::colors::hsla(&color);
    div()
        .flex_none()
        .overflow_hidden()
        .border_1()
        .border_color(gpui::white().opacity(0.12))
        .when(color.is_opaque(), |d| d.bg(fill))
        .when(!color.is_opaque(), |d| {
            d.relative()
                .bg(gpui::hsla(0., 0., 0.35, 1.))
                .child(
                    div()
                        .absolute()
                        .size_full()
                        .bg(gpui::checkerboard(gpui::hsla(0., 0., 0.6, 1.), 5.)),
                )
                .child(div().absolute().size_full().bg(fill))
        })
}

/// A box that scrolls its overflow, with an id for its position.
pub fn scroll_area(id: &'static str) -> Stateful<Div> {
    column().id(id).overflow_y_scroll().min_h_0()
}

/// Shown in a card with nothing in it.
pub fn empty(text: impl Into<SharedString>) -> Div {
    div()
        .p(px(16.))
        .text_size(px(12.))
        .text_color(MUTED)
        .text_center()
        .child(text.into())
}
