//! The color editor: tiles for the named colors and the 16 ANSI swatches.

use gpui::{
    AnyElement, App, InteractiveElement as _, IntoElement as _, ParentElement as _, Styled as _,
    Window, div, prelude::FluentBuilder as _, px,
};
use gpui_kit::base::Button;
use vanitty_config::palette::{ANSI_LABELS, ANSI_NAMES};
use vanitty_config::{FIELDS, Field, FieldKind, Palette, Scope};

use super::binding::{Binding, view};
use super::controls::{Control, Range, color_popover, color_text, slider_row, value_slider};
use super::row::{RowStyle, RowText, no_reset, row_layout};
use super::theme::{self, BG2, BORDER, BORDER3, DIM, FocusRing as _, MUTED, NARROW};
use super::ui::{
    IconName, Tone, button, card, column, divide, dot, heading, icon, icon_button, medium, mono,
    row, swatch, tooltip,
};
use crate::store::Store;
use gpui::StatefulInteractiveElement as _;

/// Every color setting, wherever its own row is.
fn color_fields() -> impl Iterator<Item = &'static Field> {
    FIELDS
        .iter()
        .filter(|f| matches!(f.kind, FieldKind::Color { .. }))
}

/// Edits all colors of a scope. `palette` is the `colors` setting.
pub fn color_editor(palette: &Binding, window: &mut Window, cx: &mut App) -> AnyElement {
    let scope = palette.scope;
    let columns = if window.viewport_size().width < NARROW {
        3
    } else {
        6
    };
    let tiles: Vec<_> = color_fields()
        .map(|field| tile(field, scope, window, cx))
        .collect();
    let mut swatches: Vec<_> = (0..16)
        .map(|i| ansi_swatch(palette, i, window, cx))
        .collect();
    let bright = swatches.split_off(8);
    let label = |text: &'static str| {
        div()
            .w(px(54.))
            .flex_none()
            .text_size(px(11.))
            .text_color(MUTED)
            .child(text)
    };
    let title = |text: &'static str| {
        div()
            .text_size(px(11.))
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .text_color(MUTED)
            .mb(px(8.))
            .child(text)
    };
    let names = ANSI_LABELS[..8].iter().map(|name| {
        div()
            .flex_1()
            .text_center()
            .text_size(px(10.5))
            .text_color(DIM)
            .child(name.to_lowercase())
    });
    let editor = card()
        .p(px(14.))
        .child(title("Interface"))
        .child(div().grid().grid_cols(columns).gap(px(8.)).children(tiles))
        .child(title("ANSI palette").mt(px(16.)))
        .child(
            column()
                .debug_selector(|| "setting:colors".into())
                .gap(px(6.))
                .child(row().gap(px(6.)).child(label("Normal")).children(swatches))
                .child(row().gap(px(6.)).child(label("Bright")).children(bright))
                .child(row().gap(px(6.)).child(label("")).children(names)),
        )
        .children(extra_colors(palette, window, cx))
        .children(changed_note(palette, cx));
    let sliders: Vec<_> = color_fields()
        .filter(|f| f.kind == FieldKind::Color { opacity: true })
        .map(|field| opacity_row(field, scope, window, cx))
        .collect();
    column()
        .child(editor)
        .child(heading("Transparency"))
        .child(card().children(divide(sliders)))
        .into_any_element()
}

/// A slider for how see-through a color is.
fn opacity_row(
    field: &'static Field,
    scope: Scope,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let binding = Binding::new(scope, field.key);
    let (read, write) = (binding.clone(), binding.clone());
    let slider = value_slider(
        binding.id("opacity"),
        "Opacity",
        Range {
            min: 0.,
            max: 100.,
            step: 1.,
        },
        move |cx| f64::from(read.color(cx).alpha()) * 100.,
        move |percent, cx| {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // 0-255
            let alpha = (percent * 2.55).round() as u8;
            write.set(write.color(cx).with_alpha(alpha).canonical(), cx);
        },
        window,
        cx,
    );
    let color = binding.color(cx);
    let text = RowText {
        key: "opacity",
        label: format!("{} opacity", field.label).into(),
        description: "Below 100% the desktop shows through.".into(),
        platforms: field.platforms,
        origin: view(scope, cx).origin(field),
        error: None,
        is_set: binding.is_set(cx) && !color.is_opaque(),
    };
    let reset = if text.is_set {
        icon_button(
            binding.id("opaque"),
            IconName::RotateCcw,
            "Make opaque",
            move |_, _, cx| {
                binding.set(binding.color(cx).with_alpha(255).canonical(), cx);
            },
        )
        .into_any_element()
    } else {
        no_reset()
    };
    let percent = format!("{:.0}%", color.alpha() * 100.);
    row_layout(
        text,
        Control::Beside(slider_row(slider, percent)),
        reset,
        RowStyle::default(),
    )
}

