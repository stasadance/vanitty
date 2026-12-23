//! One command on the Keybindings page.

use gpui::{
    AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _, px,
};
use vanitty_config::{Command, key_caps};

use super::keybindings::{KeybindingsPage, Recording, SHORTCUTS};
use super::row::error_line;
use super::shortcut::chips;
use super::theme::{BG2, BORDER3, DIM, LILAC, MUTED, TAG_AMBER, WARN};
use super::ui::{
    IconName, Tone, button, column, dot, icon, icon_button, medium, mono, pressable, row, tooltip,
};
use crate::store::PLATFORM;

impl KeybindingsPage {
    pub(super) fn command_row(&self, command: &Command, cx: &mut Context<Self>) -> AnyElement {
        let id = command.id().into_owned();
        let changed = self.editor.is_modified(command);
        let keys: Vec<String> = self.editor.keys(command).map(str::to_owned).collect();
        let conflicts: Vec<_> = keys
            .iter()
            .filter_map(|key| {
                let other = self.editor.conflict(key, command)?;
                Some(Self::conflict_bar(command, key, other, cx))
            })
            .collect();
        let shortcuts: Vec<_> = keys
            .iter()
            .map(|key| self.shortcut(command, key, cx))
            .collect();
        let adding = self
            .recording
            .as_ref()
            .is_some_and(|r| r.is_for(command, None));
        let add = {
            let command = command.clone();
            cx.listener(move |this, _, _, cx| this.record(&command, None, cx))
        };
        let reset = {
            let command = command.clone();
            cx.listener(move |this, _, _, cx| this.edit(cx, |editor| editor.reset(&command)))
        };
        column()
            .debug_selector(|| format!("command:{id}"))
            .child(
                row()
                    .min_h(px(42.))
                    .py(px(6.))
                    .pl(px(16.))
                    .pr(px(10.))
                    .gap(px(10.))
                    .child(name(command, changed))
                    .child(
                        row()
                            .w(px(SHORTCUTS))
                            .flex_none()
                            .flex_wrap()
                            .gap(px(6.))
                            .when(keys.is_empty() && !adding, |d| {
                                d.child(
                                    div()
                                        .text_size(px(12.))
                                        .italic()
                                        .text_color(DIM)
                                        .child("Unbound"),
                                )
                            })
                            .children(shortcuts)
                            .when(adding, |d| d.child(listening()))
                            .when(!adding, |d| {
                                d.child(
                                    pressable(
                                        format!("add:{id}"),
                                        format!("Add a shortcut for {}", command.label()),
                                        add,
                                    )
                                    .justify_center()
                                    .size(px(26.))
                                    .rounded(px(7.))
                                    .border_1()
                                    .border_dashed()
                                    .border_color(BORDER3)
                                    .hover(|s| s.bg(BG2))
                                    .tooltip(tooltip("Add a shortcut"))
                                    .child(icon(IconName::Plus, 12.).text_color(MUTED)),
                                )
                            }),
                    )
                    .child(if changed {
                        icon_button(
                            format!("reset:{id}"),
                            IconName::RotateCcw,
                            "Reset to default",
                            reset,
                        )
                        .into_any_element()
                    } else {
                        div().size(px(26.)).flex_none().into_any_element()
                    }),
            )
            .children(self.question(command, cx))
            .children(conflicts)
            .into_any_element()
    }

    /// Key caps that record a new shortcut when pressed, and a remove button.
    fn shortcut(&self, command: &Command, key: &str, cx: &mut Context<Self>) -> AnyElement {
        if self
            .recording
            .as_ref()
            .is_some_and(|r| r.is_for(command, Some(key)))
        {
            return listening().into_any_element();
        }
        let id = format!("{}:{key}", command.id());
        let conflict = self.editor.conflict(key, command).is_some();
        let edit = {
            let (command, key) = (command.clone(), key.to_owned());
            cx.listener(move |this, _, _, cx| this.record(&command, Some(key.clone()), cx))
        };
        let remove = {
            let (command, key) = (command.clone(), key.to_owned());
            cx.listener(move |this, _, _, cx| this.edit(cx, |editor| editor.remove(&command, &key)))
        };
        let group = SharedString::from(id.clone());
        row()
            .group(group.clone())
            .relative()
            .child(
                pressable(format!("edit:{id}"), format!("Change {key}"), edit)
                    .rounded(px(7.))
                    .hover(|s| s.opacity(0.85))
                    .tooltip(tooltip("Press to change"))
                    .child(chips(key).when(conflict, |d| d.border_color(WARN))),
            )
            .child(
                pressable(format!("remove:{id}"), format!("Remove {key}"), remove)
                    .absolute()
                    .top(px(-6.))
                    .right(px(-6.))
                    .justify_center()
                    .size(px(16.))
                    .rounded(px(8.))
                    .bg(super::theme::BG3)
                    .border_1()
                    .border_color(BORDER3)
                    .opacity(0.)
                    .group_hover(group, |s| s.opacity(1.))
                    .focus_visible(|s| s.opacity(1.).shadow(super::theme::ring()))
                    .child(icon(IconName::X, 9.).text_color(MUTED)),
            )
            .into_any_element()
    }

