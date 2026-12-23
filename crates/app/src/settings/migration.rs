//! Importing Hyper's config and starting over, on the Session page.

use gpui::{
    AnyElement, App, IntoElement as _, ParentElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _, px,
};
use vanitty_config::find_hyper_config;

use super::binding::Edits;
use super::confirm::confirm;
use super::theme::{self, MUTED, TEXT};
use super::ui::{IconName, Tone, button, card, column, description, heading, icon, medium, row};
use crate::store::Store;

/// What's known about the Hyper config, and what the last import said.
struct Migration {
    found: Option<String>,
    notes: Vec<String>,
}

/// Imports Hyper's settings and keybindings.
fn import(cx: &mut App) -> Vec<String> {
    Edits::clear(cx);
    match Store::import_hyper(cx) {
        Ok(notes) => {
            std::iter::once("Imported. Your old settings are in settings.backup.json.".into())
                .chain(notes)
                .collect()
        }
        Err(error) => vec![format!("Couldn't import: {error:#}")],
    }
}

fn reset_button(state: gpui::Entity<Migration>, window: &mut Window, cx: &mut App) -> AnyElement {
    confirm(
        "reset-all",
        None,
        "Reset all settings",
        "Reset everything? Press again",
        move |_, cx| {
            Edits::clear(cx);
            let note = match Store::reset_all(cx) {
                Ok(()) => {
                    "All settings are back to default. The old ones are in settings.backup.json."
                        .into()
                }
                Err(error) => format!("Couldn't reset: {error:#}"),
            };
            state.update(cx, |state, cx| {
                state.notes = vec![note];
                cx.notify();
            });
        },
        window,
        cx,
    )
}

pub fn migration(window: &mut Window, cx: &mut App) -> AnyElement {
    let state = window.use_keyed_state("migration", cx, |_, _| Migration {
        found: find_hyper_config().map(|file| file.path.display().to_string()),
        notes: Vec::new(),
    });
    let (found, notes) = {
        let state = state.read(cx);
        (state.found.clone(), state.notes.clone())
    };
    let reset = reset_button(state.clone(), window, cx);
    let (title, about) = match &found {
        Some(path) => (
            "Import from Hyper",
            format!(
                "Takes over settings and keybindings from {path}. Current settings are replaced \
                 and backed up. Hyper's file isn't changed."
            ),
        ),
        None => (
            "Start over",
            "Puts every setting and profile back to default. Keybindings and themes stay.".into(),
        ),
    };
    let picture = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(40.))
        .rounded(px(9.))
        .bg(theme::brand())
        .child(
            icon(
                if found.is_some() {
                    IconName::Download
                } else {
                    IconName::RotateCcw
                },
                20.,
            )
            .text_color(TEXT),
        );
    column()
        .child(heading("Migration"))
        .child(
            card().p(px(16.)).child(
                div().flex().gap(px(14.)).child(picture).child(
                    column()
                        .flex_1()
                        .min_w_0()
                        .child(medium(title))
                        .child(description(about).mt(px(3.)))
                        .child(
                            row()
                                .mt(px(10.))
                                .gap(px(8.))
                                .when(found.is_some(), |d| {
                                    d.child(button(
                                        "import-hyper",
                                        Tone::Primary,
                                        Some(IconName::Download),
                                        "Import settings",
                                        move |_, _, cx| {
                                            let notes = import(cx);
                                            state.update(cx, |state, cx| {
                                                state.notes = notes;
                                                cx.notify();
                                            });
                                        },
                                    ))
                                })
                                .child(reset),
                        )
                        .children(
                            notes
                                .into_iter()
                                .map(|note| description(note).mt(px(8.)).text_color(MUTED)),
                        ),
                ),
            ),
        )
        .into_any_element()
}
