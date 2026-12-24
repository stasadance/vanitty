//! The data behind the website's settings table, from the settings registry.

use std::path::PathBuf;

use anyhow::{Result, ensure};
use serde::Serialize;
use serde_json::Value;
use vanitty_config::{FIELDS, Field, FieldKind, Settings};

use crate::version::root;

/// A setting, in the words the settings tab uses.
#[derive(Serialize)]
struct Row {
    page: &'static str,
    label: &'static str,
    /// Empty when there's no short way to say it.
    default: String,
    description: String,
}

fn on_off(on: bool) -> String {
    if on { "On" } else { "Off" }.into()
}

/// The default as the setting's control shows it.
fn default_text(defaults: &Settings, field: &Field) -> String {
    let Some(value) = defaults.get(field.key) else {
        return String::new();
    };
    match (field.kind, value) {
        (FieldKind::Bool { inverted }, Value::Bool(on)) => on_off(on != inverted),
        (FieldKind::Choice(options), value) => options
            .iter()
            .find(|o| o.value.to_value() == value)
            .map_or_default(|o| o.label.into()),
        (FieldKind::Number { unit, .. }, value) => {
            // 13, not 13.0.
            let number = value.to_string();
            let number = number.trim_end_matches(".0");
            unit.map_or_else(|| number.into(), |unit| format!("{number} {unit}"))
        }
        (FieldKind::Theme, _) => "Vanitty".into(),
        (FieldKind::Font { .. }, _) => String::new(),
        (_, Value::String(text)) => text,
        _ => String::new(),
    }
}

fn platform_note(field: &Field) -> String {
    let names: Vec<_> = field.platforms.iter().map(|p| p.name()).collect();
    if names.is_empty() {
        String::new()
    } else {
        format!(" ({} only)", names.join(" and "))
    }
}

fn render() -> Result<String> {
    let defaults = Settings::default();
    let rows: Vec<Row> = FIELDS
        .iter()
        .filter(|f| !f.legacy)
        .map(|f| Row {
            page: f.category.label(),
            label: f.label,
            default: default_text(&defaults, f),
            description: format!("{}{}", f.description, platform_note(f)),
        })
        .collect();
    Ok(serde_json::to_string_pretty(&rows)? + "\n")
}

fn path() -> PathBuf {
    root().join("website/src/data/settings.json")
}

pub fn write() -> Result<()> {
    if let Some(dir) = path().parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path(), render()?)?;
    Ok(())
}

/// Fails when the committed file is out of date.
pub fn check() -> Result<()> {
    let current = std::fs::read_to_string(path())
        .unwrap_or_default()
        .replace("\r\n", "\n");
    ensure!(
        current == render()?,
        "website/src/data/settings.json is out of date: run `cargo xtask settings-docs`"
    );
    Ok(())
}
