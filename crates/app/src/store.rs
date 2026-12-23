//! The app-wide settings store: the one place settings are loaded, changed and saved.
//!
//! Views read `Store::global(cx)` and re-render when it changes via `cx.observe_global::<Store>`.
//! The settings GUI is the only writer: it calls [`Store::update`], which saves to disk.

use gpui::{App, BorrowAppContext as _, Global};
use vanitty_config::{ConfigDir, Keymap, Platform, Resolved, Settings, TermConfig, ThemeSet};

pub struct Store {
    pub dir: ConfigDir,
    pub settings: Settings,
    pub themes: ThemeSet,
    pub resolved: Resolved,
    pub keymap: Keymap,
    /// Problems to show the user once (bad entries, missing themes, import notes).
    pub notes: Vec<String>,
}

impl Global for Store {}

pub const PLATFORM: Platform = if cfg!(target_os = "macos") {
    Platform::Macos
} else if cfg!(windows) {
    Platform::Windows
} else {
    Platform::Linux
};

impl Store {
    pub fn load() -> Self {
        let dir = ConfigDir::locate();
        let themes = dir.load_themes();
        let mut notes = dir
            .first_run(&themes)
            .unwrap_or_else(|e| vec![format!("{e:#}")]);
        let settings = match dir.load_settings() {
            Ok(loaded) => {
                notes.extend(loaded.errors);
                loaded.value
            }
            Err(error) => {
                notes.push(format!("{error:#}"));
                Settings::default()
            }
        };
        let user_bindings = dir.load_keybindings().unwrap_or_else(|e| {
            notes.push(format!("{e:#}"));
            Vec::new()
        });
        let keymap = Keymap::build(PLATFORM, &user_bindings);
        let (resolved, resolve_notes) = settings.resolve(&themes, &detected_shells());
        notes.extend(resolve_notes);
        Self {
            dir,
            settings,
            themes,
            resolved,
            keymap,
            notes,
        }
    }

    pub fn init(cx: &mut App) {
        cx.set_global(Self::load());
    }

    pub fn global(cx: &App) -> &Self {
        cx.global::<Self>()
    }

    /// Terminal options for a new session of `profile` (or the default profile).
    pub fn term_config(cx: &App, profile: Option<&str>) -> TermConfig {
        Self::global(cx).resolved.profile_config(profile)
    }

    /// Changes settings, re-resolves themes/profiles, saves to disk and notifies observers.
    pub fn update(cx: &mut App, change: impl FnOnce(&mut Settings)) {
        cx.update_global::<Self, _>(|store, _| {
            change(&mut store.settings);
            let (resolved, notes) = store.settings.resolve(&store.themes, &detected_shells());
            store.resolved = resolved;
            store.notes.extend(notes);
            if let Err(error) = store.dir.save_settings(&store.settings) {
                store
                    .notes
                    .push(format!("Couldn't save settings: {error:#}"));
            }
        });
    }
}

fn detected_shells() -> Vec<vanitty_config::Profile> {
    vanitty_host::shells::detect()
        .into_iter()
        .map(|shell| {
            let mut profile = vanitty_config::Profile::named(shell.name);
            profile.config.shell = Some(shell.shell);
            profile.config.shell_args = Some(shell.shell_args);
            profile
        })
        .collect()
}
