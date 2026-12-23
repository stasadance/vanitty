//! The profile list and editor on the Profiles page.

use gpui::{
    AnyElement, App, AppContext as _, Context, Div, Empty, InteractiveElement as _,
    IntoElement as _, ParentElement as _, StatefulInteractiveElement as _, Styled as _, Window,
    div, prelude::FluentBuilder as _, px,
};
use gpui_kit::base::{Button, Popover};
use vanitty_config::keyedit::rename_profile;
use vanitty_config::profile_icon::PROFILE_ICONS;
use vanitty_config::registry::{PROFILE_ICON, PROFILE_NAME, fields_in};
use vanitty_config::{Category, FieldKind, Profile, Scope, Settings, TermConfig};

use super::binding::{Binding, Edits, view};
use super::confirm::confirm;
use super::controls::{TextOptions, field_box, text_input};
use super::profile_badge::{default_badge, preset_badge, profile_badge};
use super::row::{RowStyle, error_line, setting_row};
use super::theme::{
    self, BG1, BG3, BORDER, BORDER2, CLEAR, FocusRing as _, LIT_BAR, MUTED, NARROW, POPUP,
    SELECTED, TEXT,
};
use super::ui::{
    IconName, Tone, button, card, column, description, divide, icon, icon_button, mono, pressable,
    row, tooltip,
};
use super::window::SettingsWindow;
use crate::store::Store;

/// A profile being dragged to another place.
struct DragProfile(usize);

/// Where the profile at `index` goes when `from` moves to `to`.
fn moved(index: usize, from: usize, to: usize) -> usize {
    if index == from {
        to
    } else if from < index && index <= to {
        index - 1
    } else if to <= index && index < from {
        index + 1
    } else {
        index
    }
}

