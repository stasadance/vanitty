//! The prompts that take over a window: ssh links and saved layouts.

use gpui::{
    AnyElement, Context, Entity, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, Pixels, Styled as _, Window, div, px, rems,
};
use gpui_kit::component::ActiveTheme as _;

use super::Workspace;
use super::layout_picker::LayoutPicker;
use super::ssh_prompt::SshPrompt;
use super::title_bar::HEIGHT;

/// What the layout prompt is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutMode {
    Save,
    Open,
}

pub enum Modal {
    Ssh(SshPrompt),
    Layouts(Entity<LayoutPicker>),
}

impl Modal {
    fn width(&self) -> Pixels {
        match self {
            Self::Ssh(_) => px(420.),
            Self::Layouts(_) => px(520.),
        }
    }
}

impl Workspace {
    pub(super) fn close_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.modal = None;
        self.focus_active(window, cx);
        cx.notify();
    }

    /// Offers a key to the open prompt. True when it used it.
    pub(super) fn modal_key(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        match &self.modal {
            None => false,
            Some(Modal::Ssh(_)) => self.ssh_key(key, window, cx),
            Some(Modal::Layouts(picker)) => {
                let picker = picker.clone();
                picker.update(cx, |picker, cx| picker.key(key, window, cx))
            }
        }
    }

    pub(super) fn render_modal(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let modal = self.modal.as_ref()?;
        let width = modal.width();
        let content: AnyElement = match modal {
            Modal::Ssh(prompt) => Self::render_ssh(prompt, cx).into_any_element(),
            Modal::Layouts(picker) => picker.clone().into_any_element(),
        };
        let theme = cx.theme();
        Some(
            div()
                .id("backdrop")
                .occlude()
                .absolute()
                .inset_0()
                .top(HEIGHT)
                .flex()
                .justify_center()
                .items_start()
                .p(px(16.))
                .bg(gpui::black().opacity(0.3))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| this.close_modal(window, cx)),
                )
                .child(
                    div()
                        .id("modal")
                        .occlude()
                        .w(width)
                        .max_w_full()
                        .max_h_full()
                        .flex()
                        .flex_col()
                        .overflow_hidden()
                        .bg(theme.background)
                        .border_1()
                        .border_color(theme.border)
                        .rounded(px(8.))
                        .shadow_xl()
                        .text_size(px(13.))
                        .line_height(rems(1.25))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(content),
                ),
        )
    }
}
