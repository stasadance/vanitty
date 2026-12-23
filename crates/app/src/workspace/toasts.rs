//! Short messages in the window's corner.

use std::rc::Rc;
use std::time::Duration;

use gpui::{
    Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, prelude::FluentBuilder as _, px,
    rgb,
};
use gpui_kit::component::ActiveTheme as _;

use super::Workspace;
use super::icons::small_close;
use crate::ui_theme::{ACCENT, DANGER};

/// How long plain messages stay.
const FADE: Duration = Duration::from_secs(6);

type Run = Rc<dyn Fn(&mut Workspace, &mut Window, &mut Context<Workspace>)>;

#[derive(Clone)]
pub struct Toast {
    text: SharedString,
    is_error: bool,
    action: Option<(SharedString, Run)>,
}

impl Toast {
    /// Goes away by itself.
    pub fn info(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            is_error: false,
            action: None,
        }
    }

    /// Stays until dismissed.
    pub fn error(text: impl Into<SharedString>) -> Self {
        Self {
            is_error: true,
            ..Self::info(text)
        }
    }

    /// Adds a button. The toast stays until it or the cross is pressed.
    #[must_use]
    pub fn action(
        mut self,
        label: impl Into<SharedString>,
        run: impl Fn(&mut Workspace, &mut Window, &mut Context<Workspace>) + 'static,
    ) -> Self {
        self.action = Some((label.into(), Rc::new(run)));
        self
    }

    fn fades(&self) -> bool {
        !self.is_error && self.action.is_none()
    }
}

/// The toasts a window shows, oldest first.
#[derive(Default)]
pub struct Toasts {
    shown: Vec<(usize, Toast)>,
    next: usize,
}

impl Toasts {
    fn dismiss(&mut self, id: usize) {
        self.shown.retain(|(i, _)| *i != id);
    }

    fn has(&self, text: &str) -> bool {
        self.shown.iter().any(|(_, t)| t.text == text)
    }
}

impl Workspace {
    /// Shows a message, unless the same one is already up.
    pub fn toast(&mut self, toast: Toast, cx: &mut Context<Self>) {
        if self.toasts.has(&toast.text) {
            return;
        }
        let id = self.toasts.next;
        self.toasts.next += 1;
        if toast.fades() {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(FADE).await;
                let _ = this.update(cx, |this, cx| this.dismiss_toast(id, cx));
            })
            .detach();
        }
        self.toasts.shown.push((id, toast));
        cx.notify();
    }

    fn dismiss_toast(&mut self, id: usize, cx: &mut Context<Self>) {
        self.toasts.dismiss(id);
        cx.notify();
    }

    pub(super) fn render_toasts(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        if self.toasts.shown.is_empty() {
            return None;
        }
        let toasts = self
            .toasts
            .shown
            .iter()
            .map(|(id, toast)| Self::render_toast(*id, toast, cx))
            .collect::<Vec<_>>();
        Some(
            div()
                .absolute()
                .bottom(px(20.))
                .right(px(20.))
                .left(px(20.))
                .flex()
                .flex_col()
                .items_end()
                .gap(px(8.))
                .children(toasts),
        )
    }

    fn render_toast(id: usize, toast: &Toast, cx: &Context<Self>) -> impl IntoElement + use<> {
        let edge = if toast.is_error { DANGER } else { ACCENT };
        let theme = cx.theme();
        div()
            .id(("toast", id))
            .occlude()
            .flex()
            .items_start()
            .gap(px(10.))
            .max_w(px(420.))
            .px(px(12.))
            .py(px(10.))
            .bg(theme.popover)
            .text_color(theme.popover_foreground)
            .border_1()
            .border_color(theme.border)
            .border_l_3()
            .rounded(px(6.))
            .shadow_lg()
            .text_size(px(12.))
            .line_height(px(17.))
            .child(
                div()
                    .absolute()
                    .left(px(-3.))
                    .top(px(-1.))
                    .bottom(px(-1.))
                    .w(px(3.))
                    .rounded_l(px(6.))
                    .bg(rgb(edge)),
            )
            .child(div().min_w_0().child(toast.text.clone()))
            .when_some(toast.action.clone(), |this, (label, run)| {
                this.child(
                    div()
                        .id("action")
                        .flex_shrink_0()
                        .cursor_pointer()
                        .font_weight(FontWeight::SEMIBOLD)
                        .underline()
                        .child(label)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.dismiss_toast(id, cx);
                            run(this, window, cx);
                        })),
                )
            })
            .child(
                div()
                    .id("dismiss")
                    .flex_shrink_0()
                    .p(px(4.))
                    .cursor_pointer()
                    .opacity(0.6)
                    .hover(|style| style.opacity(1.))
                    .child(small_close())
                    .on_click(cx.listener(move |this, _, _, cx| this.dismiss_toast(id, cx))),
            )
    }
}
