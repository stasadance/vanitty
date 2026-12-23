//! What the user's files hold, so changes made to them outside Vanitty are
//! taken in rather than written over.

use std::collections::BTreeSet;

use serde_json::{Map, Value};
use vanitty_config::storage::{KEYBINDINGS, SETTINGS};
use vanitty_config::{ConfigDir, Loaded, Settings, UserBinding};

/// A value the config folder keeps in a file of its own.
pub trait Stored: Clone + PartialEq + Default {
    const FILE: &'static str;

    fn load(dir: &ConfigDir) -> anyhow::Result<Loaded<Self>>;
    fn save(&self, dir: &ConfigDir) -> anyhow::Result<()>;
    /// `theirs` with the changes that turned `base` into `ours`.
    fn merge(base: &Self, ours: &Self, theirs: Self) -> Self;
}

impl Stored for Settings {
    const FILE: &'static str = SETTINGS;

    fn load(dir: &ConfigDir) -> anyhow::Result<Loaded<Self>> {
        dir.load_settings()
    }

    fn save(&self, dir: &ConfigDir) -> anyhow::Result<()> {
        dir.save_settings(self)
    }

    fn merge(base: &Self, ours: &Self, theirs: Self) -> Self {
        if ours == base {
            return theirs;
        }
        let [base, mut ours, mut merged] = [base, ours, &theirs].map(as_map);
        let keys: BTreeSet<String> = base.keys().chain(ours.keys()).cloned().collect();
        for key in keys {
            let own = ours.remove(&key);
            if own.as_ref() == base.get(&key) {
                continue;
            }
            match own {
                Some(value) => merged.insert(key, value),
                None => merged.remove(&key),
            };
        }
        Self::from_value(&Value::Object(merged)).0
    }
}

fn as_map(settings: &Settings) -> Map<String, Value> {
    match settings.to_value() {
        Value::Object(map) => map,
        _ => Map::new(),
    }
}

impl Stored for Vec<UserBinding> {
    const FILE: &'static str = KEYBINDINGS;

    fn load(dir: &ConfigDir) -> anyhow::Result<Loaded<Self>> {
        dir.load_keybindings().map(|value| Loaded {
            value,
            errors: Vec::new(),
        })
    }

    fn save(&self, dir: &ConfigDir) -> anyhow::Result<()> {
        dir.save_keybindings(self)
    }

    fn merge(base: &Self, ours: &Self, mut theirs: Self) -> Self {
        theirs.retain(|binding| ours.contains(binding) || !base.contains(binding));
        for binding in ours {
            if !base.contains(binding) && !theirs.contains(binding) {
                theirs.push(binding.clone());
            }
        }
        theirs
    }
}

/// A file as it was last read or written.
pub struct OnDisk<T> {
    value: T,
    /// None when there's no such file.
    bytes: Option<Vec<u8>>,
    /// Holds something `value` lacks because it couldn't be read. It must be
    /// kept before the file is written over.
    is_broken: bool,
}

impl<T: Stored> OnDisk<T> {
    /// Reads the file, with defaults for what can't be read.
    pub fn load(dir: &ConfigDir, notes: &mut Vec<String>) -> Self {
        let bytes = bytes_of::<T>(dir);
        let (value, is_broken) = match T::load(dir) {
            Ok(loaded) => {
                let is_broken = !loaded.errors.is_empty();
                notes.extend(loaded.errors);
                (loaded.value, is_broken)
            }
            Err(error) => {
                notes.push(format!("{error:#}"));
                (T::default(), true)
            }
        };
        Self {
            value,
            bytes,
            is_broken,
        }
    }

    pub fn value(&self) -> &T {
        &self.value
    }

    /// Takes changes made to the file into `ours`. Returns whether that
    /// changed `ours`. A file that's gone or can't be read changes nothing.
    pub fn refresh(&mut self, dir: &ConfigDir, ours: &mut T, notes: &mut Vec<String>) -> bool {
        let bytes = bytes_of::<T>(dir);
        if bytes == self.bytes {
            return false;
        }
        if bytes.is_none() {
            self.bytes = None;
            self.is_broken &= dir.file(T::FILE).is_ok_and(|file| file.exists());
            return false;
        }
        if let Err(error) = T::load(dir) {
            notes.push(format!("{error:#}"));
            self.bytes = bytes;
            self.is_broken = true;
            return false;
        }
        let found = Self::load(dir, notes);
        let merged = T::merge(&self.value, ours, found.value.clone());
        *self = found;
        let is_changed = merged != *ours;
        *ours = merged;
        is_changed
    }

    /// Copies a file that couldn't be read before it's written over.
    pub fn keep_broken(&mut self, dir: &ConfigDir, notes: &mut Vec<String>) -> anyhow::Result<()> {
        if self.is_broken {
            let copy = dir.back_up(T::FILE)?;
            notes.push(format!(
                "{} had mistakes in it, so the old one was kept as {}.",
                T::FILE,
                copy.display()
            ));
            self.is_broken = false;
        }
        Ok(())
    }

    /// Writes `ours`, unless the file already says so.
    pub fn save(
        &mut self,
        dir: &ConfigDir,
        ours: &T,
        notes: &mut Vec<String>,
    ) -> anyhow::Result<()> {
        if *ours == self.value {
            return Ok(());
        }
        self.keep_broken(dir, notes)?;
        ours.save(dir)?;
        self.value = ours.clone();
        self.bytes = bytes_of::<T>(dir);
        Ok(())
    }
}

/// None also when the file can't be opened; loading it then says why.
fn bytes_of<T: Stored>(dir: &ConfigDir) -> Option<Vec<u8>> {
    std::fs::read(dir.file(T::FILE).ok()?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_changed_on_both_sides_merge() {
        let base = Settings::default();
        let mut ours = base.clone();
        ours.term.font_size = 20.;
        let mut theirs = base.clone();
        theirs.term.font_size = 9.;
        theirs.term.scrollback = 5;
        let merged = Settings::merge(&base, &ours, theirs.clone());
        assert!((merged.term.font_size - 20.).abs() < f64::EPSILON);
        assert_eq!(merged.term.scrollback, 5);
        assert_eq!(Settings::merge(&base, &base, theirs.clone()), theirs);
    }

    #[test]
    fn keybindings_changed_on_both_sides_merge() {
        let key = |key: &str| UserBinding::new(key, "tab:new");
        let base = vec![key("a"), key("b")];
        let ours = vec![key("b"), key("c")];
        let theirs = vec![key("a"), key("b"), key("d")];
        let merged = Vec::merge(&base, &ours, theirs);
        assert_eq!(merged, [key("b"), key("d"), key("c")]);
    }
}