/// The swatch, name and value of a color, opening the picker.
fn tile(field: &'static Field, scope: Scope, window: &mut Window, cx: &mut App) -> AnyElement {
    let binding = Binding::new(scope, field.key);
    let color = binding.color(cx);
    let trigger = Button::new(binding.id("tile"))
        .accessibility_label(field.label)
        .focus_ring()
        .cursor_pointer()
        .flex()
        .flex_col()
        .items_stretch()
        .w_full()
        .p(px(5.))
        .rounded(px(8.))
        .bg(BG2)
        .border_1()
        .border_color(BORDER)
        .hover(|s| s.border_color(BORDER3))
        .child(swatch(color.clone()).h(px(30.)).rounded(px(5.)))
        .child(
            row()
                .mt(px(6.))
                .mx(px(2.))
                .gap(px(5.))
                .text_size(px(11.5))
                .when(binding.is_set(cx), |d| d.child(dot()))
                .child(medium(field.label).truncate()),
        )
        .child(
            mono()
                .mx(px(2.))
                .mt(px(1.))
                .text_size(px(10.))
                .text_color(MUTED)
                .truncate()
                .child(color_text(&color)),
        );
    div()
        .debug_selector(|| format!("setting:{}", field.key))
        .child(color_popover(&binding, trigger, window, cx))
        .into_any_element()
}

fn ansi_swatch(palette: &Binding, i: usize, window: &mut Window, cx: &mut App) -> AnyElement {
    let trigger = small_swatch(&palette.entry(ANSI_NAMES[i]), ANSI_LABELS[i], cx);
    div()
        .flex_1()
        .child(color_popover(
            &palette.entry(ANSI_NAMES[i]),
            trigger,
            window,
            cx,
        ))
        .into_any_element()
}

fn small_swatch(binding: &Binding, label: &str, cx: &App) -> Button {
    let color = binding.color(cx);
    let is_set = binding.is_set(cx);
    let hint = if is_set {
        " · right-click to reset"
    } else {
        ""
    };
    let text = format!("{label} · {}{hint}", color_text(&color));
    Button::new(binding.id("swatch"))
        .accessibility_label(label.to_owned())
        .focus_ring()
        .cursor_pointer()
        .relative()
        .w_full()
        .rounded(px(6.))
        .hover(|s| s.shadow(theme::outline(theme::SOFT, 2.)))
        .tooltip(tooltip(text))
        .child(swatch(color).w_full().h(px(34.)).rounded(px(6.)))
        .when(is_set, |b| {
            b.child(
                dot()
                    .absolute()
                    .top(px(4.))
                    .right(px(4.))
                    .shadow(theme::outline(theme::BG0.alpha(0.5), 2.)),
            )
        })
}

/// Named colors besides the 16, which only a settings file adds.
fn extra_colors(palette: &Binding, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let defaults = Palette::default();
    let extra: Vec<String> = view(palette.scope, cx)
        .term()
        .colors
        .extra
        .iter()
        .filter(|(name, color)| defaults.extra.get(*name) != Some(*color))
        .map(|(name, _)| name.clone())
        .collect();
    if extra.is_empty() {
        return None;
    }
    let swatches: Vec<_> = extra
        .iter()
        .map(|name| {
            let binding = palette.entry(name);
            let trigger = small_swatch(&binding, name, cx);
            div()
                .w(px(90.))
                .child(color_popover(&binding, trigger, window, cx))
                .child(
                    div()
                        .truncate()
                        .text_size(px(10.5))
                        .text_color(MUTED)
                        .child(name.clone()),
                )
        })
        .collect();
    Some(
        row()
            .mt(px(14.))
            .gap(px(8.))
            .flex_wrap()
            .children(swatches)
            .into_any_element(),
    )
}

/// Every color key this scope sets itself.
fn changed_colors(palette: &Binding, cx: &App) -> Vec<Binding> {
    let entries = ANSI_NAMES.iter().map(|name| palette.entry(name));
    color_fields()
        .map(|f| Binding::new(palette.scope, f.key))
        .chain(entries)
        .filter(|b| b.is_set(cx))
        .collect()
}

/// How many colors differ from the theme, with a button to undo them all.
fn changed_note(palette: &Binding, cx: &App) -> Option<AnyElement> {
    let changed = changed_colors(palette, cx);
    let theme = Binding::new(palette.scope, "colorTheme").text(cx);
    let name = Store::global(cx)
        .themes
        .get(&theme)
        .map_or("Vanitty", |t| t.name.as_str());
    let text = match changed.len() {
        0 => return None,
        1 => format!("1 custom color overrides {name}. Right-click a color to reset it."),
        n => format!("{n} custom colors override {name}. Right-click a color to reset it."),
    };
    let palette = palette.clone();
    Some(
        row()
            .mt(px(14.))
            .py(px(8.))
            .px(px(10.))
            .gap(px(8.))
            .rounded(px(8.))
            .bg(BG2)
            .border_1()
            .border_color(BORDER)
            .text_size(px(12.))
            .child(icon(IconName::Palette, 14.).text_color(MUTED))
            .child(div().flex_1().child(text))
            .child(button(
                "reset-colors",
                Tone::Normal,
                Some(IconName::RotateCcw),
                "Reset to theme",
                move |_, _, cx| {
                    for binding in changed_colors(&palette, cx) {
                        binding.reset(cx);
                    }
                },
            ))
            .into_any_element(),
    )
}
