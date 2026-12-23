//! Asks before an `ssh://` link from terminal output connects anywhere.

use gpui::{Context, ParentElement as _, Styled as _, Window, div, px};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::DialogFooter;
use gpui_kit::component::{ActiveTheme as _, WindowExt as _};
use vanitty_host::ssh::SshLink;

use super::Workspace;
use super::panes::PaneRequest;
use crate::fonts::BUNDLED_MONO;

fn question(link: &SshLink) -> String {
    let port = link
        .port
        .map_or_else(String::new, |port| format!(" on port {port}"));
    format!("Connect to {}{port}?", link.destination)
}

impl Workspace {
    /// Shows the command a link would run. `profile` is that of the pane the
    /// link was in; the new tab gets the same one.
    pub(super) fn ask_ssh(
        link: &SshLink,
        profile: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let question = question(link);
        let shown = format!("ssh {}", link.args.join(" "));
        let mut command = vec![link.program.to_string_lossy().into_owned()];
        command.extend(link.args.iter().cloned());
        let request = PaneRequest {
            profile,
            command,
            ..PaneRequest::default()
        };
        let workspace = cx.weak_entity();
        let refocus = Self::refocus(cx);
        window.open_alert_dialog(cx, move |dialog, _, cx| {
            let (workspace, request) = (workspace.clone(), request.clone());
            let connect = move |window: &mut Window, cx: &mut gpui::App| {
                window.close_dialog(cx);
                let _ = workspace.update(cx, |this, cx| {
                    this.new_tab(request.clone(), window, cx);
                });
            };
            // Cancel comes first, so it has focus and Enter presses it. Enter
            // elsewhere in the dialog only closes it: connecting always takes
            // a deliberate choice of the button.
            let footer = DialogFooter::new()
                .child(
                    Button::new("cancel")
                        .label("Cancel")
                        .primary()
                        .on_click(|_, window, cx| window.close_dialog(cx)),
                )
                .child(
                    Button::new("connect")
                        .label("Connect")
                        .on_click(move |_, window, cx| connect(window, cx)),
                );
            dialog
                .width(px(420.))
                .title(question.clone())
                .description(
                    "This link came from terminal output. Only connect to servers you trust.",
                )
                .child(
                    div()
                        .px(px(8.))
                        .py(px(6.))
                        .border_1()
                        .border_color(cx.theme().border)
                        .rounded(px(4.))
                        .font_family(BUNDLED_MONO)
                        .text_size(px(12.))
                        .child(shown.clone()),
                )
                .on_close(refocus.clone())
                .footer(footer)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_about_the_port_only_when_given() {
        let ask = |port| {
            question(&SshLink {
                destination: "me@example.com".into(),
                port,
                program: "ssh".into(),
                args: Vec::new(),
            })
        };
        assert_eq!(ask(None), "Connect to me@example.com?");
        assert_eq!(ask(Some(2222)), "Connect to me@example.com on port 2222?");
    }
}
