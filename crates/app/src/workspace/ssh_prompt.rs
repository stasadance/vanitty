//! Asks before an `ssh://` link from terminal output connects anywhere.

use gpui::{
    Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window, div, prelude::FluentBuilder as _, px,
};
use gpui_kit::component::ActiveTheme as _;
use vanitty_host::ssh::SshLink;

use super::Workspace;
use super::modal::Modal;
use super::panes::PaneRequest;
use crate::fonts::BUNDLED_MONO;

pub struct SshPrompt {
    link: SshLink,
    /// The profile of the pane the link was in; its tab gets the same one.
    profile: Option<String>,
    /// Which button Enter presses. Cancel until the user says otherwise.
    connects: bool,
}

impl SshPrompt {
    fn question(&self) -> String {
        let port = self
            .link
            .port
            .map_or_else(String::new, |port| format!(" on port {port}"));
        format!("Connect to {}{port}?", self.link.destination)
    }
}

impl Workspace {
    pub(super) fn ask_ssh(
        &mut self,
        link: SshLink,
        profile: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.modal = Some(Modal::Ssh(SshPrompt {
            link,
            profile,
            connects: false,
        }));
        window.blur(cx);
        cx.notify();
    }

    /// The prompt takes every key, so nothing typed reaches the terminal.
    pub(super) fn ssh_key(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(Modal::Ssh(prompt)) = &mut self.modal else {
            return false;
        };
        match key {
            "esc" => self.close_modal(window, cx),
            "enter" | " " => {
                let connects = prompt.connects;
                self.answer_ssh(connects, window, cx);
            }
            "tab" | "shift+tab" | "left" | "right" => {
                prompt.connects = !prompt.connects;
                cx.notify();
            }
            _ => {}
        }
        true
    }

    fn answer_ssh(&mut self, connects: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Modal::Ssh(prompt)) = self.modal.take() else {
            return;
        };
        if connects {
            let mut command = vec![prompt.link.program.to_string_lossy().into_owned()];
            command.extend(prompt.link.args);
            let request = PaneRequest {
                command,
                ..PaneRequest::profile(prompt.profile.as_deref())
            };
            self.new_tab(request, window, cx);
        }
        self.close_modal(window, cx);
    }

    pub(super) fn render_ssh(
        prompt: &SshPrompt,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let command = format!("ssh {}", prompt.link.args.join(" "));
        let theme = cx.theme();
        let (border, foreground, hover) = (theme.border, theme.foreground, theme.accent);
        let button = |label: &'static str, connects: bool| {
            div()
                .id(label)
                .px(px(14.))
                .py(px(5.))
                .border_1()
                .border_color(border)
                .rounded(px(4.))
                .cursor_pointer()
                .hover(move |style| style.bg(hover))
                .when(prompt.connects == connects, |this| {
                    this.border_color(foreground)
                })
                .child(label)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.answer_ssh(connects, window, cx);
                }))
        };
        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .p(px(16.))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(prompt.question()),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme.muted_foreground)
                    .child(
                        "This link came from terminal output. Only connect to servers you trust.",
                    ),
            )
            .child(
                div()
                    .px(px(8.))
                    .py(px(6.))
                    .border_1()
                    .border_color(border)
                    .rounded(px(4.))
                    .font_family(BUNDLED_MONO)
                    .text_size(px(12.))
                    .child(command),
            )
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(8.))
                    .child(button("Cancel", false))
                    .child(button("Connect", true)),
            )
    }
}