    /// Asks what to do about a taken key while recording, or says why a key
    /// can't be used.
    fn question(&self, asked: &Command, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Some(Recording::Set {
            command,
            old,
            taken,
            error,
        }) = &self.recording
        else {
            return None;
        };
        if command != asked {
            return None;
        }
        if let Some(error) = error {
            return Some(
                error_line((*error).into())
                    .pl(px(16.))
                    .pb(px(10.))
                    .into_any_element(),
            );
        }
        let (key, other) = taken.as_ref()?;
        let take = {
            let (command, old, key) = (command.clone(), old.clone(), key.clone());
            cx.listener(move |this, _, _, cx| this.assign(&command, old.as_deref(), &key, cx))
        };
        Some(
            warning(format!(
                "{} is already used by {}.",
                key_caps(PLATFORM, key).join(" + "),
                other.label()
            ))
            .child(button("take-key", Tone::Normal, None, "Use it here", take).h(px(24.)))
            .child(
                button(
                    "leave-key",
                    Tone::Ghost,
                    None,
                    "Cancel",
                    cx.listener(|this, _, _, cx| this.stop(cx)),
                )
                .h(px(24.)),
            )
            .into_any_element(),
        )
    }

    /// Two commands in the file have the same key.
    fn conflict_bar(
        command: &Command,
        key: &str,
        other: &Command,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let unbind = |command: &Command, label: String, cx: &mut Context<Self>| {
            let (command, key) = (command.clone(), key.to_owned());
            let id = format!("unbind:{}:{key}:{label}", command.id());
            let unbind = cx.listener(move |this, _, _, cx| {
                this.edit(cx, |editor| editor.remove(&command, &key));
            });
            button(id, Tone::Normal, None, label, unbind).h(px(24.))
        };
        warning(format!(
            "{} is also bound to {}.",
            key_caps(PLATFORM, key).join(" + "),
            other.label()
        ))
        .child(unbind(other, format!("Unbind {}", other.label()), cx))
        .child(unbind(command, "Remove here".into(), cx))
        .into_any_element()
    }
}

/// A command's name and id, with a dot when its keys were changed.
fn name(command: &Command, changed: bool) -> gpui::Div {
    let id = command.id().into_owned();
    row()
        .flex_1()
        .min_w_0()
        .relative()
        .gap(px(8.))
        .text_size(px(13.))
        .when(changed, |d| d.child(dot().absolute().left(px(-12.))))
        .child(medium(command.label().into_owned()).flex_none())
        .child(
            mono()
                .text_size(px(10.5))
                .text_color(DIM)
                .truncate()
                .child(id),
        )
}

fn listening() -> gpui::Div {
    row()
        .h(px(26.))
        .px(px(10.))
        .rounded(px(7.))
        .border_1()
        .border_color(LILAC)
        .bg(super::theme::brand_tint(90., 0.16, 0.12))
        .text_size(px(11.5))
        .text_color(LILAC)
        .child("Press keys… Esc cancels")
}

fn warning(text: impl Into<SharedString>) -> gpui::Div {
    let [color, fill, border] = TAG_AMBER;
    row()
        .mx(px(12.))
        .mb(px(8.))
        .py(px(6.))
        .px(px(10.))
        .gap(px(8.))
        .rounded(px(7.))
        .bg(fill)
        .border_1()
        .border_color(border)
        .text_size(px(12.))
        .text_color(color)
        .child(icon(IconName::TriangleAlert, 13.).text_color(color))
        .child(div().flex_1().min_w_0().child(text.into()))
}
