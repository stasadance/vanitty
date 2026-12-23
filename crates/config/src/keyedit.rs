//! Editing keybindings command by command, for the settings GUI.

use crate::keymap::{
    Action, Command, Platform, UserBinding, normalize_key, resolve_bindings, user_bindings_for,
};

/// The bindings in effect, open to changes. [`KeyEditor::user_bindings`]
/// turns them back into what keybindings.json stores.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyEditor {
    platform: Platform,
    /// Canonical keys. Two commands may have the same one; the last wins.
    bindings: Vec<(String, Command)>,
}

fn bindings(platform: Platform, user: &[UserBinding]) -> Vec<(String, Command)> {
    let mut all: Vec<(String, Command)> = Vec::new();
    for binding in resolve_bindings(platform, user) {
        let entry = (normalize_key(&binding.key), binding.command);
        if !entry.0.is_empty() && !all.contains(&entry) {
            all.push(entry);
        }
    }
    all
}

impl KeyEditor {
    pub fn new(platform: Platform, user: &[UserBinding]) -> Self {
        Self {
            platform,
            bindings: bindings(platform, user),
        }
    }

    /// Every command to list: the built-in ones, those that open one of
    /// `profiles`, and any others that have a key.
    pub fn commands<'a>(&self, profiles: impl IntoIterator<Item = &'a str>) -> Vec<Command> {
        let mut all: Vec<Command> = Action::ALL.iter().map(|a| (*a).into()).collect();
        for profile in profiles {
            let own = Action::ALL
                .iter()
                .filter(|a| a.takes_profile())
                .map(|a| Command::WithProfile(*a, profile.to_owned()));
            all.extend(own);
        }
        for (_, command) in &self.bindings {
            if !all.contains(command) {
                all.push(command.clone());
            }
        }
        all
    }

    pub fn keys<'a>(&'a self, command: &'a Command) -> impl Iterator<Item = &'a str> {
        self.bindings
            .iter()
            .filter(move |(_, c)| c == command)
            .map(|(key, _)| key.as_str())
    }

    /// Another command that has this key too.
    pub fn conflict(&self, key: &str, command: &Command) -> Option<&Command> {
        self.bindings
            .iter()
            .find(|(k, c)| k == key && c != command)
            .map(|(_, c)| c)
    }

    pub fn has_conflict(&self, command: &Command) -> bool {
        self.keys(command)
            .any(|key| self.conflict(key, command).is_some())
    }

    /// Whether the command's keys differ from the platform's defaults.
    pub fn is_modified(&self, command: &Command) -> bool {
        let defaults = Self::new(self.platform, &[]);
        let mut now: Vec<&str> = self.keys(command).collect();
        let mut before: Vec<&str> = defaults.keys(command).collect();
        now.sort_unstable();
        before.sort_unstable();
        now != before
    }

    /// Gives `key` to a command, taking it from any other. `old` is the key
    /// it replaces, which keeps its place.
    pub fn assign(&mut self, command: &Command, old: Option<&str>, key: &str) {
        let key = normalize_key(key);
        if key.is_empty() {
            return;
        }
        let place = self
            .bindings
            .iter()
            .position(|(k, c)| Some(k.as_str()) == old && c == command);
        let entry = (key, command.clone());
        match place {
            Some(at) => self.bindings[at] = entry.clone(),
            None => self.bindings.push(entry.clone()),
        }
        let mut kept = false;
        self.bindings
            .retain(|b| b.0 != entry.0 || (*b == entry && !std::mem::replace(&mut kept, true)));
    }

    pub fn remove(&mut self, command: &Command, key: &str) {
        self.bindings.retain(|(k, c)| !(k == key && c == command));
    }

    /// Puts the command's default keys back.
    pub fn reset(&mut self, command: &Command) {
        self.bindings.retain(|(_, c)| c != command);
        for key in Self::new(self.platform, &[]).keys(command) {
            self.assign(command, None, key);
        }
    }

    pub fn user_bindings(&self) -> Vec<UserBinding> {
        user_bindings_for(self.platform, &self.bindings)
    }
}

