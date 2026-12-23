//! What all windows share: which are open, their saved sessions, launches
//! from the `vanitty` command, and quitting.

use std::collections::HashSet;
use std::io;
use std::mem;
use std::sync::Arc;
use std::time::Duration;

use futures::StreamExt as _;
use futures::channel::mpsc;
use futures::future::{Either, select};
use gpui::{
    AnyWindowHandle, App, AppContext as _, BorrowAppContext as _, Context, Entity, Global,
    Styled as _, Task, TitlebarOptions, WeakEntity, Window, WindowBackgroundAppearance,
    WindowBounds, WindowDecorations, WindowOptions, point, px, transparent_black,
};
use gpui_kit::component::Root;
use vanitty_config::ConfigDir;
use vanitty_host::cli::{self, Launch};
use vanitty_host::session::{SessionStore, WindowId, WindowSnapshot};

use super::window_state::{self, WindowState};
use super::writer::Writer;
use super::{Workspace, toasts, updates};
use crate::settings;
use crate::store::Store;

/// Matches the name of the .desktop file, so docks show the right icon.
pub const APP_ID: &str = "vanitty";

/// How long the first windows wait for a shell they need to be found.
const SHELLS_WAIT: Duration = Duration::from_secs(3);

/// What a new window starts with.
pub enum Contents {
    /// One tab running the named profile, or the default one.
    Blank(Option<String>),
    Launch(Launch),
    Saved(WindowSnapshot),
}

struct OpenWindow {
    id: WindowId,
    handle: AnyWindowHandle,
    workspace: WeakEntity<Workspace>,
}

/// The terminal windows. Settings and other windows aren't listed.
pub struct Windows {
    pub sessions: Arc<SessionStore>,
    writer: Writer,
    /// The one used last comes last.
    open: Vec<OpenWindow>,
    next: WindowId,
    /// Notes already shown, so each shows once.
    noted: HashSet<String>,
}

impl Global for Windows {}

impl Windows {
    pub fn new(sessions: SessionStore) -> Self {
        Self {
            sessions: Arc::new(sessions),
            writer: Writer::start(),
            open: Vec::new(),
            next: 1,
            noted: HashSet::new(),
        }
    }

    /// Notes that a window is in use now.
    pub fn used(&mut self, id: WindowId) {
        move_last(&mut self.open, |window| window.id == id);
    }

    /// Changes the saved sessions off the UI thread, after earlier changes.
    pub fn save(&self, change: impl FnOnce(&SessionStore) -> io::Result<()> + Send + 'static) {
        let sessions = self.sessions.clone();
        self.writer.run(move || {
            if let Err(error) = change(&sessions) {
                log::warn!("couldn't save the session: {error}");
            }
        });
    }

    /// Remembers a window's size and place.
    pub fn save_state(&self, state: WindowState, dir: ConfigDir) {
        self.writer.run(move || state.save(&dir));
    }
}

/// Opens the first windows: the saved ones when the user wants them back,
/// and whatever this run was asked for.
pub fn start(launch: Option<Launch>, cx: &mut App) {
    let store = Store::global(cx);
    let sessions = SessionStore::load(store.dir.path());
    let restored = sessions.take_startup(store.settings.restore_session);
    let needs_shells = names_missing_profile(store, restored.as_deref().unwrap_or_default());
    let config_dir = store.dir.path().to_owned();
    cx.set_global(Windows::new(sessions));

    let (sender, mut launches) = mpsc::unbounded();
    let listening = cli::listen(&config_dir, move |launch| {
        let _ = sender.unbounded_send(launch);
    });
    if let Err(error) = listening {
        log::warn!("later vanitty launches will open separately: {error}");
    }
    let shells = Store::detect_shells(cx);
    cx.spawn(async move |cx| {
        if needs_shells {
            let wait = cx.background_executor().timer(SHELLS_WAIT);
            if let Either::Left(((), shells)) = select(wait, shells).await {
                shells.detach();
            }
        } else {
            shells.detach();
        }
        for snapshot in restored.into_iter().flatten() {
            cx.update(|cx| open(Contents::Saved(snapshot), cx)).await;
        }
        if let Some(launch) = launch {
            cx.update(|cx| open_launch(launch, cx)).await;
        } else if cx.update(|cx| cx.global::<Windows>().open.is_empty()) {
            cx.update(|cx| open(Contents::Blank(None), cx)).await;
        }
        cx.update(show_notes);
        while let Some(launch) = launches.next().await {
            cx.update(|cx| open_launch(launch, cx)).await;
        }
    })
    .detach();
    cx.on_app_quit(|cx| {
        save_all(cx);
        cx.global::<Windows>().writer.finish();
        async {}
    })
    .detach();
    cx.observe_global::<Store>(show_notes).detach();
    updates::start(cx);
}

/// Whether the first windows run a profile that isn't in the settings, so it
/// must be of a shell still to be found.
fn names_missing_profile(store: &Store, restored: &[WindowSnapshot]) -> bool {
    let panes = restored.iter().flat_map(|window| window.panes.values());
    panes
        .map(|pane| &pane.profile)
        .chain([&store.settings.default_profile])
        .any(|name| store.resolved.profiles.iter().all(|p| p.name != *name))
}

/// Opens a tab in the window used last, or a window.
fn open_launch(launch: Launch, cx: &mut App) -> Task<()> {
    if launch.new_window || cx.global::<Windows>().open.is_empty() {
        return open(Contents::Launch(launch), cx);
    }
    with_active(cx, |workspace, window, cx| {
        workspace.open_launch(launch, window, cx);
        window.activate_window();
    });
    Task::ready(())
}

