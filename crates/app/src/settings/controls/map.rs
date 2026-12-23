use std::collections::BTreeMap;

use gpui::{AnyElement, App, IntoElement as _, ParentElement as _, SharedString, Styled as _};
use gpui::{Entity, Window, relative};
use serde_json::{Map, Value};

use super::text::{TextInput, TextOptions, field_box, text_input};
use crate::settings::binding::Binding;
use crate::settings::ui::{IconName, Tone, button, column, icon_button, row};
use crate::ui::dp;

type Entries = BTreeMap<String, String>;

fn entries(binding: &Binding, cx: &App) -> Entries {
    serde_json::from_value(binding.value(cx)).unwrap_or_default()
}

fn store(binding: &Binding, entries: Entries, cx: &mut App) -> bool {
    let map: Map<String, Value> = entries
        .into_iter()
        .map(|(k, v)| (k, Value::from(v)))
        .collect();
    binding.set(map, cx)
}

/// Rows of a name and a value, for environment variables.
pub fn string_map(binding: &Binding, window: &mut Window, cx: &mut App) -> AnyElement {
    let names: Vec<String> = entries(binding, cx).into_keys().collect();
    let add = binding.clone();
    column()
        .w_full()
        .gap(dp(6.))
        .children(
            names
                .into_iter()
                .map(|name| entry(binding, name, window, cx)),
        )
        .child(row().child(button(
            binding.id("add"),
            Tone::Ghost,
            Some(IconName::Plus),
            "Add variable",
            move |_, _, cx| {
                let mut all = entries(&add, cx);
                let name = (1..)
                    .map(|n| {
                        if n == 1 {
                            "NEW_VAR".to_owned()
                        } else {
                            format!("NEW_VAR_{n}")
                        }
                    })
                    .take(all.len() + 1)
                    .find(|name| !all.contains_key(name))
                    .unwrap_or_default();
                all.insert(name, String::new());
                store(&add, all, cx);
            },
        )))
        .into_any_element()
}

/// Why `new` can't replace `old` as a variable name.
fn name_error(all: &Entries, old: &str, new: &str) -> Option<&'static str> {
    if new.is_empty() {
        Some("A variable needs a name.")
    } else if new.contains(['=', '\0']) {
        Some("A variable name can't contain =.")
    } else if new != old && all.contains_key(new) {
        Some("There's already a variable with this name.")
    } else {
        None
    }
}

fn entry(binding: &Binding, name: String, window: &mut Window, cx: &mut App) -> AnyElement {
    let cell = |part: &str, options: TextOptions| -> (SharedString, TextOptions) {
        (binding.id(&format!("{part}:{name}")), options)
    };
    let name_cell: Entity<TextInput> = {
        let (id, options) = cell(
            "name",
            TextOptions {
                placeholder: "NAME".into(),
                label: "Variable name".into(),
                ..TextOptions::default()
            },
        );
        let (shown, old, target) = (name.clone(), name.clone(), binding.clone());
        text_input(
            id,
            options,
            move |_| shown.clone().into(),
            move |new, cx| {
                let mut all = entries(&target, cx);
                if let Some(error) = name_error(&all, &old, new.trim()) {
                    target.fail(error, cx);
                    return false;
                }
                let value = all.remove(&old).unwrap_or_default();
                all.insert(new.trim().to_owned(), value);
                store(&target, all, cx)
            },
            window,
            cx,
        )
    };
    let value_cell: Entity<TextInput> = {
        let (id, options) = cell(
            "value",
            TextOptions {
                placeholder: "value".into(),
                label: format!("Value of {name}").into(),
                live: true,
                ..TextOptions::default()
            },
        );
        let (read, read_name) = (binding.clone(), name.clone());
        let (write, write_name) = (binding.clone(), name.clone());
        text_input(
            id,
            options,
            move |cx| {
                entries(&read, cx)
                    .remove(&read_name)
                    .unwrap_or_default()
                    .into()
            },
            move |text, cx| {
                let mut all = entries(&write, cx);
                all.insert(write_name.clone(), text.to_owned());
                store(&write, all, cx)
            },
            window,
            cx,
        )
    };
    let target = binding.clone();
    let remove_id = binding.id(&format!("remove:{name}"));
    row()
        .w_full()
        .gap(dp(6.))
        .child(
            field_box(&name_cell, false, None, window, cx)
                .flex_none()
                .w(relative(0.38)),
        )
        .child(field_box(&value_cell, false, None, window, cx))
        .child(icon_button(
            remove_id,
            IconName::Trash,
            "Remove variable",
            move |_, _, cx| {
                let mut all = entries(&target, cx);
                all.remove(&name);
                store(&target, all, cx);
            },
        ))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variable_names() {
        let all = Entries::from([("A".into(), String::new()), ("B".into(), String::new())]);
        assert!(name_error(&all, "A", "A").is_none());
        assert!(name_error(&all, "A", "C").is_none());
        assert!(name_error(&all, "A", "B").is_some());
        assert!(name_error(&all, "A", "").is_some());
        assert!(name_error(&all, "A", "X=Y").is_some());
    }
}
