//! Changing the list of profiles, keeping `defaultProfile` valid.

use crate::settings::{Profile, Settings};

impl Settings {
    /// `base`, or `base 2`, `base 3`... when it's taken.
    fn free_name(&self, base: &str) -> String {
        std::iter::once(base.to_owned())
            .chain((2..=self.profiles.len() + 2).map(|n| format!("{base} {n}")))
            .find(|name| self.profile_name_error(None, name).is_none())
            .unwrap_or_default()
    }

    /// Where the default profile is. None when no profile has its name.
    pub fn default_profile_index(&self) -> Option<usize> {
        self.profiles
            .iter()
            .position(|p| p.name == self.default_profile)
    }

    /// Why the profile at `index` (or a new one) can't have this name.
    pub fn profile_name_error(&self, index: Option<usize>, name: &str) -> Option<&'static str> {
        if name.trim().is_empty() {
            return Some("A profile needs a name.");
        }
        self.profiles
            .iter()
            .enumerate()
            .any(|(i, p)| Some(i) != index && p.name.eq_ignore_ascii_case(name.trim()))
            .then_some("Another profile has this name.")
    }

    /// Adds a profile, renamed if its name is taken, and returns its index.
    pub fn add_profile(&mut self, mut profile: Profile) -> usize {
        profile.name = self.free_name(&profile.name);
        self.profiles.push(profile);
        self.profiles.len() - 1
    }

    /// Copies a profile, right after the original. Returns the copy's index.
    pub fn duplicate_profile(&mut self, index: usize) -> Option<usize> {
        let mut copy = self.profiles.get(index)?.clone();
        copy.name = self.free_name(&format!("{} copy", copy.name));
        self.profiles.insert(index + 1, copy);
        Some(index + 1)
    }

    pub fn rename_profile(&mut self, index: usize, name: &str) -> Result<(), &'static str> {
        if let Some(error) = self.profile_name_error(Some(index), name) {
            return Err(error);
        }
        let Some(profile) = self.profiles.get_mut(index) else {
            return Err("This profile is gone.");
        };
        let old = std::mem::replace(&mut profile.name, name.trim().to_owned());
        if self.default_profile == old {
            name.trim().clone_into(&mut self.default_profile);
        }
        Ok(())
    }

    /// Removes a profile. The last one stays.
    pub fn remove_profile(&mut self, index: usize) -> bool {
        if self.profiles.len() < 2 || index >= self.profiles.len() {
            return false;
        }
        let removed = self.profiles.remove(index);
        if self.default_profile == removed.name {
            self.default_profile.clone_from(&self.profiles[0].name);
        }
        true
    }

    /// Moves a profile to another place in the list.
    pub fn move_profile(&mut self, from: usize, to: usize) {
        if from < self.profiles.len() && to < self.profiles.len() {
            let profile = self.profiles.remove(from);
            self.profiles.insert(to, profile);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::SYSTEM_SHELL;

    fn names(s: &Settings) -> Vec<&str> {
        s.profiles.iter().map(|p| p.name.as_str()).collect()
    }

    #[test]
    fn list_changes() {
        let mut s = Settings::default();
        assert_eq!(s.add_profile(Profile::named("Work")), 1);
        s.add_profile(Profile::named("work"));
        assert_eq!(names(&s), [SYSTEM_SHELL, "Work", "work 2"]);
        assert_eq!(s.duplicate_profile(1), Some(2));
        assert_eq!(names(&s), [SYSTEM_SHELL, "Work", "Work copy", "work 2"]);
        s.move_profile(3, 0);
        assert_eq!(names(&s), ["work 2", SYSTEM_SHELL, "Work", "Work copy"]);

        assert!(s.rename_profile(1, "WORK").is_err());
        assert!(s.rename_profile(1, " ").is_err());
        s.rename_profile(1, "Home").unwrap();
        assert_eq!(s.default_profile, "Home");
        assert!(s.remove_profile(1));
        assert_eq!(s.default_profile, "work 2");
        assert!(s.remove_profile(0) && s.remove_profile(0));
        assert!(!s.remove_profile(0), "the last profile stays");
    }
}
