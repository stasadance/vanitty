//! Importing an existing Hyper config (hyper.json or a legacy .hyper.js).

use std::path::{Path, PathBuf};

use anyhow::{Context, bail};
use serde_json::{Map, Value};

use crate::hyper_js::parse_module_exports;
use crate::jsonc;
use crate::keymap::{UserBinding, from_hyper_keymaps};
use crate::settings::Settings;
use crate::theme::ThemeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HyperKind {
    /// Hyper 4's hyper.json.
    Json,
    /// The legacy .hyper.js.
    Js,
}

/// A Hyper config file found on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HyperFile {
    pub path: PathBuf,
    pub kind: HyperKind,
    pub contents: String,
}

/// Where Hyper keeps its config, most likely first: `hyper.json` (Hyper 4)
/// and `.hyper.js` (Hyper 3) in its app data folder, `$XDG_CONFIG_HOME/Hyper`
/// when set, then the pre-3.0 `~/.hyper.js`.
pub fn hyper_config_candidates(
    xdg: Option<&Path>,
    app_data: Option<&Path>,
    home: Option<&Path>,
) -> Vec<(PathBuf, HyperKind)> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(xdg) = xdg {
        dirs.push(xdg.join("Hyper"));
    }
    if let Some(app_data) = app_data {
        dirs.push(app_data.join("Hyper"));
    }
    // Earlier Vanitty looked for hyper.json here on macOS too.
    if let Some(home) = home {
        dirs.push(home.join(".config").join("Hyper"));
    }
    dirs.dedup();

    let mut candidates = Vec::new();
    for dir in &dirs {
        candidates.push((dir.join("hyper.json"), HyperKind::Json));
        candidates.push((dir.join(".hyper.js"), HyperKind::Js));
    }
    if let Some(xdg) = xdg {
        candidates.push((xdg.join("hyper").join(".hyper.js"), HyperKind::Js));
    }
    if let Some(home) = home {
        candidates.push((home.join(".hyper.js"), HyperKind::Js));
    }
    candidates
}

/// Finds an existing Hyper config to import from.
pub fn find_hyper_config() -> Option<HyperFile> {
    let xdg = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from);
    let app_data = dirs::config_dir();
    let home = std::env::home_dir();
    hyper_config_candidates(xdg.as_deref(), app_data.as_deref(), home.as_deref())
        .into_iter()
        .find_map(|(path, kind)| {
            let contents = std::fs::read_to_string(&path).ok()?;
            Some(HyperFile {
                path,
                kind,
                contents,
            })
        })
}

/// Hyper options that do nothing here (update channels, Electron and plugin plumbing).
const DROPPED: &[&str] = &[
    "updateChannel",
    "autoUpdatePlugins",
    "defaultSSHApp",
    "useConpty",
    "windowSize",
    "fontSmoothing",
];

/// A Hyper config converted to Vanitty's.
#[derive(Debug, Clone, PartialEq)]
pub struct Imported {
    pub from: PathBuf,
    pub settings: Settings,
    pub keybindings: Vec<UserBinding>,
    /// What didn't come across, for the user.
    pub notes: Vec<String>,
}

/// Converts a Hyper config. `.hyper.js` isn't run: its `module.exports`
/// object literal is read as data, and anything computed is skipped and
/// listed in the notes. Hyper theme plugins carry over when `themes` has a
/// theme of that name.
pub fn import_hyper(file: &HyperFile, themes: &ThemeSet) -> anyhow::Result<Imported> {
    let shown = file.path.display();
    let mut notes = Vec::new();
    let hyper = match file.kind {
        HyperKind::Json => jsonc::parse(&file.contents).with_context(|| format!("{shown}"))?,
        HyperKind::Js => {
            let parsed =
                parse_module_exports(&file.contents).with_context(|| format!("{shown}"))?;
            if !parsed.skipped.is_empty() {
                notes.push(format!(
                    "Skipped options in {shown} that are code rather than plain values: {}. Set them in Settings.",
                    parsed.skipped.join(", ")
                ));
            }
            parsed.value
        }
    };
    let Value::Object(hyper) = hyper else {
        bail!("{shown} doesn't hold a config object");
    };

    let mut config = match hyper.get("config") {
        Some(Value::Object(config)) => config.clone(),
        _ => Map::new(),
    };
    for key in DROPPED {
        config.remove(*key);
    }

    let plugins = string_list(hyper.get("plugins"));
    if !plugins.is_empty() {
        let (matched, other): (Vec<String>, Vec<String>) = plugins
            .into_iter()
            .partition(|p| themes.find_hyper(p).is_some());
        config.insert("themes".into(), Value::from(matched));
        if !other.is_empty() {
            notes.push(format!(
                "Skipped Hyper plugins: {}. Hyper plugins don't run in Vanitty; many of them are built in.",
                other.join(", ")
            ));
        }
    }
    let local = string_list(hyper.get("localPlugins"));
    if !local.is_empty() {
        notes.push(format!(
            "Skipped local Hyper plugins: {}.",
            local.join(", ")
        ));
    }

    let (settings, errors) = Settings::from_value(&Value::Object(config));
    notes.extend(errors.into_iter().map(|e| format!("Skipped {e}")));
    let keybindings = match hyper.get("keymaps") {
        Some(Value::Object(keymaps)) => from_hyper_keymaps(keymaps),
        _ => Vec::new(),
    };
    Ok(Imported {
        from: file.path.clone(),
        settings,
        keybindings,
        notes,
    })
}

