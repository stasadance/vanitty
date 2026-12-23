//! Checks for updates in the background and offers a restart once one is
//! downloaded and verified.

use std::sync::Arc;
use std::time::Duration;

use gpui::{App, Global};
use gpui_kit::component::notification::NotificationType;
use vanitty_host::updater::{Update, Updater};

use super::{toasts, windows};
use crate::store::Store;

const FIRST_CHECK: Duration = Duration::from_secs(10);
const CHECK_EVERY: Duration = Duration::from_hours(6);

/// The update to install, once there is one.
#[derive(Default)]
struct Pending(Option<Arc<Update>>);

impl Global for Pending {}

pub fn start(cx: &mut App) {
    cx.set_global(Pending::default());
    cx.on_app_quit(|cx| {
        if let Some(update) = cx.global_mut::<Pending>().0.take()
            && let Err(error) = update.install_on_quit()
        {
            log::warn!("{error}");
        }
        async {}
    })
    .detach();
    cx.spawn(async move |cx| {
        // Asks the package manager how Vanitty was installed.
        let updater = cx
            .background_executor()
            .spawn(async { Updater::new() })
            .await;
        let Some(updater) = updater else {
            return;
        };
        let mut wait = FIRST_CHECK;
        loop {
            cx.background_executor().timer(wait).await;
            wait = CHECK_EVERY;
            if cx.update(|cx| Store::global(cx).settings.disable_auto_updates) {
                continue;
            }
            let updater = updater.clone();
            let found = cx
                .background_executor()
                .spawn(async move { updater.check() })
                .await;
            match found {
                Ok(Some(update)) => {
                    cx.update(|cx| offer(update, cx));
                    return;
                }
                Ok(None) => {}
                // Offline or rate limited: the next round tries again.
                Err(error) => log::info!("{error}"),
            }
        }
    })
    .detach();
}

fn offer(update: Update, cx: &mut App) {
    let text = format!("Vanitty {} is ready.", update.version());
    cx.set_global(Pending(Some(Arc::new(update))));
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
    let Some(update) = cx.global_mut::<Pending>().0.take() else {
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
            cx.set_global(Pending(Some(update)));
            windows::with_active(cx, |_, window, cx| {
                toasts::error(error.to_string(), window, cx);
            });
        }),
    })
    .detach();
}
