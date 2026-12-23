//! The app-wide settings store: the one place settings are loaded, changed and saved.
//!
//! Views read `Store::global(cx)` and re-render when it changes via `cx.observe_global::<Store>`.
//! The settings GUI is the only writer: it calls [`Store::update`], which saves to disk.

use std::time::Duration;

use anyhow::Context as _;
use gpui::{App, BorrowAppContext as _, Global, Task};
use vanitty_config::{
    ConfigDir, Imported, Keymap, Platform, Profile, Resolved, Settings, TermConfig, ThemeSet,
    UserBinding, find_hyper_config, import_hyper,
};

/// How long after the last change files are written, so dragging a slider
/// doesn't write on every step.
const SAVE_DELAY: Duration = Duration::from_millis(400);

pub struct Store {
    pub dir: ConfigDir,
    pub settings: Settings,
    pub themes: ThemeSet,
    pub resolved: Resolved,
    pub keymap: Keymap,
    /// The user's changes to the default keys. Change them with
    /// [`Store::update_keybindings`].
    pub user_bindings: Vec<UserBinding>,
    /// Problems to show the user once (bad entries, missing themes, import notes).
    pub notes: Vec<String>,
    /// Goes up with every change, for caching what's worked out from settings.
    pub revision: u64,
    detected: Vec<Profile>,
    unsaved: Unsaved,
    save: Option<Task<()>>,
}

#[derive(Default)]
struct Unsaved {
    settings: bool,
    keybindings: bool,
}

impl Global for Store {}

pub const PLATFORM: Platform = Platform::current();

impl Store {
    pub fn load(dir: ConfigDir) -> Self {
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
        let detected = detected_shells();
        let (resolved, resolve_notes) = settings.resolve(&themes, &detected);
        notes.extend(resolve_notes);
        Self {
            dir,
            settings,
            themes,
            resolved,
            keymap,
            user_bindings,
            notes,
            revision: 0,
            detected,
            unsaved: Unsaved::default(),
            save: None,
        }
    }

    pub fn init(cx: &mut App) {
        cx.set_global(Self::load(ConfigDir::locate()));
        cx.on_app_quit(|cx| {
            Self::flush(cx);
            async {}
        })
        .detach();
    }

    /// Reads the config folder again, after saving what isn't on disk yet.
    pub fn reload(cx: &mut App) {
        Self::flush(cx);
        let dir = Self::global(cx).dir.clone();
        cx.set_global(Self::load(dir));
    }

    pub fn global(cx: &App) -> &Self {
        cx.global::<Self>()
    }

    /// Terminal options for a new session of `profile` (or the default profile).
    pub fn term_config(cx: &App, profile: Option<&str>) -> TermConfig {
        Self::global(cx).resolved.profile_config(profile)
    }

    /// Changes settings, re-resolves themes/profiles, notifies observers and
    /// saves to disk shortly after.
    pub fn update(cx: &mut App, change: impl FnOnce(&mut Settings)) {
        cx.update_global::<Self, _>(|store, cx| {
            change(&mut store.settings);
            store.settings_changed(cx);
        });
    }

    /// Like [`Store::update`] for a change that can fail: on an error nothing
    /// changes and nobody is notified.
    pub fn try_update<E>(
        cx: &mut App,
        change: impl FnOnce(&mut Settings, &ThemeSet) -> Result<(), E>,
    ) -> Result<(), E> {
        let store = Self::global(cx);
        let mut settings = store.settings.clone();
        change(&mut settings, &store.themes)?;
        if settings != store.settings {
            Self::update(cx, |current| *current = settings);
        }
        Ok(())
    }

    /// Replaces the user's keybindings and saves them shortly after.
    pub fn update_keybindings(cx: &mut App, user_bindings: Vec<UserBinding>) {
        cx.update_global::<Self, _>(|store, cx| {
            store.keymap = Keymap::build(PLATFORM, &user_bindings);
            store.user_bindings = user_bindings;
            store.revision += 1;
            store.unsaved.keybindings = true;
            store.save_soon(cx);
        });
    }

    /// Replaces the settings and keybindings with Hyper's, keeping a backup of
    /// the settings. Returns what didn't come across.
    pub fn import_hyper(cx: &mut App) -> anyhow::Result<Vec<String>> {
        let store = Self::global(cx);
        let file = find_hyper_config().context("There's no Hyper config on this computer.")?;
        let imported = import_hyper(&file, &store.themes)?;
        let notes = imported.notes.clone();
        Self::replace(cx, imported)?;
        Ok(notes)
    }

    /// Puts every setting back to default, keeping a backup. Keybindings stay.
    pub fn reset_all(cx: &mut App) -> anyhow::Result<()> {
        let store = Self::global(cx);
        let defaults = Imported {
            from: store.dir.settings_path(),
            settings: Settings::default(),
            keybindings: store.user_bindings.clone(),
            notes: Vec::new(),
        };
        Self::replace(cx, defaults)
    }

    fn replace(cx: &mut App, new: Imported) -> anyhow::Result<()> {
        // The backup should have the latest changes.
        Self::flush(cx);
        Self::global(cx).dir.apply_import(&new)?;
        Self::update_keybindings(cx, new.keybindings);
        Self::update(cx, |settings| *settings = new.settings);
        Ok(())
    }

    /// Reads the themes folder again, after files in it changed.
    pub fn reload_themes(cx: &mut App) {
        cx.update_global::<Self, _>(|store, _| {
            store.themes = store.dir.load_themes();
            store.resolve();
        });
    }

    /// Writes unsaved changes now.
    pub fn flush(cx: &mut App) {
        cx.update_global::<Self, _>(|store, _| {
            store.save = None;
            let unsaved = std::mem::take(&mut store.unsaved);
            let saved = [
                unsaved
                    .settings
                    .then(|| store.dir.save_settings(&store.settings)),
                unsaved
                    .keybindings
                    .then(|| store.dir.save_keybindings(&store.user_bindings)),
            ];
            for error in saved.into_iter().flatten().filter_map(Result::err) {
                store.note(format!("Couldn't save settings: {error:#}"));
            }
        });
    }

    fn settings_changed(&mut self, cx: &mut App) {
        self.resolve();
        self.unsaved.settings = true;
        self.save_soon(cx);
    }

    fn resolve(&mut self) {
        let (resolved, notes) = self.settings.resolve(&self.themes, &self.detected);
        self.resolved = resolved;
        self.revision += 1;
        for note in notes {
            self.note(note);
        }
    }

    fn note(&mut self, note: String) {
        if !self.notes.contains(&note) {
            self.notes.push(note);
        }
    }

    fn save_soon(&mut self, cx: &mut App) {
        self.save = Some(cx.spawn(async move |cx| {
            cx.background_executor().timer(SAVE_DELAY).await;
            cx.update(Self::flush);
        }));
    }
}

fn detected_shells() -> Vec<Profile> {
    vanitty_host::shells::detect()
        .into_iter()
        .map(|shell| {
            let mut profile = Profile::named(shell.name);
            profile.config.shell = Some(shell.shell);
            profile.config.shell_args = Some(shell.shell_args);
            profile
        })
        .collect()
}