/// Opens a window. It is there once the task is done.
pub fn open(contents: Contents, cx: &mut App) -> Task<()> {
    let store = Store::global(cx);
    let background = background_appearance(store);
    let dir = store.dir.clone();
    let bounds = window_state::opening_bounds(&dir, cx);
    let options = WindowOptions {
        window_bounds: Some(if cfg!(target_os = "linux") {
            WindowBounds::Windowed(bounds.get_bounds())
        } else {
            bounds
        }),
        window_min_size: Some(window_state::MIN_SIZE),
        titlebar: Some(TitlebarOptions {
            title: Some("Vanitty".into()),
            appears_transparent: true,
            traffic_light_position: Some(point(px(12.), px(10.))),
        }),
        app_owns_titlebar_drag: true,
        window_decorations: Some(WindowDecorations::Client),
        window_background: background,
        app_id: Some(APP_ID.into()),
        ..WindowOptions::default()
    };
    let opened = cx.open_window(options, |window, cx| {
        let id = cx.update_global::<Windows, _>(|windows, _| {
            windows.next += 1;
            windows.next - 1
        });
        let workspace = cx.new(|cx| Workspace::new(id, window, cx));
        cx.global_mut::<Windows>().open.push(OpenWindow {
            id,
            handle: window.window_handle(),
            workspace: workspace.downgrade(),
        });
        let root = cx.new(|cx| Root::new(workspace.clone(), window, cx).bg(transparent_black()));
        workspace.update(cx, |workspace, cx| workspace.fill(contents, window, cx));
        root
    });
    cx.spawn(async move |cx| match opened.await {
        Ok(window) => cx.update(|cx| {
            #[cfg(target_os = "linux")]
            let _ = window.update(cx, |_, window, _| {
                super::platform::move_to(window, bounds.get_bounds().origin);
                // Only works on X11 once the window is there.
                if matches!(bounds, WindowBounds::Maximized(_)) && !window.is_maximized() {
                    window.zoom_window();
                }
            });
            #[cfg(not(target_os = "linux"))]
            let _ = window;
            cx.activate(true);
        }),
        Err(error) => {
            log::error!("couldn't open a window: {error:#}");
            cx.update(|cx| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            });
        }
    })
}

/// Linux windows draw their own rounded corners, and any window can have a
/// see-through background color.
pub fn background_appearance(store: &Store) -> WindowBackgroundAppearance {
    let has_alpha = store.resolved.term.background_color.to_f32()[3] < 1.;
    if cfg!(target_os = "linux") || has_alpha {
        WindowBackgroundAppearance::Transparent
    } else {
        WindowBackgroundAppearance::Opaque
    }
}

fn move_last<T>(items: &mut [T], is_it: impl Fn(&T) -> bool) {
    if let Some(index) = items.iter().position(is_it) {
        items[index..].rotate_left(1);
    }
}

/// The terminal window in use, else the one used last.
fn active(cx: &App) -> Option<(AnyWindowHandle, Entity<Workspace>)> {
    let window = cx.global::<Windows>().open.last()?;
    Some((window.handle, window.workspace.upgrade()?))
}

/// Runs `f` on the terminal window in use. None when there is none.
pub fn with_active<R>(
    cx: &mut App,
    f: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>) -> R,
) -> Option<R> {
    let (handle, workspace) = active(cx)?;
    handle
        .update(cx, |_, window, cx| {
            workspace.update(cx, |workspace, cx| f(workspace, window, cx))
        })
        .ok()
}

/// Shows the store's notes, each once.
fn show_notes(cx: &mut App) {
    if Store::global(cx).notes.is_empty() || active(cx).is_none() {
        return;
    }
    let notes = cx.update_global::<Store, _>(|store, _| mem::take(&mut store.notes));
    for note in notes {
        if cx.global_mut::<Windows>().noted.insert(note.clone()) {
            with_active(cx, |_, window, cx| toasts::error(note, window, cx));
        }
    }
}

/// A window is closing: forgets it, and quits after the last one.
pub fn closed(id: WindowId, cx: &mut App) {
    let windows = cx.global_mut::<Windows>();
    windows.open.retain(|w| w.id != id);
    let is_last = windows.open.is_empty();
    windows.save(move |sessions| sessions.window_closed(id, !is_last));
    if is_last {
        settings::close(cx);
        cx.quit();
    }
}

pub fn save_all(cx: &mut App) {
    let open: Vec<_> = cx
        .global::<Windows>()
        .open
        .iter()
        .filter_map(|w| Some((w.handle, w.workspace.upgrade()?)))
        .collect();
    for (handle, workspace) in open {
        let _ = handle.update(cx, |_, window, cx| {
            workspace.update(cx, |workspace, cx| workspace.save_now(window, cx));
        });
    }
}

/// Quits, keeping every window for the next launch.
pub fn quit(cx: &mut App) {
    settings::close(cx);
    save_all(cx);
    cx.global::<Windows>().save(|sessions| {
        sessions.set_quitting();
        Ok(())
    });
    cx.quit();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_in_use_comes_last() {
        let mut windows = [1, 2, 3];
        move_last(&mut windows, |id| *id == 1);
        assert_eq!(windows, [2, 3, 1]);
        move_last(&mut windows, |id| *id == 1);
        move_last(&mut windows, |id| *id == 9);
        assert_eq!(windows, [2, 3, 1]);
    }
}
