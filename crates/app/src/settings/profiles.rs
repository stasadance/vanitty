//! The profile list and editor on the Profiles page.

use gpui::{
    AnyElement, AppContext as _, Context, Div, Empty, InteractiveElement as _, IntoElement as _,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _, px,
};
use vanitty_config::{Profile, Scope, Settings, TermConfig};

use super::binding::{Edits, view};
use super::profile_badge::{default_badge, profile_badge};
use super::profile_card::base_hero;
use super::theme::{self, BG1, BG3, CLEAR, LIT_BAR, MUTED, NARROW, SELECTED};
use super::ui::{IconName, Tone, button, card, column, mono, pressable, row, tooltip};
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

    pub(super) fn duplicate_profile(&mut self, index: usize, cx: &mut Context<Self>) {
        let copy = self.change_profiles(
            cx,
            |s| s.duplicate_profile(index),
            |i| Some(if i > index { i + 1 } else { i }),
        );
        if let Some(Some(copy)) = copy {
            self.profile = Scope::Profile(copy);
        }
    }

    pub(super) fn remove_profile(&mut self, index: usize, cx: &mut Context<Self>) {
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

    pub(super) fn move_profile(&mut self, from: usize, to: usize, cx: &mut Context<Self>) {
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
                        .children(Self::hero(index, window, cx))
                        .children(self.shell_rows(window, cx)),
                )
                .children(Self::overrides(index, window, cx)),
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
            .when(is_narrow, gpui::Styled::w_full)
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
