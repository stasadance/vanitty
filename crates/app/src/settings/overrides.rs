//! What a profile changes, listed under its shell settings.

use gpui::{
    AnyElement, App, Context, IntoElement as _, ParentElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _, px,
};
use serde_json::Value;
use vanitty_config::registry::profile_fields;
use vanitty_config::{Category, Color, Field, FieldKind, Scope, Settings};

use super::binding::Binding;
use super::controls::{SelectItem, SelectOptions, color_text, select_with};
use super::ui::{
    IconName, card, column, description, divide, empty, heading, icon_button, medium, mono, row,
    swatch,
};
use super::window::SettingsWindow;
use crate::store::Store;

/// A setting's value in a few words.
fn summary(field: &Field, value: &Value, cx: &App) -> String {
    let words = |n: usize, one: &str, many: &str| match n {
        1 => format!("1 {one}"),
        n => format!("{n} {many}"),
    };
    match (field.kind, value) {
        (FieldKind::Bool { inverted }, Value::Bool(on)) => {
            if *on == inverted { "Off" } else { "On" }.to_owned()
        }
        (FieldKind::Number { unit, .. }, Value::Number(n)) => {
            let n = n.as_f64().unwrap_or_default();
            format!("{n}{}", unit.map(|u| format!(" {u}")).unwrap_or_default())
        }
        (FieldKind::Choice(options), value) => options
            .iter()
            .find(|o| o.value.matches(value))
            .map_or_else(|| value.to_string(), |o| o.label.to_owned()),
        (FieldKind::Theme, Value::String(id)) => Store::global(cx)
            .themes
            .get(id)
            .map_or_else(|| "Vanitty".to_owned(), |t| t.name.clone()),
        (FieldKind::Color { .. }, Value::String(text)) => text
            .parse::<Color>()
            .map_or_else(|_| text.clone(), |color| color_text(&color)),
        (FieldKind::Palette, Value::Object(colors)) => words(colors.len(), "color", "colors"),
        (_, Value::String(text)) => text.clone(),
        (_, other) => other.to_string(),
    }
}

/// Whether the profile editor lists it, rather than showing its row.
fn is_listed(field: &Field) -> bool {
    field.category != Category::Profiles
}

impl SettingsWindow {
    /// The settings the profile at `index` overrides, and a way to add one.
    pub(super) fn overrides(
        &self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let scope = Scope::Profile(index);
        let profile = Store::global(cx).settings.profiles.get(index)?;
        let config = serde_json::to_value(&profile.config).unwrap_or_default();
        let set: Vec<&'static Field> = Settings::overrides_of(profile)
            .filter(|f| is_listed(f))
            .collect();
        let title = format!("Overrides in {}", profile.name);
        let rows: Vec<AnyElement> = set
            .iter()
            .map(|field| {
                let value = vanitty_config::value::get_path(&config, field.key)
                    .cloned()
                    .unwrap_or_default();
                override_row(field, scope, &value, cx)
            })
            .collect();
        let this = cx.entity().downgrade();
        let offered = profile_fields()
            .filter(|f| is_listed(f) && !f.legacy && !set.contains(f))
            .map(|field| SelectItem {
                detail: field.category.label().into(),
                ..SelectItem::new(field.key, field.label)
            })
            .collect();
        let add = select_with(
            format!("add-override:{index}").into(),
            SelectOptions {
                label: "Add an override",
                width: 150.,
                menu_width: Some(290.),
                placeholder: Some("Add override…"),
                ..SelectOptions::default()
            },
            offered,
            |_| Value::Null,
            move |key, cx| {
                let field = key.as_str().and_then(vanitty_config::registry::field);
                let this = this.clone();
                // The window can only be reached once its update is over.
                cx.defer(move |cx| {
                    if let Some(field) = field {
                        SettingsWindow::go_to_from_app(&this, field, scope, cx);
                    }
                });
            },
            window,
            cx,
        );
        Some(
            column()
                .child(heading(&title).child(div().flex_1()).child(add))
                .child(
                    card()
                        .when(rows.is_empty(), |d| {
                            d.child(empty(
                                "No overrides. This profile uses Default for everything except its shell.",
                            ))
                        })
                        .children(divide(rows)),
                )
                .into_any_element(),
        )
    }
}

fn override_row(
    field: &'static Field,
    scope: Scope,
    value: &Value,
    cx: &mut Context<SettingsWindow>,
) -> AnyElement {
    let binding = Binding::new(scope, field.key);
    let remove = binding.clone();
    let color = match field.kind {
        FieldKind::Color { .. } => value.as_str().and_then(|s| s.parse::<Color>().ok()),
        _ => None,
    };
    row()
        .gap(px(6.))
        .py(px(9.))
        .pl(px(14.))
        .pr(px(10.))
        .child(
            column()
                .flex_1()
                .min_w_0()
                .child(medium(field.label).text_size(px(12.5)))
                .child(description(field.category.label()).text_size(px(11.))),
        )
        .children(color.map(|c| swatch(c).size(px(14.)).rounded(px(4.))))
        .child(
            mono()
                .max_w(px(170.))
                .truncate()
                .mr(px(4.))
                .text_size(px(11.5))
                .child(summary(field, value, cx)),
        )
        .child(icon_button(
            binding.id("edit"),
            IconName::Pencil,
            "Edit",
            cx.listener(move |this, _, window, cx| this.go_to(field, scope, window, cx)),
        ))
        .child(icon_button(
            binding.id("drop"),
            IconName::X,
            "Remove override",
            move |_, _, cx| remove.reset(cx),
        ))
        .into_any_element()
}
