//! The editor of one profile: icon, name, and what its shell runs.

use gpui::{
    AnyElement, App, Context, Div, InteractiveElement as _, IntoElement as _, ParentElement as _,
    Styled as _, Window, div, prelude::FluentBuilder as _, px,
};
use gpui_kit::base::{Button, Popover};
use vanitty_config::keyedit::rename_profile;
use vanitty_config::profile_icon::PROFILE_ICONS;
use vanitty_config::registry::{PROFILE_ICON, PROFILE_NAME, fields_in};
use vanitty_config::{Category, FieldKind, Profile, Scope};

use super::binding::Binding;
use super::confirm::confirm;
use super::controls::{TextOptions, field_box, text_input};
use super::profile_badge::{default_badge, preset_badge, profile_badge};
use super::row::{RowStyle, error_line, setting_row};
use super::theme::{self, BG3, BORDER, BORDER2, FocusRing as _, MUTED, POPUP, TEXT};
use super::ui::{
    IconName, Tone, button, column, description, divide, icon, icon_button, pressable, row,
};
use super::window::SettingsWindow;
use crate::store::Store;

/// Renames a profile, along with keybindings that open it.
fn rename(index: usize, name: &str, cx: &mut App) -> Result<(), &'static str> {
    let store = Store::global(cx);
    let Some(old) = store.settings.profiles.get(index).map(|p| p.name.clone()) else {
        return Err("This profile is gone.");
    };
    let bindings = rename_profile(&store.user_bindings, &old, name.trim());
    let is_bound = bindings != store.user_bindings;
    Store::try_update(cx, |settings, _| settings.rename_profile(index, name))?;
    if is_bound {
        Store::update_keybindings(cx, bindings);
    }
    Ok(())
}

impl SettingsWindow {
    /// The profile's icon and name, and what can be done with it.
    pub(super) fn hero(
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let settings = &Store::global(cx).settings;
        let profile = settings.profiles.get(index)?.clone();
        let binding = Binding::new(Scope::Profile(index), PROFILE_NAME.key);
        let error = binding.error(cx);
        let write = binding.clone();
        let input = text_input(
            binding.id("name"),
            TextOptions {
                label: PROFILE_NAME.label.into(),
                interface_font: true,
                ..TextOptions::default()
            },
            move |cx| {
                let profiles = &Store::global(cx).settings.profiles;
                let name = profiles.get(index).map(|p| p.name.clone());
                name.unwrap_or_default().into()
            },
            move |text, cx| write.settle(rename(index, text, cx), cx),
            window,
            cx,
        );
        Some(
            row()
                .gap(px(12.))
                .p(px(14.))
                .border_b_1()
                .border_color(BORDER)
                .child(icon_picker(index, &profile))
                .child(
                    column()
                        .flex_1()
                        .min_w_0()
                        .gap(px(4.))
                        .child(
                            row()
                                .flex_wrap()
                                .gap(px(8.))
                                .child(
                                    field_box(&input, error.is_some(), None, window, cx)
                                        .min_w(px(100.))
                                        .h(px(32.)),
                                )
                                .child(Self::tools(index, window, cx)),
                        )
                        .children(error.map(error_line)),
                )
                .into_any_element(),
        )
    }

    /// Make default, move, duplicate and delete.
    fn tools(index: usize, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let settings = &Store::global(cx).settings;
        let count = settings.profiles.len();
        let is_default = settings.default_profile_index() == Some(index);
        let make_default = cx.listener(move |_, _, _, cx| {
            Store::update(cx, |settings| {
                if let Some(profile) = settings.profiles.get(index) {
                    settings.default_profile.clone_from(&profile.name);
                }
            });
        });
        let step = |id: &'static str, icon, label, to: usize, cx: &mut Context<Self>| {
            icon_button(
                id,
                icon,
                label,
                cx.listener(move |this, _, _, cx| this.move_profile(index, to, cx)),
            )
        };
        let this = cx.entity();
        let delete = confirm(
            format!("delete-profile:{index}"),
            Some(IconName::Trash),
            "Delete profile",
            "Delete?",
            move |_, cx| this.update(cx, |this, cx| this.remove_profile(index, cx)),
            window,
            cx,
        );
        row()
            .flex_none()
            .child(
                if is_default {
                    button(
                        "make-default",
                        Tone::Ghost,
                        Some(IconName::Star),
                        "Default",
                        |_, _, _| {},
                    )
                    .disabled(true)
                } else {
                    button(
                        "make-default",
                        Tone::Normal,
                        Some(IconName::Star),
                        "Make default",
                        make_default,
                    )
                }
                .mr(px(4.)),
            )
            .when(index > 0, |d| {
                d.child(step(
                    "move-up",
                    IconName::ChevronUp,
                    "Move up",
                    index - 1,
                    cx,
                ))
            })
            .when(index + 1 < count, |d| {
                d.child(step(
                    "move-down",
                    IconName::ChevronDown,
                    "Move down",
                    index + 1,
                    cx,
                ))
            })
            .child(icon_button(
                "duplicate-profile",
                IconName::Copy,
                "Duplicate profile",
                cx.listener(move |this, _, _, cx| this.duplicate_profile(index, cx)),
            ))
            .when(count > 1, |d| d.child(delete))
    }

    /// Shell, arguments, folder and environment of the chosen profile.
    pub(super) fn shell_rows(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let style = RowStyle {
            stacked: true,
            ..RowStyle::default()
        };
        let rows: Vec<AnyElement> = fields_in(Category::Profiles)
            .filter(|f| f.profile && f.kind != FieldKind::Profiles)
            .filter_map(|field| setting_row(field, self.profile, style, window, cx))
            .collect();
        divide(rows).collect()
    }
}

