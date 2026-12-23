//! The config directory and the files in it.

use std::io::Write as _;
use std::path::{Path, PathBuf};

use anyhow::{Context, anyhow, bail};
use serde::Serialize;

use crate::files::{Access, write_atomic};
use crate::hyper::{Imported, find_hyper_config, import_hyper};
use crate::jsonc;
use crate::keymap::{UserBinding, user_bindings_from_value};
use crate::settings::Settings;
use crate::theme::ThemeSet;

pub const SETTINGS: &str = "settings.json";
pub const KEYBINDINGS: &str = "keybindings.json";
pub const SETTINGS_BACKUP: &str = "settings.backup.json";
pub const THEMES_DIR: &str = "themes";

/// `$XDG_CONFIG_HOME/vanitty`, else `~/.config/vanitty` on macOS and Linux,
/// and `%APPDATA%\Vanitty` on Windows. Same layout rules as Hyper.
pub fn config_dir() -> PathBuf {
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(xdg).join("vanitty");
    }
    if cfg!(windows) {
        dirs::config_dir().unwrap_or_default().join("Vanitty")
    } else {
        std::env::home_dir()
            .unwrap_or_default()
            .join(".config")
            .join("vanitty")
    }
}

/// A value read from a file, with problems that didn't stop it loading.
#[derive(Debug, Clone, PartialEq)]
pub struct Loaded<T> {
    pub value: T,
    pub errors: Vec<String>,
}

/// The config directory. Use [`ConfigDir::locate`] for the real one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigDir {
    path: PathBuf,
}