/// The command a profile runs, for the list.
fn command_line(config: &TermConfig) -> String {
    let shell = if config.shell.is_empty() {
        "Default shell"
    } else {
        &config.shell
    };
    std::iter::once(shell)
        .chain(config.shell_args.iter().map(String::as_str))
        .collect::<Vec<_>>()
        .join(" ")
}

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
    /// Changes the profile list, and keeps pointing at the same profiles:
    /// `place` says where each one went.
    fn change_profiles<T>(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Settings) -> T,
        place: impl Fn(usize) -> Option<usize>,
    ) -> Option<T> {
        let mut result = None;
        // Messages are kept by index too.
        Edits::clear(cx);
        for scope in [&mut self.scope, &mut self.profile] {
            if let Scope::Profile(index) = *scope {
                *scope = place(index).map_or(Scope::Default, Scope::Profile);
            }
        }
        Store::update(cx, |settings| result = Some(change(settings)));
        cx.notify();
        result
    }

    fn add_profile(&mut self, profile: Profile, cx: &mut Context<Self>) {
        if let Some(index) = self.change_profiles(cx, |s| s.add_profile(profile), Some) {
            self.profile = Scope::Profile(index);
        }
    }

    fn duplicate_profile(&mut self, index: usize, cx: &mut Context<Self>) {
        let copy = self.change_profiles(
            cx,
            |s| s.duplicate_profile(index),
            |i| Some(if i > index { i + 1 } else { i }),
        );
        if let Some(Some(copy)) = copy {
            self.profile = Scope::Profile(copy);
        }
    }

    fn remove_profile(&mut self, index: usize, cx: &mut Context<Self>) {
        // The last profile stays.
        let count = Store::global(cx).settings.profiles.len();
        if count < 2 {
            return;
        }
        self.change_profiles(
            cx,
            |s| s.remove_profile(index),
            |i| (i != index).then_some(if i > index { i - 1 } else { i }),
        );
        self.profile = Scope::Profile(index.min(count - 2));
    }

    fn move_profile(&mut self, from: usize, to: usize, cx: &mut Context<Self>) {
        if to < Store::global(cx).settings.profiles.len() {
            self.change_profiles(
                cx,
                |s| s.move_profile(from, to),
                |i| Some(moved(i, from, to)),
            );
        }
    }

    /// The list of profiles beside the editor of the chosen one.
    pub(super) fn profile_editor(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let is_narrow = window.viewport_size().width < NARROW;
        let editor = match self.profile {
            Scope::Default => column().child(
                card()
                    .child(base_hero())
                    .children(self.shell_rows(window, cx)),
            ),
            Scope::Profile(index) => column()
                .child(
                    card()
                        .children(self.hero(index, window, cx))
                        .children(self.shell_rows(window, cx)),
                )
                .children(self.overrides(index, window, cx)),
        };
        div()
            .flex()
            .debug_selector(|| "setting:profiles".into())
            .items_start()
            .gap(px(14.))
            .when(is_narrow, |d| d.flex_col().items_stretch())
            .child(self.profile_list(is_narrow, cx))
            .child(editor.flex_1().min_w_0())
            .into_any_element()
    }

    fn profile_list(&self, is_narrow: bool, cx: &mut Context<Self>) -> Div {
        let store = Store::global(cx);
        let profiles = store.settings.profiles.clone();
        let is_known = |p: &&Profile| !profiles.iter().any(|own| own.name == p.name);
        let found: Vec<Profile> = store
            .resolved
            .profiles
            .iter()
            .filter(is_known)
            .cloned()
            .collect();
        let base = self.list_item(
            Scope::Default,
            "Default",
            "Base for all profiles".into(),
            default_badge(30.),
            false,
            cx,
        );
        let items: Vec<_> = profiles
            .iter()
            .enumerate()
            .map(|(i, profile)| {
                let scope = Scope::Profile(i);
                let is_default = Store::global(cx).settings.default_profile_index() == Some(i);
                let about = command_line(view(scope, cx).term());
                let badge = profile_badge(profile, 30.);
                let item = self.list_item(scope, &profile.name, about, badge, is_default, cx);
                div()
                    .id(("profile", i))
                    .rounded(px(9.))
                    .on_drag(DragProfile(i), |_, _, _, cx| cx.new(|_| Empty))
                    .drag_over::<DragProfile>(|s, _, _, _| s.bg(BG3))
                    .on_drop(cx.listener(move |this, dragged: &DragProfile, _, cx| {
                        this.move_profile(dragged.0, i, cx);
                    }))
                    .child(item)
            })
            .collect();
        let add = button(
            "new-profile",
            Tone::Ghost,
            Some(IconName::Plus),
            "New profile",
            cx.listener(|this, _, _, cx| this.add_profile(Profile::named("New profile"), cx)),
        );
        let found: Vec<_> = found
            .into_iter()
            .map(|profile| {
                button(
                    format!("add:{}", profile.name),
                    Tone::Ghost,
                    Some(IconName::Plus),
                    profile.name.clone(),
                    cx.listener(move |this, _, _, cx| this.add_profile(profile.clone(), cx)),
                )
                .tooltip(tooltip(
                    "Found on this computer. Add it to change its settings.",
                ))
            })
            .collect();
        column()
            .flex_none()
            .w(px(200.))
            .gap(px(4.))
            .when(is_narrow, |d| d.w_full())
            .child(base)
            .children(items)
            .child(row().mt(px(4.)).flex_wrap().child(add).children(found))
    }

    fn list_item(
        &self,
        scope: Scope,
        name: &str,
        about: String,
        badge: Div,
        is_default: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let is_open = self.profile == scope;
        let stripe = div()
            .absolute()
            .left(px(-1.))
            .top(px(8.))
            .bottom(px(8.))
            .w(px(3.))
            .rounded(px(2.))
            .bg(SELECTED);
        let mark = div()
            .flex_none()
            .px(px(5.))
            .rounded(px(4.))
            .bg(theme::brand_tint(135., 0.22, 0.22))
            .text_size(px(9.5))
            .line_height(px(14.))
            .font_weight(gpui::FontWeight::BOLD)
            .text_color(theme::TAG_PURPLE[0])
            .child("DEFAULT");
        pressable(
            format!("profile:{scope:?}"),
            name.to_owned(),
            cx.listener(move |this, _, _, cx| {
                this.profile = scope;
                cx.notify();
            }),
        )
        .selected(is_open)
        .relative()
        .w_full()
        .gap(px(10.))
        .p(px(8.))
        .rounded(px(9.))
        .border_1()
        .border_color(if is_open { LIT_BAR } else { CLEAR })
        .hover(|s| s.bg(BG1))
        .when(is_open, |b| b.bg(BG1).child(stripe))
        .child(badge)
        .child(
            column()
                .flex_1()
                .min_w_0()
                .child(
                    row()
                        .gap(px(6.))
                        .child(
                            div()
                                .truncate()
                                .text_size(px(12.5))
                                .line_height(px(17.))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .child(name.to_owned()),
                        )
                        .when(is_default, |d| d.child(mark)),
                )
                .child(
                    mono()
                        .truncate()
                        .text_size(px(10.5))
                        .line_height(px(15.))
                        .text_color(MUTED)
                        .child(about),
                ),
        )
        .into_any_element()
    }

    /// The profile's icon and name, and what can be done with it.
    fn hero(
        &self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let settings = &Store::global(cx).settings;
        let profile = settings.profiles.get(index)?.clone();
        let count = settings.profiles.len();
        let is_default = settings.default_profile_index() == Some(index);
        let binding = Binding::new(Scope::Profile(index), PROFILE_NAME.key);
        let error = binding.error(cx);
        let (write, name) = (binding.clone(), profile.name.clone());
        let input = text_input(
            binding.id("name"),
            TextOptions {
                label: PROFILE_NAME.label.into(),
                interface_font: true,
                ..TextOptions::default()
            },
            move |cx| {
                let profiles = &Store::global(cx).settings.profiles;
                profiles
                    .get(index)
                    .map(|p| p.name.clone())
                    .unwrap_or_default()
                    .into()
            },
            move |text, cx| write.settle(rename(index, text, cx), cx),
            window,
            cx,
        );
        let make_default = cx.listener(move |_, _, _, cx| {
            let name = name.clone();
            Store::update(cx, |settings| settings.default_profile = name);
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
        let tools = row()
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
            .when(count > 1, |d| d.child(delete));
        Some(
            row()
                .gap(px(12.))
                .p(px(14.))
                .border_b_1()
                .border_color(BORDER)
                .child(icon_picker(index, &profile, window, cx))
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
                                .child(tools),
                        )
                        .children(error.map(error_line)),
                )
                .into_any_element(),
        )
    }

    /// Shell, arguments, folder and environment of the chosen profile.
    fn shell_rows(&self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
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
fn base_hero() -> Div {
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
fn icon_picker(index: usize, profile: &Profile, _: &mut Window, _: &mut App) -> AnyElement {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_after_a_move() {
        for (from, to) in [(0, 2), (2, 0), (1, 1), (3, 1)] {
            let mut names = vec!["a", "b", "c", "d"];
            let before = names.clone();
            let name = names.remove(from);
            names.insert(to, name);
            for (i, name) in before.iter().enumerate() {
                assert_eq!(names[moved(i, from, to)], *name, "{from} to {to}");
            }
        }
    }

    #[test]
    fn command_lines() {
        let mut config = TermConfig::default();
        assert_eq!(command_line(&config), "Default shell --login");
        config.shell = "/bin/zsh".into();
        config.shell_args.clear();
        assert_eq!(command_line(&config), "/bin/zsh");
    }
}
