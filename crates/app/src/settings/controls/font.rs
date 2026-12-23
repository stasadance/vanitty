use gpui::{AnyElement, App, IntoElement as _, ParentElement as _, Styled as _, Window};
use serde_json::Value;
use vanitty_config::{FontWeight, font_families, join_font_families};

use super::list::chips;
use super::select::{SelectItem, SelectOptions, select, select_with};
use crate::settings::binding::Binding;
use crate::settings::fonts::installed;
use crate::settings::ui::{description, row};
use crate::ui::dp;

const WEIGHTS: [(&str, u16, &str); 9] = [
    ("Thin", 100, "100"),
    ("Extra light", 200, "200"),
    ("Light", 300, "300"),
    ("Regular", 400, "400"),
    ("Medium", 500, "500"),
    ("Semibold", 600, "600"),
    ("Bold", 700, "700"),
    ("Extra bold", 800, "800"),
    ("Black", 900, "900"),
];

pub fn weight(
    binding: &Binding,
    label: &'static str,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let items = WEIGHTS
        .iter()
        .map(|(name, weight, number)| {
            let value = serde_json::to_value(FontWeight(*weight));
            SelectItem {
                detail: (*number).into(),
                ..SelectItem::new(value.unwrap_or_default(), *name)
            }
        })
        .collect();
    select(binding, label, items, 160., window, cx)
}

/// Puts `chosen` in place of the first family. It's no fallback anymore.
fn with_first(families: Vec<String>, chosen: &str) -> Vec<String> {
    let fallbacks = families.into_iter().skip(1).filter(|name| name != chosen);
    std::iter::once(chosen.to_owned())
        .chain(fallbacks)
        .collect()
}

/// The first font as a dropdown, and the ones to fall back to as chips.
pub fn font(
    binding: &Binding,
    label: &'static str,
    monospace: bool,
    window: &mut Window,
    cx: &mut App,
) -> (AnyElement, AnyElement) {
    let items = installed(monospace, cx)
        .iter()
        .map(|name| SelectItem {
            font: Some(name.clone()),
            ..SelectItem::new(name.to_string(), name.clone())
        })
        .collect();
    let (read, write) = (binding.clone(), binding.clone());
    let picker = select_with(
        binding.id("font"),
        SelectOptions {
            label,
            width: 240.,
            ..SelectOptions::default()
        },
        items,
        move |cx| {
            let families = font_families(&read.text(cx));
            Value::from(families.into_iter().next().unwrap_or_default())
        },
        move |value, cx| {
            let families = font_families(&write.text(cx));
            let families = with_first(families, value.as_str().unwrap_or_default());
            write.set(join_font_families(&families), cx);
        },
        window,
        cx,
    );

    let families = font_families(&binding.text(cx));
    let write = binding.clone();
    let first = families.first().cloned();
    let fallbacks = row()
        .gap(dp(10.))
        .items_start()
        .child(description("Fallbacks").pt(dp(3.)).flex_none())
        .child(chips(
            &binding.id("fallbacks"),
            families.get(1..).unwrap_or_default(),
            "+ add font",
            move |fallbacks, cx| {
                let families: Vec<String> = first.iter().cloned().chain(fallbacks).collect();
                write.set(join_font_families(&families), cx);
            },
            window,
            cx,
        ));
    (picker, fallbacks.into_any_element())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choosing_a_font_keeps_the_other_fallbacks() {
        let pick = |chosen| with_first(["Menlo", "Fira", "Mono"].map(str::to_owned).into(), chosen);
        assert_eq!(pick("Menlo"), ["Menlo", "Fira", "Mono"]);
        assert_eq!(pick("Fira"), ["Fira", "Mono"]);
        assert_eq!(pick("Hack"), ["Hack", "Fira", "Mono"]);
        assert_eq!(with_first(Vec::new(), "Hack"), ["Hack"]);
    }
}