impl ConfigDir {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// The user's config directory (see [`config_dir`]).
    pub fn locate() -> Self {
        Self::new(config_dir())
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// A plain file name inside the directory; anything else is refused.
    pub fn file(&self, name: &str) -> anyhow::Result<PathBuf> {
        if name.is_empty() || name.contains(['/', '\\']) || name.starts_with('.') {
            bail!("invalid config file name: {name}");
        }
        Ok(self.path.join(name))
    }

    pub fn settings_path(&self) -> PathBuf {
        self.path.join(SETTINGS)
    }

    pub fn keybindings_path(&self) -> PathBuf {
        self.path.join(KEYBINDINGS)
    }

    pub fn themes_path(&self) -> PathBuf {
        self.path.join(THEMES_DIR)
    }

    /// A file's contents; `None` when it doesn't exist.
    pub fn read(&self, name: &str) -> anyhow::Result<Option<String>> {
        let path = self.file(name)?;
        match std::fs::read_to_string(&path) {
            Ok(s) => Ok(Some(s)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(anyhow!("{}: {e}", path.display())),
        }
    }

    /// Replaces a file in one step.
    pub fn write(&self, name: &str, contents: &str) -> anyhow::Result<()> {
        let path = self.file(name)?;
        write_atomic(&path, contents.as_bytes(), Access::Keep)
            .with_context(|| format!("{}", path.display()))
    }

    /// Copies a file that can't be read as settings to `<name>.broken.json`,
    /// or `<name>.broken-2.json` and so on when that is taken, and returns
    /// where. Call it before writing over such a file. A copy that is already
    /// there is used again.
    pub fn back_up(&self, name: &str) -> anyhow::Result<PathBuf> {
        let path = self.file(name)?;
        let stem = name.strip_suffix(".json").unwrap_or(name);
        let result = (|| {
            let contents = std::fs::read(&path)?;
            for number in 1.. {
                let copy = match number {
                    1 => self.path.join(format!("{stem}.broken.json")),
                    _ => self.path.join(format!("{stem}.broken-{number}.json")),
                };
                match std::fs::File::create_new(&copy) {
                    Ok(mut file) => {
                        file.write_all(&contents)?;
                        file.sync_all()?;
                        return Ok(copy);
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                        if std::fs::read(&copy).is_ok_and(|earlier| earlier == contents) {
                            return Ok(copy);
                        }
                    }
                    Err(e) => return Err(e),
                }
            }
            Err(std::io::ErrorKind::AlreadyExists.into())
        })();
        result.with_context(|| format!("{}", path.display()))
    }

    fn write_json(&self, name: &str, value: &impl Serialize) -> anyhow::Result<()> {
        let mut text = serde_json::to_string_pretty(value)?;
        text.push('\n');
        self.write(name, &text)
    }

    /// Reads a JSONC file. A syntax error is an `Err`, so callers can keep
    /// the last good values.
    fn read_jsonc(&self, name: &str) -> anyhow::Result<Option<serde_json::Value>> {
        let Some(text) = self.read(name)? else {
            return Ok(None);
        };
        if text.trim().is_empty() {
            return Ok(None);
        }
        jsonc::parse(&text)
            .map(Some)
            .map_err(|e| anyhow!("{name} line {}: {}", e.line, e.message))
    }

    /// settings.json, or defaults when it's missing. Invalid entries use
    /// their defaults and are listed in `errors`.
    pub fn load_settings(&self) -> anyhow::Result<Loaded<Settings>> {
        let Some(value) = self.read_jsonc(SETTINGS)? else {
            return Ok(Loaded {
                value: Settings::default(),
                errors: Vec::new(),
            });
        };
        let (settings, errors) = Settings::from_value(&value);
        Ok(Loaded {
            value: settings,
            errors: errors
                .into_iter()
                .map(|e| format!("{SETTINGS}: {e}. Using the default."))
                .collect(),
        })
    }

    /// Writes settings.json: only what differs from the defaults.
    pub fn save_settings(&self, settings: &Settings) -> anyhow::Result<()> {
        self.write_json(SETTINGS, &settings.to_file_value())
    }

    /// keybindings.json's entries, or none when it's missing.
    pub fn load_keybindings(&self) -> anyhow::Result<Vec<UserBinding>> {
        match self.read_jsonc(KEYBINDINGS)? {
            Some(value) => user_bindings_from_value(&value).map_err(|e| anyhow!(e)),
            None => Ok(Vec::new()),
        }
    }

    pub fn save_keybindings(&self, bindings: &[UserBinding]) -> anyhow::Result<()> {
        self.write_json(KEYBINDINGS, &bindings)
    }

    /// Built-in themes and the ones in the themes folder.
    pub fn load_themes(&self) -> ThemeSet {
        ThemeSet::load(&self.themes_path())
    }

    /// On first run (no settings.json), imports Hyper's config if there is
    /// one, else writes empty settings so this happens once. Returns notes
    /// for the user.
    pub fn first_run(&self, themes: &ThemeSet) -> anyhow::Result<Vec<String>> {
        if self.read(SETTINGS)?.is_some() {
            return Ok(Vec::new());
        }
        let mut notes = Vec::new();
        match find_hyper_config().map(|file| import_hyper(&file, themes)) {
            Some(Ok(imported)) => {
                self.save_settings(&imported.settings)?;
                if self.read(KEYBINDINGS)?.is_none() {
                    self.save_keybindings(&imported.keybindings)?;
                }
                notes.push(format!(
                    "Imported your Hyper config from {}.",
                    imported.from.display()
                ));
                notes.extend(imported.notes);
            }
            Some(Err(e)) => {
                notes.push(format!("Couldn't import your Hyper config: {e:#}"));
                self.save_settings(&Settings::default())?;
            }
            None => self.save_settings(&Settings::default())?,
        }
        Ok(notes)
    }

    /// Writes an import, backing up the current settings.json.
    pub fn apply_import(&self, imported: &Imported) -> anyhow::Result<()> {
        if let Some(current) = self.read(SETTINGS)? {
            self.write(SETTINGS_BACKUP, &current)?;
        }
        self.save_settings(&imported.settings)?;
        self.save_keybindings(&imported.keybindings)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::types::CursorShape;

    #[test]
    fn file_names_are_plain() {
        let dir = ConfigDir::new("/x");
        assert!(dir.file("settings.json").is_ok());
        for bad in ["", "../x", "a/b", "a\\b", ".hidden"] {
            assert!(dir.file(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn loads_jsonc_settings_and_saves_minimal_json() {
        let temp = tempfile::tempdir().unwrap();
        let dir = ConfigDir::new(temp.path());
        assert_eq!(dir.load_settings().unwrap().value, Settings::default());
        std::fs::write(
            dir.settings_path(),
            r#"{
  "$schema": "./settings.schema.json",
  // Every option is listed with its description in settings.schema.json.
  "fontSize": 13,
  "cursorShape": "UNDERLINE", /* inline */
  "padding": "12px 14px",
  "fontSize": "oops",
  "termCSS": "x",
  "themes": [],
}
"#,
        )
        .unwrap();
        let loaded = dir.load_settings().unwrap();
        assert_eq!(loaded.value.term.cursor_shape, CursorShape::Underline);
        assert_eq!(loaded.errors.len(), 1, "{:?}", loaded.errors);
        dir.save_settings(&loaded.value).unwrap();
        let text = std::fs::read_to_string(dir.settings_path()).unwrap();
        let saved: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(saved, json!({"cursorShape": "UNDERLINE", "termCSS": "x"}));
        assert_eq!(dir.load_settings().unwrap().value, loaded.value);

        std::fs::write(dir.settings_path(), "{\n  \"a\": 1\n  \"b\": 2\n}").unwrap();
        let err = dir.load_settings().unwrap_err().to_string();
        assert!(
            err.starts_with("settings.json line 2: Expected comma"),
            "{err}"
        );
    }

    #[test]
    fn keybindings_round_trip() {
        let temp = tempfile::tempdir().unwrap();
        let dir = ConfigDir::new(temp.path());
        assert_eq!(dir.load_keybindings().unwrap(), vec![]);
        let bindings = vec![
            UserBinding::new("ctrl+t", "tab:new"),
            UserBinding::new("", "-tab:prev"),
        ];
        dir.save_keybindings(&bindings).unwrap();
        assert_eq!(dir.load_keybindings().unwrap(), bindings);
        std::fs::write(dir.keybindings_path(), "// c\n[\n]\n").unwrap();
        assert_eq!(dir.load_keybindings().unwrap(), vec![]);
        std::fs::write(dir.keybindings_path(), "{}").unwrap();
        assert!(dir.load_keybindings().is_err());
    }

    #[test]
    fn broken_files_are_backed_up_once_each() {
        let temp = tempfile::tempdir().unwrap();
        let dir = ConfigDir::new(temp.path());
        assert!(dir.back_up(SETTINGS).is_err());
        let back_up = |contents: &[u8]| {
            std::fs::write(dir.settings_path(), contents).unwrap();
            let copy = dir.back_up(SETTINGS).unwrap();
            assert_eq!(std::fs::read(&copy).unwrap(), contents);
            copy.file_name().unwrap().to_str().unwrap().to_owned()
        };
        assert_eq!(back_up(b"{ \xff"), "settings.broken.json");
        assert_eq!(back_up(b"{ other"), "settings.broken-2.json");
        assert_eq!(back_up(b"{ \xff"), "settings.broken.json");
        assert_eq!(back_up(b"{ other"), "settings.broken-2.json");
    }
}
