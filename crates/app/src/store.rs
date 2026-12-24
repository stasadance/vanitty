//! The app-wide settings store: the one place settings are loaded, changed and saved.
//!
//! Views read `Store::global(cx)` and re-render when it changes via `cx.observe_global::<Store>`.
//! The settings GUI calls [`Store::update`], which saves to disk; changes the user
//! makes to the files themselves are taken in as they happen.

mod disk;
#[cfg(test)]
mod tests;
mod watch;

use std::time::Duration;

use anyhow::Context as _;
use gpui::{App, AppContext as _, BorrowAppContext as _, Global, Task};
use vanitty_config::{
    ConfigDir, Imported, Keymap, Platform, Profile, Resolved, Settings, TermConfig, ThemeSet,
    UserBinding, find_hyper_config, import_hyper,
};

use self::disk::OnDisk;

/// How long after the last change files are written, so dragging a slider
/// doesn't write on every step.
const SAVE_DELAY: Duration = Duration::from_millis(400);

/// How long to wait before trying to write files again after that failed.
const RETRY_DELAY: Duration = Duration::from_secs(5);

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
    settings_file: OnDisk<Settings>,
    keybindings_file: OnDisk<Vec<UserBinding>>,
    save: Option<Task<()>>,
}

impl Global for Store {}

pub const PLATFORM: Platform = Platform::current();

impl Store {
    pub fn load(dir: ConfigDir) -> Self {
        let themes = dir.load_themes();
        let mut notes = dir
            .first_run(&themes)
            .unwrap_or_else(|e| vec![format!("{e:#}")]);
        let settings_file = OnDisk::<Settings>::load(&dir, &mut notes);
        let settings = settings_file.value().clone();
        let keybindings_file = OnDisk::<Vec<UserBinding>>::load(&dir, &mut notes);
        let user_bindings = keybindings_file.value().clone();
        let keymap = Keymap::build(PLATFORM, &user_bindings);
        let (resolved, resolve_notes) = settings.resolve(&themes, &[]);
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
            detected: Vec::new(),
            settings_file,
            keybindings_file,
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
        watch::start(cx);
    }

    /// Looks for shells on this computer again, in the background. The task
    /// ends once they are offered as profiles.
    pub fn detect_shells(cx: &mut App) -> Task<()> {
        let found = cx.background_spawn(async { detected_shells() });
        cx.spawn(async move |cx| {
            let found = found.await;
            cx.update(|cx| {
                if Self::global(cx).detected != found {
                    cx.update_global::<Self, _>(|store, _| {
                        store.detected = found;
                        store.resolve();
                    });
                }
            });
        })
    }

    /// Reads the config folder again, and looks for new shells.
    pub fn reload(cx: &mut App) {
        Self::refresh(cx);
        Self::detect_shells(cx).detach();
    }

    /// Takes in what changed in the config folder. Changes that aren't on disk
    /// yet stay.
    pub fn refresh(cx: &mut App) {
        let store = cx.global_mut::<Self>();
        let is_changed = store.read_files();
        let themes = store.dir.load_themes();
        let has_new_themes = themes != store.themes;
        store.themes = themes;
        // Tells nobody when it was only our own save.
        if is_changed || has_new_themes || !store.notes.is_empty() {
            cx.update_global::<Self, _>(|store, _| {
                store.resolve();
            });
        }
    }

    /// Takes in changes made to the files. Returns whether there were any.
    fn read_files(&mut self) -> bool {
        let mut notes = Vec::new();
        let settings = self
            .settings_file
            .refresh(&self.dir, &mut self.settings, &mut notes);
        let keys = self
            .keybindings_file
            .refresh(&self.dir, &mut self.user_bindings, &mut notes);
        if keys {
            self.keymap = Keymap::build(PLATFORM, &self.user_bindings);
        }
        self.add_notes(notes);
        settings || keys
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
            store.save_soon(SAVE_DELAY, cx);
        });
    }

    /// Replaces the settings and keybindings with Hyper's, keeping a backup of
    /// the settings. Returns what didn't come across.
    pub fn import_hyper(cx: &mut App) -> anyhow::Result<Vec<String>> {
        let store = Self::global(cx);
        let file = find_hyper_config().context("There's no Hyper config on this computer.")?;
        let imported = import_hyper(&file, &store.themes)?;
        let notes = imported.notes.clone();
        Self::replace(cx, &imported)?;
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
        Self::replace(cx, &defaults)
    }

    fn replace(cx: &mut App, new: &Imported) -> anyhow::Result<()> {
        // The backup should have the latest changes.
        Self::flush(cx);
        cx.update_global::<Self, _>(|store, _| {
            let mut notes = Vec::new();
            let kept = (store.settings_file.keep_broken(&store.dir, &mut notes))
                .and_then(|()| store.keybindings_file.keep_broken(&store.dir, &mut notes));
            store.add_notes(notes);
            kept.and_then(|()| store.dir.apply_import(new))?;
            store.read_files();
            store.resolve();
            Ok(())
        })
    }

    /// Writes unsaved changes now. What can't be written is tried again later.
    pub fn flush(cx: &mut App) {
        cx.update_global::<Self, _>(|store, cx| {
            store.save = None;
            if store.read_files() {
                store.resolve();
            }
            let mut notes = Vec::new();
            let saved = [
                store
                    .settings_file
                    .save(&store.dir, &store.settings, &mut notes),
                store
                    .keybindings_file
                    .save(&store.dir, &store.user_bindings, &mut notes),
            ];
            store.add_notes(notes);
            for error in saved.into_iter().filter_map(Result::err) {
                log::error!("couldn't save settings: {error:#}");
                store.add_notes([format!("Couldn't save settings: {error:#}")]);
                store.save_soon(RETRY_DELAY, cx);
            }
        });
    }

    fn settings_changed(&mut self, cx: &mut App) {
        self.resolve();
        self.save_soon(SAVE_DELAY, cx);
    }

    fn resolve(&mut self) {
        let (resolved, notes) = self.settings.resolve(&self.themes, &self.detected);
        self.resolved = resolved;
        self.revision += 1;
        self.add_notes(notes);
    }

    fn add_notes(&mut self, notes: impl IntoIterator<Item = String>) {
        for note in notes {
            if !self.notes.contains(&note) {
                self.notes.push(note);
            }
        }
    }

    fn save_soon(&mut self, delay: Duration, cx: &mut App) {
        self.save = Some(cx.spawn(async move |cx| {
            cx.background_executor().timer(delay).await;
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