fn string_list(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map_or_else(Vec::new, |items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keymap::{Command, Keymap, Platform};
    use crate::theme::Theme;
    use crate::types::CursorShape;

    fn paths(candidates: Vec<(PathBuf, HyperKind)>) -> Vec<PathBuf> {
        candidates.into_iter().map(|(path, _)| path).collect()
    }

    #[test]
    fn hyper_config_on_macos_is_in_application_support() {
        let home = PathBuf::from("/Users/me");
        let app_data = home.join("Library/Application Support");
        let found = paths(hyper_config_candidates(None, Some(&app_data), Some(&home)));
        assert_eq!(found[0], app_data.join("Hyper/hyper.json"));
        assert_eq!(found[1], app_data.join("Hyper/.hyper.js"));
        assert_eq!(found.last(), Some(&home.join(".hyper.js")));
    }

    #[test]
    fn hyper_config_on_linux_is_in_dot_config() {
        let home = PathBuf::from("/home/me");
        let found = paths(hyper_config_candidates(
            None,
            Some(&home.join(".config")),
            Some(&home),
        ));
        assert_eq!(
            found,
            vec![
                home.join(".config/Hyper/hyper.json"),
                home.join(".config/Hyper/.hyper.js"),
                home.join(".hyper.js"),
            ]
        );
    }

    #[test]
    fn hyper_config_prefers_xdg_config_home() {
        let home = PathBuf::from("/home/me");
        let xdg = PathBuf::from("/xdg");
        let found = paths(hyper_config_candidates(
            Some(&xdg),
            Some(&home.join(".config")),
            Some(&home),
        ));
        assert_eq!(found[0], xdg.join("Hyper/hyper.json"));
        assert!(found.contains(&xdg.join("hyper/.hyper.js")));
    }

    #[test]
    fn hyper_config_on_windows_is_in_appdata() {
        let home = PathBuf::from(r"C:\Users\me");
        let app_data = home.join(r"AppData\Roaming");
        let found = paths(hyper_config_candidates(None, Some(&app_data), Some(&home)));
        assert_eq!(found[1], app_data.join("Hyper").join(".hyper.js"));
        assert_eq!(found.last(), Some(&home.join(".hyper.js")));
    }

    fn themes_with_snazzy() -> ThemeSet {
        let mut set = ThemeSet::builtin();
        set.insert(Theme::parse("snazzy", r##"{"backgroundColor": "#282a36"}"##, true).unwrap());
        set
    }

    #[test]
    fn imports_hyper_js() {
        let file = HyperFile {
            path: PathBuf::from("/home/me/.hyper.js"),
            kind: HyperKind::Js,
            contents: r"
                module.exports = {
                  config: {
                    updateChannel: 'stable',
                    fontSize: 15,
                    cursorShape: 'BEAM',
                    shell: process.env.SHELL,
                    css: `.x {}`,
                    padding: '10px',
                    windowSize: [540, 380],
                  },
                  plugins: ['hyper-snazzy@1.3.0', 'hypercwd'],
                  localPlugins: ['mine'],
                  keymaps: { 'tab:new': 'ctrl+t' },
                };
            "
            .into(),
        };
        let imported = import_hyper(&file, &themes_with_snazzy()).unwrap();
        let s = &imported.settings;
        assert!((s.term.font_size - 15.0).abs() < f64::EPSILON);
        assert_eq!(s.term.cursor_shape, CursorShape::Beam);
        assert_eq!(s.term.shell, "");
        assert_eq!(s.term.padding.to_string(), "10px");
        assert_eq!(s.extra.get("css"), Some(&Value::from(".x {}")));
        assert!(!s.extra.contains_key("updateChannel"));
        assert!(!s.extra.contains_key("windowSize"));
        assert_eq!(s.themes, vec!["hyper-snazzy@1.3.0"]);
        assert_eq!(imported.notes.len(), 3, "{:?}", imported.notes);
        assert!(imported.notes[0].contains("config.shell"));
        let map = Keymap::build(Platform::Linux, &imported.keybindings);
        assert_eq!(map.get("ctrl+t"), Some(&Command::parse("tab:new")));
        assert_eq!(map.get("ctrl+shift+t"), None);
        let (resolved, errors) = s.resolve(&themes_with_snazzy(), &[]);
        assert_eq!(errors, Vec::<String>::new());
        assert_eq!(resolved.term.background_color.to_string(), "#282a36");
    }

    #[test]
    fn imports_hyper_json() {
        let file = HyperFile {
            path: PathBuf::from("hyper.json"),
            kind: HyperKind::Json,
            contents: r#"{
                // comment
                "config": { "fontSize": "huge", "copyOnSelect": true, },
                "keymaps": { "tab:jump:prefix": "alt" },
            }"#
            .into(),
        };
        let imported = import_hyper(&file, &ThemeSet::builtin()).unwrap();
        assert!(imported.settings.term.copy_on_select);
        assert_eq!(imported.notes.len(), 1);
        let map = Keymap::build(Platform::Linux, &imported.keybindings);
        assert_eq!(map.get("alt+2"), Some(&Command::parse("tab:jump:2")));
    }
}
