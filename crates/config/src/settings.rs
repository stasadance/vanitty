//! The whole of settings.json.

use std::collections::BTreeSet;
use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::term::{TermConfig, TermOverlay};
use crate::theme::ThemeSet;
use crate::types::{Visibility, WindowControls};
use crate::value;

/// A named set of overrides, picked from the new tab menu.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub name: String,
    /// A preset icon name or any Nerd Font glyph; guessed from the shell when unset.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    pub config: TermOverlay,
}

impl Profile {
    pub fn named(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }
}

/// Everything in settings.json. Key names match what Vanitty always used,
/// so existing files load unchanged. Keys only the old webview build used
/// (`css`, `termCSS`, `webGLRenderer`, `plugins`, `localPlugins`) and any
/// unknown keys are kept in `extra` and written back untouched.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[allow(clippy::struct_excessive_bools)] // mirrors the JSON file
pub struct Settings {
    #[serde(flatten)]
    pub term: TermConfig,
    pub show_hamburger_menu: Visibility,
    pub show_window_controls: WindowControls,
    pub border_radius: f64,
    #[serde(rename = "preserveCWD")]
    pub preserve_cwd: bool,
    pub disable_auto_updates: bool,
    pub restore_session: bool,
    pub restore_pane_history: bool,
    pub default_profile: String,
    pub profiles: Vec<Profile>,
    /// A Vanitty theme id: built in, or a JSON file in the `themes` folder.
    pub color_theme: String,
    /// Hyper theme names, applied in order when a theme with that id exists.
    pub themes: Vec<String>,
    /// Keys such as `backgroundColor` or `colors.red` whose values apply on
    /// top of the theme. Without it the theme wins, as it always has.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub over_theme: BTreeSet<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// The profile there is from the start. It runs the system's own shell.
pub const SYSTEM_SHELL: &str = "System shell";
/// What earlier versions called it.
const OLD_SYSTEM_SHELL: &str = "default";

impl Default for Settings {
    fn default() -> Self {
        Self {
            term: TermConfig::default(),
            show_hamburger_menu: Visibility::Auto,
            show_window_controls: WindowControls::Auto,
            border_radius: 10.0,
            preserve_cwd: true,
            disable_auto_updates: false,
            restore_session: false,
            restore_pane_history: true,
            default_profile: SYSTEM_SHELL.to_owned(),
            profiles: vec![Profile::named(SYSTEM_SHELL)],
            color_theme: String::new(),
            themes: Vec::new(),
            over_theme: BTreeSet::new(),
            extra: Map::new(),
        }
    }
}

/// Why [`Settings::set`] refused a value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetError {
    pub key: String,
    pub message: String,
}

impl fmt::Display for SetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.key, self.message)
    }
}

impl std::error::Error for SetError {}

impl Settings {
    /// Reads a parsed settings.json. Invalid entries fall back to their
    /// defaults and are described in the returned messages.
    pub fn from_value(user: &Value) -> (Self, Vec<String>) {
        let mut user = user.clone();
        if let Value::Object(map) = &mut user {
            map.remove("$schema");
        }
        let (mut settings, errors): (Self, _) = value::lenient(&user);
        settings.rename_old_default();
        (settings, errors)
    }

    /// Gives the profile earlier versions called "default" its new name.
    /// One with a shell of its own is the user's, and stays.
    fn rename_old_default(&mut self) {
        let old = self
            .profiles
            .iter()
            .position(|p| p.name == OLD_SYSTEM_SHELL && p.config.shell.is_none());
        if let Some(index) = old {
            // Stays as it is when the new name is taken.
            let _ = self.rename_profile(index, SYSTEM_SHELL);
        }
        // The file leaves out a default profile with the built-in name.
        let has = |name| self.profiles.iter().any(|p| p.name == name);
        if self.default_profile == SYSTEM_SHELL && !has(SYSTEM_SHELL) && has(OLD_SYSTEM_SHELL) {
            OLD_SYSTEM_SHELL.clone_into(&mut self.default_profile);
        }
    }

    /// The full settings as JSON.
    pub fn to_value(&self) -> Value {
        serde_json::to_value(self).unwrap_or(Value::Null)
    }

    /// Only what differs from the defaults: what settings.json stores.
    pub fn to_file_value(&self) -> Value {
        value::diff(&self.to_value(), &Self::default().to_value())
            .unwrap_or_else(|| Value::Object(Map::new()))
    }

    /// The value at a dotted key such as `"fontSize"`, `"colors.red"`,
    /// `"modifierKeys.altIsMeta"` or `"profiles.0.config.shell"`.
    pub fn get(&self, key: &str) -> Option<Value> {
        value::get_path(&self.to_value(), key).cloned()
    }

