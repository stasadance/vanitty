//! Notices when files in the config folder change.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use futures::StreamExt as _;
use futures::channel::mpsc;
use gpui::App;
use notify::{RecursiveMode, Watcher as _};
use vanitty_config::ConfigDir;

use super::Store;
use crate::layouts;

/// Editors save in several steps; this waits for the last.
const SETTLE: Duration = Duration::from_millis(150);

/// The folders where the user's files really are: a settings.json that links
/// into a folder of dotfiles changes there.
fn folders(dir: &ConfigDir) -> BTreeSet<PathBuf> {
    let links = [dir.settings_path(), dir.keybindings_path()]
        .into_iter()
        .filter_map(|file| std::fs::canonicalize(file).ok())
        .filter_map(|file| file.parent().map(Path::to_path_buf));
    [dir.path().to_path_buf(), dir.themes_path()]
        .into_iter()
        .filter_map(|folder| std::fs::canonicalize(folder).ok())
        .chain(links)
        .collect()
}

/// Reads settings, keybindings, themes and layouts again whenever their files change.
pub fn start(cx: &mut App) {
    let (sender, mut changes) = mpsc::unbounded();
    let watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        // Reading a file is an event too.
        if event.is_ok_and(|event| !event.kind.is_access()) {
            let _ = sender.unbounded_send(());
        }
    });
    let mut watcher = match watcher {
        Ok(watcher) => watcher,
        Err(error) => {
            log::warn!("can't watch the config folder: {error}");
            return;
        }
    };
    cx.spawn(async move |cx| {
        let mut known = BTreeSet::new();
        loop {
            // The themes folder may be new, and links may point elsewhere.
            for folder in folders(&cx.update(|cx| Store::global(cx).dir.clone())) {
                if !known.contains(&folder) {
                    match watcher.watch(&folder, RecursiveMode::NonRecursive) {
                        Ok(()) => drop(known.insert(folder)),
                        Err(error) => log::warn!("can't watch {}: {error}", folder.display()),
                    }
                }
            }
            if changes.next().await.is_none() {
                return;
            }
            cx.background_executor().timer(SETTLE).await;
            while changes.try_recv().is_ok() {}
            cx.update(|cx| {
                Store::refresh(cx);
                layouts::refresh(cx);
            });
        }
    })
    .detach();
}
