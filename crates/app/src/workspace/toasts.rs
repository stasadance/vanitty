//! Short messages in the window's corner.

use std::time::Duration;

use gpui::{App, SharedString, Window};
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::notification::{Notification, NotificationType};

/// How long plain messages stay.
const FADE: Duration = Duration::from_secs(6);

/// Names our notifications, so the same text is only up once.
struct Toast;

/// Shows a message that goes away by itself.
pub fn info(text: impl Into<SharedString>, window: &mut Window, cx: &mut App) {
    let text = text.into();
    push(Notification::info(text.clone()), text.clone(), window, cx);
    // The component's own timer is fixed at 5 seconds.
    window
        .spawn(cx, async move |cx| {
            cx.background_executor().timer(FADE).await;
            let _ = cx.update(|window, cx| window.remove_notification1::<Toast>(text, cx));
        })
        .detach();
}

/// Shows a message that stays until dismissed.
pub fn error(text: impl Into<SharedString>, window: &mut Window, cx: &mut App) {
    let text = text.into();
    push(Notification::error(text.clone()), text, window, cx);
}

/// Shows a message with a button. It stays until the button or its cross is
/// pressed.
pub fn with_action(
    kind: NotificationType,
    text: impl Into<SharedString>,
    label: &'static str,
    run: impl Fn(&mut Window, &mut App) + Clone + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let text = text.into();
    let toast = Notification::from((kind, text.clone())).action(move |_, _, cx| {
        let run = run.clone();
        Button::new("action")
            .label(label)
            .primary()
            .on_click(cx.listener(move |toast, _, window, cx| {
                toast.dismiss(window, cx);
                run(window, cx);
            }))
    });
    push(toast, text, window, cx);
}

fn push(toast: Notification, text: SharedString, window: &mut Window, cx: &mut App) {
    window.push_notification(toast.id1::<Toast>(text).autohide(false), cx);
}