    /// Sets a dotted key. Nothing changes when the value doesn't fit.
    pub fn set(&mut self, key: &str, new: Value) -> Result<(), SetError> {
        let error = |message: String| SetError {
            key: key.to_owned(),
            message,
        };
        let mut root = self.to_value();
        value::set_path(&mut root, key, new).map_err(error)?;
        *self = serde_json::from_value(root).map_err(|e| error(e.to_string()))?;
        Ok(())
    }

    /// Removes a dotted key, e.g. a profile's override or an env variable.
    pub fn remove(&mut self, key: &str) -> Result<(), SetError> {
        let mut root = self.to_value();
        value::remove_path(&mut root, key);
        *self = serde_json::from_value(root).map_err(|e| SetError {
            key: key.to_owned(),
            message: e.to_string(),
        })?;
        Ok(())
    }

    /// Puts a key back to its default; keys with no default are removed.
    pub fn reset(&mut self, key: &str) -> Result<(), SetError> {
        match Self::default().get(key) {
            Some(default) => self.set(key, default),
            None => self.remove(key),
        }
    }

    /// The id of the theme in effect. Hyper themes apply last, so they win.
    pub fn theme_id<'a>(&'a self, themes: &'a ThemeSet) -> &'a str {
        self.themes
            .iter()
            .rev()
            .find_map(|spec| themes.find_hyper(spec))
            .map_or(self.color_theme.as_str(), |theme| theme.id.as_str())
    }

    /// The looks named in `over_theme`, as an override.
    fn over_theme_looks(&self) -> TermOverlay {
        if self.over_theme.is_empty() {
            return TermOverlay::default();
        }
        let all = self.to_value();
        let mut looks = Value::Object(Map::new());
        for key in &self.over_theme {
            if let Some(v) = value::get_path(&all, key) {
                // The path was just read, so it can be written.
                let _ = value::set_path(&mut looks, key, v.clone());
            }
        }
        value::lenient::<TermOverlay>(&looks).0.looks_only()
    }

    /// The settings as they apply: themes applied, `detected` shells added
    /// as profiles unless one already has that name or shell, and a valid
    /// default profile.
    pub fn resolve(&self, themes: &ThemeSet, detected: &[Profile]) -> (Resolved, Vec<String>) {
        let mut errors = Vec::new();
        let mut term = self.term.clone();
        if !self.color_theme.is_empty() {
            match themes.get(&self.color_theme) {
                Some(theme) => term.apply(&theme.looks),
                None => errors.push(missing_theme(&self.color_theme)),
            }
        }
        for spec in self.themes.iter().filter(|s| !s.trim().is_empty()) {
            match themes.find_hyper(spec) {
                Some(theme) => term.apply(&theme.looks),
                None => errors.push(format!(
                    "Hyper theme \"{spec}\" isn't available. Hyper plugins don't run in Vanitty; pick a built-in theme instead."
                )),
            }
        }

        term.apply(&self.over_theme_looks());

        let mut profiles = if self.profiles.is_empty() {
            Self::default().profiles
        } else {
            self.profiles.clone()
        };
        for config in profiles.iter_mut().map(|p| &mut p.config) {
            let Some(id) = config.color_theme.clone() else {
                continue;
            };
            match themes.get(&id) {
                Some(theme) => config.fill_from(&theme.looks),
                None => errors.push(missing_theme(&id)),
            }
        }
        let is_taken = |profiles: &[Profile], d: &Profile| {
            profiles.iter().any(|p| {
                p.name.eq_ignore_ascii_case(&d.name)
                    || match (&p.config.shell, &d.config.shell) {
                        // One program starts every WSL system, so there the
                        // arguments tell them apart.
                        (Some(a), Some(b)) => {
                            a.eq_ignore_ascii_case(b)
                                && (!b.to_lowercase().ends_with("wsl.exe")
                                    || p.config.shell_args == d.config.shell_args)
                        }
                        _ => false,
                    }
            })
        };
        let extra: Vec<Profile> = detected
            .iter()
            .filter(|d| !is_taken(&profiles, d))
            .cloned()
            .collect();
        profiles.extend(extra);
        let default_profile = if profiles.iter().any(|p| p.name == self.default_profile) {
            self.default_profile.clone()
        } else {
            profiles[0].name.clone()
        };
        (
            Resolved {
                term,
                profiles,
                default_profile,
            },
            errors,
        )
    }
}

fn missing_theme(id: &str) -> String {
    format!("Theme \"{id}\" not found. Pick one in Settings › Appearance.")
}

/// Settings after themes and detected shells: what sessions use.
#[derive(Debug, Clone, PartialEq)]
pub struct Resolved {
    /// The base terminal options, with themes applied.
    pub term: TermConfig,
    /// Never empty.
    pub profiles: Vec<Profile>,
    /// Always names one of `profiles`.
    pub default_profile: String,
}

