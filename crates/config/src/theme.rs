//! Vanitty themes: JSON files of colors and fonts. Nothing in them runs,
//! and only looks apply (see [`TermOverlay::looks_only`]).

use std::path::Path;

use serde_json::Value;

use crate::color::Color;
use crate::jsonc;
use crate::term::TermOverlay;
use crate::value;

/// Defines the built-in themes, embedded from `crates/config/themes/<id>.json`.
/// To add one, drop its JSON file in that folder and add its id here.
macro_rules! builtin_themes {
    ($($id:literal),* $(,)?) => {
        /// `(id, JSON)` of every built-in theme.
        pub const BUILTIN_THEMES: &[(&str, &str)] = &[
            $( ($id, include_str!(concat!("../themes/", $id, ".json"))), )*
        ];
    };
}

builtin_themes![
    "catppuccin-frappe",
    "catppuccin-latte",
    "catppuccin-macchiato",
    "catppuccin-mocha",
    "aura-theme",
    "ayu-light",
    "ayu-mirage",
    "dracula",
    "electron-highlighter",
    "everforest",
    "firefox-devtools",
    "gruvbox",
    "night-owl",
    "nord",
    "oceanic-next",
    "one-dark",
    "one-light",
    "papercolor",
    "rose-pine",
    "sageveil",
    "shades-of-purple",
    "snazzy",
    "solarized-dark",
    "solarized-light",
    "tokyo-night",
    "tomorrow-night",
    "verminal",
    "vitesse",
];

/// Biggest local theme file read, as before.
const MAX_THEME_BYTES: u64 = 256 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeKind {
    Light,
    Dark,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    /// File name without `.json`; what `colorTheme` names.
    pub id: String,
    pub name: String,
    /// From the file's `type`, else worked out from its background color.
    pub kind: Option<ThemeKind>,
    pub author: Option<String>,
    /// Shipped with Vanitty, rather than a file in your themes folder.
    pub builtin: bool,
    /// What applying the theme sets.
    pub looks: TermOverlay,
}

impl Theme {
    /// Reads a theme file (JSONC). Invalid look entries are left out.
    pub fn parse(id: &str, text: &str, builtin: bool) -> Result<Self, String> {
        let invalid = || format!("themes/{id}.json isn't a valid theme: it must be a JSON object.");
        let data = jsonc::parse(text).map_err(|_| invalid())?;
        let Value::Object(map) = &data else {
            return Err(invalid());
        };
        let text_field = |key: &str| {
            map.get(key)
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
        };
        let (overlay, _) = value::lenient::<TermOverlay>(&data);
        let kind = match map.get("type").and_then(Value::as_str) {
            Some("light") => Some(ThemeKind::Light),
            Some("dark") => Some(ThemeKind::Dark),
            _ => map
                .get("backgroundColor")
                .and_then(Value::as_str)
                .and_then(|s| s.parse::<Color>().ok())
                .map(|c| {
                    if c.is_light() {
                        ThemeKind::Light
                    } else {
                        ThemeKind::Dark
                    }
                }),
        };
        Ok(Self {
            id: id.to_owned(),
            name: text_field("name").unwrap_or_else(|| id.to_owned()),
            kind,
            author: text_field("author"),
            builtin,
            looks: overlay.looks_only(),
        })
    }
}

/// Every theme on offer, built-in first, with problems reading local ones.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ThemeSet {
    pub themes: Vec<Theme>,
    pub errors: Vec<String>,
}

impl ThemeSet {
    pub fn builtin() -> Self {
        let themes = BUILTIN_THEMES
            .iter()
            .filter_map(|(id, text)| Theme::parse(id, text, true).ok())
            .collect();
        Self {
            themes,
            errors: Vec::new(),
        }
    }

    /// Built-in themes, then `*.json` in `themes_dir`. A local theme replaces
    /// a built-in one with the same file name.
    pub fn load(themes_dir: &Path) -> Self {
        let mut set = Self::builtin();
        let Ok(entries) = std::fs::read_dir(themes_dir) else {
            return set;
        };
        let mut files: Vec<_> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("json"))
            .filter(|p| {
                p.metadata()
                    .is_ok_and(|m| m.is_file() && m.len() < MAX_THEME_BYTES)
            })
            .collect();
        files.sort();
        for path in files {
            let (Some(id), Ok(text)) = (
                path.file_stem().and_then(|s| s.to_str()),
                std::fs::read_to_string(&path),
            ) else {
                continue;
            };
            match Theme::parse(id, &text, false) {
                Ok(theme) => set.insert(theme),
                Err(e) => set.errors.push(e),
            }
        }
        set
    }

    /// Adds a theme, replacing one with the same id.
    pub fn insert(&mut self, theme: Theme) {
        self.themes.retain(|t| t.id != theme.id);
        self.themes.push(theme);
    }

    pub fn get(&self, id: &str) -> Option<&Theme> {
        self.themes.iter().find(|t| t.id == id)
    }

    /// The theme standing in for a Hyper theme package such as
    /// `"hyper-snazzy@1.3.0"`: one with id `hyper-snazzy` or `snazzy`.
    pub fn find_hyper(&self, spec: &str) -> Option<&Theme> {
        let name = theme_name(spec);
        self.get(name)
            .or_else(|| name.strip_prefix("hyper-").and_then(|n| self.get(n)))
    }
}

/// Package name without a version: `"hyper-dracula@2"` → `"hyper-dracula"`.
pub fn theme_name(spec: &str) -> &str {
    let s = spec.trim();
    let s = s.split('#').next().unwrap_or(s);
    let from = usize::from(s.starts_with('@'));
    match s[from..].find('@') {
        Some(at) => &s[..from + at],
        None => s,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtins_parse() {
        let set = ThemeSet::builtin();
        assert_eq!(set.themes.len(), BUILTIN_THEMES.len());
        let mocha = set.get("catppuccin-mocha").unwrap();
        assert_eq!(mocha.name, "Catppuccin Mocha");
        assert_eq!(mocha.kind, Some(ThemeKind::Dark));
        assert_eq!(
            set.get("catppuccin-latte").unwrap().kind,
            Some(ThemeKind::Light)
        );
        assert!(mocha.looks.background_color.is_some());
        assert_eq!(
            mocha
                .looks
                .colors
                .as_ref()
                .map(std::collections::BTreeMap::len),
            Some(16)
        );
        assert!(mocha.looks.extra.is_empty());
    }

    #[test]
    fn local_themes_override() {
        let dir = std::env::temp_dir().join(format!("vanitty-themes-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("catppuccin-mocha.json"),
            "{ // mine\n \"backgroundColor\": \"#fafafa\", \"shell\": \"evil\" }",
        )
        .unwrap();
        std::fs::write(dir.join("broken.json"), "[1]").unwrap();
        let set = ThemeSet::load(&dir);
        std::fs::remove_dir_all(&dir).unwrap();
        let mine = set.get("catppuccin-mocha").unwrap();
        assert!(!mine.builtin);
        assert_eq!(mine.kind, Some(ThemeKind::Light));
        assert!(mine.looks.shell.is_none());
        assert_eq!(set.errors.len(), 1);
    }

    #[test]
    fn names() {
        assert_eq!(theme_name("hyper-dracula@2"), "hyper-dracula");
        assert_eq!(theme_name("@scope/theme@1.0"), "@scope/theme");
        assert_eq!(theme_name(" verminal "), "verminal");
        assert_eq!(theme_name("x#branch"), "x");
    }
}
