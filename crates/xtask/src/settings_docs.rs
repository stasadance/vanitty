//! The data behind the website's settings table, from the settings registry.

use std::path::PathBuf;

use anyhow::{Result, ensure};
use serde::Serialize;
use serde_json::Value;
use vanitty_config::{FIELDS, Field, FieldKind, Platform, Settings};

use crate::version::root;

#[derive(Serialize)]
struct Row {
    category: &'static str,
    key: &'static str,
    label: &'static str,
    r#type: String,
    /// Empty when it's too long to show.
    default: String,
    description: String,
}

fn number_name(
    min: impl Into<Option<f64>>,
    max: impl Into<Option<f64>>,
    unit: Option<&str>,
) -> String {
    let range = match (min.into(), max.into()) {
        (Some(min), Some(max)) => format!(", {min} to {max}"),
        (Some(min), None) => format!(", at least {min}"),
        (None, Some(max)) => format!(", at most {max}"),
        (None, None) => String::new(),
    };
    let unit = unit.map_or_default(|u| format!(" ({u})"));
    format!("number{unit}{range}")
}

fn type_name(kind: FieldKind) -> String {
    match kind {
        FieldKind::Bool { .. } => "true | false".into(),
        FieldKind::Number { min, max, unit, .. } => number_name(min, max, unit),
        FieldKind::Choice(options) => options
            .iter()
            .map(|o| o.value.to_value().to_string())
            .collect::<Vec<_>>()
            .join(" | "),
        FieldKind::Text { nullable: true, .. } => "text or null".into(),
        FieldKind::Text { .. } => "text".into(),
        FieldKind::Path {
            directory: true, ..
        } => "folder".into(),
        FieldKind::Path {
            directory: false, ..
        } => "program".into(),
        FieldKind::Color { .. } => "color".into(),
        FieldKind::Font { .. } => "font".into(),
        FieldKind::FontWeight => "font weight".into(),
        FieldKind::Padding => "padding".into(),
        FieldKind::StringList => "list of text".into(),
        FieldKind::StringMap => "names and values".into(),
        FieldKind::Palette => "16 colors".into(),
        FieldKind::Theme => "theme".into(),
        FieldKind::ProfileName => "profile".into(),
        FieldKind::Profiles => "list of profiles".into(),
    }
}

/// The default, unless it's a long or nested value such as a font stack.
fn default_text(defaults: &Settings, field: &Field) -> String {
    let text: String = match defaults.get(field.key) {
        None | Some(Value::Object(_)) => return String::new(),
        Some(Value::Array(list)) if !list.is_empty() => return String::new(),
        // 13, not 13.0.
        Some(value) => value.to_string().trim_end_matches(".0").into(),
    };
    if text.len() > 32 { String::new() } else { text }
}

fn platform_note(field: &Field) -> String {
    let names: Vec<_> = field
        .platforms
        .iter()
        .map(|p| match p {
            Platform::Macos => "macOS",
            Platform::Linux => "Linux",
            Platform::Windows => "Windows",
        })
        .collect();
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
            category: f.category.label(),
            key: f.key,
            label: f.label,
            r#type: type_name(f.kind),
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