impl Resolved {
    /// The named profile, else the default one.
    pub fn profile(&self, name: Option<&str>) -> &Profile {
        let find = |n: &str| self.profiles.iter().find(|p| p.name == n);
        let old = |n: &str| {
            (n == OLD_SYSTEM_SHELL)
                .then(|| find(SYSTEM_SHELL))
                .flatten()
        };
        name.and_then(|n| find(n).or_else(|| old(n)))
            .or_else(|| find(&self.default_profile))
            .unwrap_or(&self.profiles[0])
    }

    /// Terminal options for a session of the named (or default) profile.
    pub fn profile_config(&self, name: Option<&str>) -> TermConfig {
        let mut term = self.term.clone();
        term.apply(&self.profile(name).config);
        term
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::types::{Bell, CursorShape, LinkModifier};

    #[test]
    fn defaults_round_trip() {
        let defaults = Settings::default();
        let value = defaults.to_value();
        let back: Settings = serde_json::from_value(value.clone()).unwrap();
        assert_eq!(back, defaults);
        assert_eq!(defaults.to_file_value(), json!({}));
        assert_eq!(value["cursorColor"], json!("rgba(248,28,229,0.8)"));
        assert_eq!(value["cursorAccentColor"], json!("#000"));
        assert_eq!(value["padding"], json!("12px 14px"));
        assert_eq!(value["bell"], json!(false));
        assert_eq!(value["bellSoundURL"], json!(null));
        assert_eq!(value["showWindowControls"], json!(""));
        assert_eq!(value["preserveCWD"], json!(true));
        assert_eq!(value["fontWeight"], json!("normal"));
        assert_eq!(value["shellArgs"], json!(["--login"]));
        assert_eq!(
            value["profiles"],
            json!([{"name": "System shell", "config": {}}])
        );
        assert_eq!(value["colors"]["lightCoral"], json!("#F08080"));
    }

    #[test]
    fn existing_file_loads_and_keeps_unknown_keys() {
        let user = json!({
            "$schema": "./settings.schema.json",
            "fontSize": 15,
            "cursorShape": "BEAM",
            "bell": "SOUND",
            "webLinksActivationKey": "ctrl",
            "colors": {"red": "#f00"},
            "css": ".x { color: red }",
            "webGLRenderer": false,
            "plugins": ["hyper-foo"],
            "modifierKeys": {"altIsMeta": true},
        });
        let (settings, errors) = Settings::from_value(&user);
        assert!(errors.is_empty(), "{errors:?}");
        assert!((settings.term.font_size - 15.0).abs() < f64::EPSILON);
        assert_eq!(settings.term.cursor_shape, CursorShape::Beam);
        assert_eq!(settings.term.bell, Bell::Sound);
        assert_eq!(settings.term.web_links_activation_key, LinkModifier::Ctrl);
        assert_eq!(
            settings.term.colors.get("blue").unwrap().to_string(),
            "#0A2FC4"
        );
        assert!(settings.term.modifier_keys.alt_is_meta);
        let saved = settings.to_file_value();
        assert_eq!(
            saved,
            json!({
                "fontSize": 15.0,
                "cursorShape": "BEAM",
                "bell": "SOUND",
                "webLinksActivationKey": "ctrl",
                "colors": {"red": "#f00"},
                "css": ".x { color: red }",
                "webGLRenderer": false,
                "plugins": ["hyper-foo"],
                "modifierKeys": {"altIsMeta": true},
            })
        );
        assert_eq!(Settings::from_value(&saved).0, settings);
    }

    #[test]
    fn invalid_entries_fall_back() {
        let (settings, errors) = Settings::from_value(&json!({
            "fontSize": "big",
            "cursorColor": "nope",
            "lineHeight": 1.2,
            "profiles": [{"name": "zsh", "config": {"shell": "zsh", "scrollback": -1}}],
        }));
        assert_eq!(errors.len(), 3, "{errors:?}");
        assert!((settings.term.font_size - 13.0).abs() < f64::EPSILON);
        assert!((settings.term.line_height - 1.2).abs() < f64::EPSILON);
        assert_eq!(settings.profiles[0].config.shell.as_deref(), Some("zsh"));
        assert_eq!(settings.profiles[0].config.scrollback, None);
    }

    #[test]
    fn get_set_reset() {
        let mut s = Settings::default();
        s.set("fontSize", json!(20)).unwrap();
        s.set("colors.red", json!("#abc")).unwrap();
        s.set("modifierKeys.altIsMeta", json!(true)).unwrap();
        s.set("profiles.0.config.fontSize", json!(9)).unwrap();
        s.set("env.FOO", json!("bar")).unwrap();
        assert!(s.set("cursorShape", json!("TRIANGLE")).is_err());
        assert!(s.set("scrollback", json!(-5)).is_err());
        assert_eq!(s.get("fontSize"), Some(json!(20.0)));
        assert_eq!(s.get("colors.red"), Some(json!("#abc")));
        assert_eq!(s.profiles[0].config.font_size, Some(9.0));
        s.reset("colors.red").unwrap();
        s.reset("profiles.0.config.fontSize").unwrap();
        s.reset("env.FOO").unwrap();
        s.reset("fontSize").unwrap();
        s.reset("modifierKeys").unwrap();
        assert_eq!(s, Settings::default());
    }

    #[test]
    fn profile_merge() {
        let (settings, _) = Settings::from_value(&json!({
            "fontSize": 14,
            "defaultProfile": "missing",
            "colors": {"red": "#111111"},
            "profiles": [
                {"name": "default", "config": {}},
                {"name": "fish", "config": {"shell": "/usr/bin/fish", "colors": {"green": "#222222"}, "fontSize": 18}},
            ],
        }));
        let detected = [
            Profile {
                name: "PowerShell".into(),
                icon: None,
                config: serde_json::from_value(json!({"shell": "pwsh.exe"})).unwrap(),
            },
            Profile {
                name: "Fish".into(),
                icon: None,
                config: TermOverlay::default(),
            },
        ];
        let (resolved, errors) = settings.resolve(&ThemeSet::builtin(), &detected);
        assert_eq!(errors, Vec::<String>::new());
        assert_eq!(resolved.default_profile, SYSTEM_SHELL);
        assert_eq!(resolved.profile(Some("default")).name, SYSTEM_SHELL);
        assert_eq!(
            resolved
                .profiles
                .iter()
                .map(|p| p.name.as_str())
                .collect::<Vec<_>>(),
            [SYSTEM_SHELL, "fish", "PowerShell"]
        );
        let fish = resolved.profile_config(Some("fish"));
        assert!((fish.font_size - 18.0).abs() < f64::EPSILON);
        assert_eq!(fish.shell, "/usr/bin/fish");
        assert_eq!(fish.colors.get("red").unwrap().to_string(), "#111111");
        assert_eq!(fish.colors.get("green").unwrap().to_string(), "#222222");
        let base = resolved.profile_config(None);
        assert!((base.font_size - 14.0).abs() < f64::EPSILON);
        assert_eq!(base.colors.get("green").unwrap().to_string(), "#1DC121");
    }

    #[test]
    fn earlier_default_profiles_get_the_new_name() {
        let (s, _) = Settings::from_value(&json!({
            "defaultProfile": "default",
            "profiles": [{"name": "default", "config": {}}],
        }));
        assert_eq!(s, Settings::default());
        let (s, _) = Settings::from_value(&json!({
            "profiles": [{"name": "Work"}, {"name": "default", "config": {"shell": "fish"}}],
        }));
        assert_eq!(
            (&*s.default_profile, &*s.profiles[1].name),
            ("default", "default")
        );
    }

    #[test]
    fn wsl_systems_stay_apart() {
        let wsl = |name: &str| Profile {
            name: name.into(),
            icon: None,
            config: serde_json::from_value(json!({
                "shell": "C:\\Windows\\System32\\wsl.exe",
                "shellArgs": ["-d", name],
            }))
            .unwrap(),
        };
        let found = [wsl("Ubuntu"), wsl("Ubuntu-22.04")];
        let mut s = Settings::default();
        s.add_profile(found[0].clone());
        let (resolved, _) = s.resolve(&ThemeSet::builtin(), &found);
        let names: Vec<_> = resolved.profiles.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, [SYSTEM_SHELL, "Ubuntu", "Ubuntu-22.04"]);
    }

    #[test]
    fn color_theme_applies_looks() {
        let (settings, _) = Settings::from_value(&json!({
            "colorTheme": "catppuccin-mocha",
            "backgroundColor": "#ffffff",
            "themes": ["hyper-unknown"],
        }));
        let (resolved, errors) = settings.resolve(&ThemeSet::builtin(), &[]);
        assert_eq!(errors.len(), 1);
        assert_eq!(resolved.term.background_color.to_string(), "#1e1e2e");
        assert_eq!(
            resolved.term.colors.get("red").unwrap().to_string(),
            "#f38ba8"
        );
        let (missing, errors) = Settings::from_value(&json!({"colorTheme": "nope"}))
            .0
            .resolve(&ThemeSet::builtin(), &[]);
        assert_eq!(errors.len(), 1);
        assert_eq!(missing.term, TermConfig::default());
    }
}