/// The user's bindings with commands for one profile moved to its new name.
pub fn rename_profile(user: &[UserBinding], old: &str, new: &str) -> Vec<UserBinding> {
    user.iter()
        .map(|b| {
            let (minus, id) = match b.command.strip_prefix('-') {
                Some(id) => ("-", id),
                None => ("", b.command.as_str()),
            };
            match Command::parse(id) {
                Command::WithProfile(action, profile) if profile == old => {
                    let command = Command::WithProfile(action, new.to_owned());
                    UserBinding::new(b.key.clone(), format!("{minus}{command}"))
                }
                _ => b.clone(),
            }
        })
        .collect()
}

/// What to print on key caps for a canonical key: `["Ctrl", "Shift", "T"]`.
pub fn key_caps(platform: Platform, key: &str) -> Vec<String> {
    let mac = platform == Platform::Macos;
    key.split('+')
        .map(|part| {
            let (on_mac, elsewhere) = match part {
                "ctrl" => ("⌃", "Ctrl"),
                "alt" => ("⌥", "Alt"),
                "shift" => ("⇧", "Shift"),
                "meta" if platform == Platform::Windows => ("⌘", "Win"),
                "meta" => ("⌘", "Super"),
                "left" => ("←", "←"),
                "right" => ("→", "→"),
                "up" => ("↑", "↑"),
                "down" => ("↓", "↓"),
                "backspace" => ("⌫", "Backspace"),
                "delete" => ("⌦", "Del"),
                "tab" => ("⇥", "Tab"),
                "enter" => ("↩", "Enter"),
                "esc" => ("Esc", "Esc"),
                " " => ("Space", "Space"),
                "pageup" => ("PgUp", "PgUp"),
                "pagedown" => ("PgDn", "PgDn"),
                "home" => ("Home", "Home"),
                "end" => ("End", "End"),
                other => return other.to_uppercase(),
            };
            if mac { on_mac } else { elsewhere }.to_owned()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keymap::Keymap;

    const LINUX: Platform = Platform::Linux;

    fn keys(e: &KeyEditor, a: Action) -> Vec<String> {
        e.keys(&a.into()).map(str::to_owned).collect()
    }

    #[test]
    fn assign_replace_remove_reset() {
        let mut e = KeyEditor::new(LINUX, &[]);
        let (new, close) = (
            Command::from(Action::TabNew),
            Command::from(Action::PaneClose),
        );
        assert!(e.user_bindings().is_empty());
        assert_eq!(e.conflict("ctrl+shift+w", &new), Some(&close));

        e.assign(&new, Some("ctrl+shift+t"), "Ctrl+Shift+W");
        assert_eq!(keys(&e, Action::TabNew), ["ctrl+shift+w"]);
        assert!(
            keys(&e, Action::PaneClose).is_empty(),
            "taken from the other"
        );
        assert!(e.is_modified(&new) && e.is_modified(&close));
        let map = Keymap::build(LINUX, &e.user_bindings());
        assert_eq!(map.get("ctrl+shift+w"), Some(&new));
        assert_eq!(map.get("ctrl+shift+t"), None);

        e.assign(&close, None, "f4");
        e.remove(&close, "f4");
        assert!(keys(&e, Action::PaneClose).is_empty());
        e.reset(&close);
        e.reset(&new);
        assert!(e.user_bindings().is_empty());
    }

    #[test]
    fn conflicts_in_the_file_show_on_both() {
        let user = [UserBinding::new("ctrl+shift+w", "tab:new")];
        let e = KeyEditor::new(LINUX, &user);
        assert!(e.has_conflict(&Action::TabNew.into()));
        assert!(e.has_conflict(&Action::PaneClose.into()));
        assert!(!e.has_conflict(&Action::TabNext.into()));
    }

    #[test]
    fn profile_commands() {
        let user = [
            UserBinding::new("f5", "tab:new:work"),
            UserBinding::new("f6", "tab:new:gone"),
        ];
        let commands = KeyEditor::new(LINUX, &user).commands(["work"]);
        assert!(commands.contains(&Command::parse("pane:splitDown:work")));
        assert!(commands.contains(&Command::parse("tab:new:gone")));
        let renamed = rename_profile(&user, "work", "home");
        assert_eq!(renamed[0].command, "tab:new:home");
        assert_eq!(renamed[1], user[1]);
    }

    #[test]
    fn caps() {
        assert_eq!(key_caps(LINUX, "ctrl+shift+t"), ["Ctrl", "Shift", "T"]);
        assert_eq!(key_caps(Platform::Macos, "meta+left"), ["⌘", "←"]);
        assert_eq!(key_caps(LINUX, "alt+f11"), ["Alt", "F11"]);
    }
}
