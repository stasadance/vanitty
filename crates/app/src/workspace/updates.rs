//! Checks for updates, in the background or when asked, and offers a restart once one is
//! downloaded and verified.

use std::mem;
use std::sync::Arc;
use std::time::Duration;

use gpui::{App, Global};
use gpui_kit::component::notification::NotificationType;
use vanitty_host::updater::{Update, UpdateError, Updater};

use super::{toasts, windows};
use crate::store::Store;

const FIRST_CHECK: Duration = Duration::from_secs(10);
const CHECK_EVERY: Duration = Duration::from_hours(6);

/// What's known about updates. The checks in the background and the ones
/// asked for share it, so only one runs at a time.
#[derive(Default)]
struct Updates {
    /// The update to install, once there is one.
    pending: Option<Arc<Update>>,
    is_checking: bool,
    /// Someone waits for what the check says, good or bad.
    is_asked: bool,
    /// Nothing more to check for: there's an update, or this copy can't
    /// update itself.
    is_done: bool,
}

impl Global for Updates {}

enum Found {
    Update(Update),
    Latest,
    /// Debug builds and packages of Linux distributions.
    CantUpdate,
}

pub fn start(cx: &mut App) {
    cx.set_global(Updates::default());
    cx.on_app_quit(|cx| {
        // With automatic updates off, only the button installs one.
        let is_automatic = !Store::global(cx).settings.disable_auto_updates;
        if let Some(update) = cx.global_mut::<Updates>().pending.take()
            && is_automatic
            && let Err(error) = update.install_on_quit()
        {
            log::warn!("{error}");
        }
        async {}
    })
    .detach();
    cx.spawn(async move |cx| {
        let mut wait = FIRST_CHECK;
        loop {
            cx.background_executor().timer(wait).await;
            wait = CHECK_EVERY;
            let is_done = cx.update(|cx| {
                if !Store::global(cx).settings.disable_auto_updates {
                    check(cx);
                }
                cx.global::<Updates>().is_done
            });
            if is_done {
                return;
            }
        }
    })
    .detach();
}

/// Checks because someone asked, whatever the settings say, and tells them
/// how it went.
pub fn check_now(cx: &mut App) {
    if let Some(update) = cx.global::<Updates>().pending.clone() {
        offer(&update, cx);
        return;
    }
    let state = cx.global_mut::<Updates>();
    state.is_asked = true;
    state.is_done = false;
    info("Checking for updates…", cx);
    check(cx);
}

/// Starts a check, unless one runs or there's nothing to check for.
fn check(cx: &mut App) {
    let state = cx.global_mut::<Updates>();
    if state.is_checking || state.is_done {
        return;
    }
    state.is_checking = true;
    let found = cx.background_executor().spawn(async {
        // Asks the package manager how Vanitty was installed.
        let Some(updater) = Updater::new() else {
            return Ok(Found::CantUpdate);
        };
        let update = updater.check()?;
        Ok(update.map_or(Found::Latest, Found::Update))
    });
    cx.spawn(async move |cx| {
        let found = found.await;
        cx.update(|cx| checked(found, cx));
    })
    .detach();
}

fn checked(found: Result<Found, UpdateError>, cx: &mut App) {
    let state = cx.global_mut::<Updates>();
    state.is_checking = false;
    state.is_done = matches!(found, Ok(Found::Update(_) | Found::CantUpdate));
    let is_asked = mem::take(&mut state.is_asked);
    match found {
        Ok(Found::Update(update)) => {
            let update = Arc::new(update);
            state.pending = Some(update.clone());
            offer(&update, cx);
        }
        Ok(Found::Latest) if is_asked => info(
            concat!(
                "Vanitty ",
                env!("CARGO_PKG_VERSION"),
                " is the latest version."
            ),
            cx,
        ),
        Ok(Found::CantUpdate) if is_asked => info(
            "This copy of Vanitty can't update itself. Update it the way you installed it.",
            cx,
        ),
        Ok(_) => {}
        // Offline or rate limited: the next round tries again.
        Err(error) if is_asked => {
            windows::with_active(cx, |_, window, cx| {
                toasts::error(error.to_string(), window, cx);
            });
        }
        Err(error) => log::info!("{error}"),
    }
}

fn info(text: &'static str, cx: &mut App) {
    windows::with_active(cx, |_, window, cx| toasts::info(text, window, cx));
}

fn offer(update: &Update, cx: &mut App) {
    let text = format!("Vanitty {} is ready.", update.version());
    windows::with_active(cx, |_, window, cx| {
        toasts::with_action(
            NotificationType::Info,
            text,
            "Restart to update",
            |_, cx| cx.defer(restart),
            window,
            cx,
        );
    });
}

/// Installs the update off the UI thread, since the system may ask for a
/// password first, then quits so the new version starts.
fn restart(cx: &mut App) {
    let Some(update) = cx.global_mut::<Updates>().pending.take() else {
        return;
    };
    windows::save_all(cx);
    let installing = update.clone();
    let result = cx
        .background_executor()
        .spawn(async move { installing.install() });
    cx.spawn(async move |cx| match result.await {
        Ok(()) => cx.update(windows::quit),
        Err(error) => cx.update(|cx| {
            cx.global_mut::<Updates>().pending = Some(update);
            windows::with_active(cx, |_, window, cx| {
                toasts::error(error.to_string(), window, cx);
            });
        }),
    })
    .detach();
}