/// The heading of the settings every profile starts from.
pub fn base_hero() -> Div {
    row()
        .gap(px(12.))
        .p(px(14.))
        .border_b_1()
        .border_color(BORDER)
        .child(default_badge(48.))
        .child(
            column()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .text_size(px(14.))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .child("Default"),
                )
                .child(
                    description(
                        "Every profile starts from these values and from all other settings pages.",
                    )
                    .mt(px(3.)),
                ),
        )
}

fn set_icon(index: usize, icon: Option<String>, cx: &mut App) {
    Store::update(cx, |settings| {
        if let Some(profile) = settings.profiles.get_mut(index) {
            profile.icon = icon;
        }
    });
}

/// The profile's icon, which opens the presets and a field for any glyph.
fn icon_picker(index: usize, profile: &Profile) -> AnyElement {
    let badge = profile_badge(profile, 48.);
    let current = profile.icon.clone();
    let trigger = Button::new("profile-icon")
        .accessibility_label("Change icon")
        .focus_ring()
        .cursor_pointer()
        .rounded(px(12.))
        .hover(|s| s.opacity(0.85))
        .child(badge);
    Popover::new(("icon-popover", index))
        .offset(px(6.))
        .trigger_with(move |_, _, _| trigger.into_any_element())
        .content(move |_, window, cx| {
            let popover = cx.entity();
            let cell = |name: &'static str, face: Div, icon: Option<String>, is_on: bool| {
                let popover = popover.clone();
                pressable(name, name, move |_, window, cx| {
                    set_icon(index, icon.clone(), cx);
                    popover.update(cx, |popover, cx| popover.dismiss(window, cx));
                })
                .selected(is_on)
                .flex_col()
                .w(px(52.))
                .py(px(6.))
                .gap(px(4.))
                .rounded(px(7.))
                .text_size(px(9.5))
                .line_height(px(12.))
                .text_color(if is_on { TEXT } else { MUTED })
                .when(is_on, |b| b.bg(BG3))
                .hover(|s| s.bg(BG3))
                .child(face)
                .child(name)
            };
            let automatic = cell(
                "automatic",
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(30.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(BORDER2)
                    .child(icon(IconName::WandSparkles, 14.).text_color(MUTED)),
                None,
                current.is_none(),
            );
            let presets = PROFILE_ICONS.iter().map(|&(name, glyph)| {
                let is_on = current.as_deref() == Some(name);
                cell(
                    name,
                    preset_badge(name, glyph, 30.),
                    Some(name.into()),
                    is_on,
                )
            });
            let grid = row()
                .flex_wrap()
                .gap(px(2.))
                .child(automatic)
                .children(presets);
            let glyph = text_input(
                format!("icon-glyph:{index}").into(),
                TextOptions {
                    placeholder: "Any Nerd Font glyph".into(),
                    label: PROFILE_ICON.description.into(),
                    ..TextOptions::default()
                },
                move |cx| {
                    let profile = Store::global(cx).settings.profiles.get(index);
                    let icon = profile.and_then(|p| p.icon.clone()).unwrap_or_default();
                    let is_preset = PROFILE_ICONS.iter().any(|(name, _)| *name == icon);
                    if is_preset { "".into() } else { icon.into() }
                },
                move |text, cx| {
                    let text = text.trim();
                    set_icon(index, (!text.is_empty()).then(|| text.to_owned()), cx);
                    true
                },
                window,
                cx,
            );
            column()
                .w(px(292.))
                .p(px(10.))
                .gap(px(10.))
                .bg(POPUP)
                .border_1()
                .border_color(BORDER2)
                .rounded(px(10.))
                .shadow(theme::popup_shadow())
                .child(grid)
                .child(row().child(field_box(&glyph, false, None, window, cx)))
        })
        .into_any_element()
}
