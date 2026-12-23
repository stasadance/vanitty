//! A button for what can't be undone: the first press asks, the second does it.

use std::rc::Rc;
use std::time::Duration;

use gpui::{AnyElement, App, Context, IntoElement, Render, SharedString, Task, Window};

use super::ui::{IconName, Tone, button, icon_button};

/// How long the question stays.
const WAIT: Duration = Duration::from_secs(4);

type Action = Rc<dyn Fn(&mut Window, &mut App)>;

struct Confirm {
    /// The icon alone, or a labelled button without one.
    icon: Option<IconName>,
    label: &'static str,
    question: SharedString,
    action: Action,
    asking: Option<Task<()>>,
}

impl Confirm {
    fn ask(&mut self, cx: &mut Context<Self>) {
        self.asking = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(WAIT).await;
            // The button may be gone by now.
            let _ = this.update(cx, |this, cx| {
                this.asking = None;
                cx.notify();
            });
        }));
        cx.notify();
    }
}

impl Render for Confirm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.asking.is_some() {
            let confirm = cx.listener(|this, _, window, cx| {
                this.asking = None;
                cx.notify();
                (this.action.clone())(window, cx);
            });
            return button(
                "confirm",
                Tone::Danger,
                None,
                self.question.clone(),
                confirm,
            );
        }
        let ask = cx.listener(|this, _, _, cx| this.ask(cx));
        match self.icon {
            Some(icon) => icon_button("confirm", icon, self.label, ask),
            None => button("confirm", Tone::Danger, None, self.label, ask),
        }
    }
}

/// `question` replaces the button's label after the first press.
pub fn confirm(
    id: impl Into<SharedString>,
    icon: Option<IconName>,
    label: &'static str,
    question: impl Into<SharedString>,
    action: impl Fn(&mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let (question, action) = (question.into(), Rc::new(action));
    let state = window.use_keyed_state(id.into(), cx, |_, _| Confirm {
        icon,
        label,
        question: question.clone(),
        action: action.clone(),
        asking: None,
    });
    state.update(cx, |state, _| {
        state.question = question;
        state.action = action;
    });
    state.into_any_element()
}
