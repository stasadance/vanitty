//! Importing Hyper's config and starting over, on the Session page.

use gpui::{
    AnyElement, App, IntoElement as _, ParentElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _,
};
use vanitty_config::find_hyper_config;
use vanitty_config::storage::SETTINGS_BACKUP;

use super::binding::Edits;
use super::confirm::confirm;
use super::theme::{self, MUTED, TEXT};
use super::ui::{
    IconName, Tone, button, card, column, description, dp, heading, icon, medium, row,
};
use crate::store::Store;

/// What's known about the Hyper config, and what the last import said.
struct Migration {
    found: Option<String>,
    notes: Vec<String>,
}

/// Imports Hyper's settings and keybindings. Returns what to tell about it,
/// and what didn't come across.
pub fn import_hyper(cx: &mut App) -> Result<(String, Vec<String>), String> {
    let notes = Store::import_hyper(cx)
        .map_err(|error| format!("Couldn't import your Hyper config: {error:#}"))?;
    Edits::clear(cx);
    let text =
        format!("Imported your Hyper config. Your previous settings are in {SETTINGS_BACKUP}.");
    Ok((text, notes))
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
                    format!(
                        "All settings are back to default. The old ones are in {SETTINGS_BACKUP}."
                    )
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
        .size(dp(40.))
        .rounded(dp(9.))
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
            card().p(dp(16.)).child(
                div().flex().gap(dp(14.)).child(picture).child(
                    column()
                        .flex_1()
                        .min_w_0()
                        .child(medium(title))
                        .child(description(about).mt(dp(3.)))
                        .child(
                            row()
                                .mt(dp(10.))
                                .gap(dp(8.))
                                .when(found.is_some(), |d| {
                                    d.child(button(
                                        "import-hyper",
                                        Tone::Primary,
                                        Some(IconName::Download),
                                        "Import settings",
                                        move |_, _, cx| {
                                            let notes = match import_hyper(cx) {
                                                Ok((text, notes)) => {
                                                    std::iter::once(text).chain(notes).collect()
                                                }
                                                Err(error) => vec![error],
                                            };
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
                                .map(|note| description(note).mt(dp(8.)).text_color(MUTED)),
                        ),
                ),
            ),
        )
        .into_any_element()
}
