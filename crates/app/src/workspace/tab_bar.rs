//! The row of tabs, with the new tab button and its profile menu. Hidden
//! while there is only one tab.

use gpui::{
    AppContext as _, Context, DragMoveEvent, Empty, FontWeight, InteractiveElement as _,
    IntoElement, MouseButton, ParentElement as _, Pixels, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, deferred, div,
    prelude::FluentBuilder as _, px, rgb,
};
use gpui_kit::component::ActiveTheme as _;
use vanitty_config::profile_icon;

use super::Workspace;
use super::icons::{Glyph, icon, small_close};
use super::panes::PaneRequest;
use super::tabs::{Tab, TabId};
use super::title_bar::HEIGHT;
use crate::fonts::BUNDLED_MONO;
use crate::store::Store;
use crate::ui_theme::ACCENT;

const TAB_WIDTH: Pixels = px(200.);

/// The tab being dragged.
#[derive(Debug, Clone, Copy)]
struct DraggedTab(TabId);

/// Which of `count` equally wide tabs is `offset` into a bar of `width`.
fn tab_at(offset: Pixels, width: Pixels, count: usize) -> usize {
    #[allow(clippy::cast_precision_loss)]
    let place = (offset / width).clamp(0., 1.) * count as f32;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let index = place as usize;
    index.min(count.saturating_sub(1))
}

impl Workspace {
    pub(super) fn render_tab_bar(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let count = self.tabs.len();
        if count < 2 {
            return None;
        }
        let border = cx.theme().border;
        let tabs: Vec<_> = self
            .tabs
            .iter()
            .enumerate()
            .map(|(index, tab)| self.render_tab(index, tab, cx))
            .collect();
        Some(
            div()
                .id("tab-bar")
                .flex_shrink_0()
                .flex()
                .h(HEIGHT)
                .w_full()
                .bg(super::title_bar::background(cx))
                .child(
                    div()
                        .id("tabs")
                        .role(gpui::Role::TabList)
                        .flex()
                        .min_w_0()
                        .on_drag_move(cx.listener(
                            move |this, event: &DragMoveEvent<DraggedTab>, window, cx| {
                                let DraggedTab(tab) = *event.drag(cx);
                                let bounds = event.bounds;
                                let offset = event.event.position.x - bounds.left();
                                let index = tab_at(offset, bounds.size.width, count);
                                if this.tabs.reorder(tab, index) {
                                    this.changed(window, cx);
                                }
                            },
                        ))
                        .children(tabs),
                )
                .child(self.render_new_tab(cx))
                .child(div().flex_1().border_b_1().border_color(border)),
        )
    }

    fn has_activity(&self, tab: &Tab) -> bool {
        let panes = tab.root.panes();
        panes
            .iter()
            .any(|id| self.panes.get(id).is_some_and(|pane| pane.has_activity))
    }

    fn render_tab(
        &self,
        index: usize,
        tab: &Tab,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let id = tab.id;
        let title: SharedString = self.tab_title(tab, cx).into();
        let is_active = index == self.tabs.active_index();
        let has_activity = !is_active && self.has_activity(tab);
        let theme = cx.theme();
        let (foreground, hover) = (theme.foreground, theme.accent);
        div()
            .id(("tab", index))
            .role(gpui::Role::Tab)
            .aria_label(title.clone())
            .group("tab")
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(6.))
            .h_full()
            .w(TAB_WIDTH)
            .flex_shrink(1.)
            .min_w_0()
            .px(px(24.))
            .border_color(theme.border)
            .when(index > 0, gpui::Styled::border_l_1)
            .when(!is_active, |this| {
                this.border_b_1()
                    .text_color(theme.muted_foreground)
                    .hover(move |style| style.text_color(foreground))
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| this.select_tab(id, window, cx)),
            )
            .on_aux_click(
                cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                    if event.is_middle_click() {
                        this.close_tab(id, window, cx);
                    }
                }),
            )
            .on_drag(DraggedTab(id), |_, _, _, cx| cx.new(|_| Empty))
            .when(has_activity, |this| {
                this.child(
                    div()
                        .flex_shrink_0()
                        .size(px(6.))
                        .rounded_full()
                        .bg(rgb(ACCENT)),
                )
            })
            .child(div().min_w_0().truncate().child(title))
            .child(
                div()
                    .id("close")
                    .aria_label("Close Tab")
                    .occlude()
                    .absolute()
                    .right(px(6.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(16.))
                    .rounded_full()
                    .invisible()
                    .group_hover("tab", gpui::Styled::visible)
                    .hover(move |style| style.bg(hover))
                    .child(small_close())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.close_tab(id, window, cx);
                    })),
            )
    }

    fn render_new_tab(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let (foreground, hover) = (theme.foreground, theme.accent);
        let border = theme.border;
        let button = |glyph: Glyph, label: &'static str| {
            div()
                .id(label)
                .aria_label(label)
                .flex()
                .items_center()
                .h_full()
                .px(px(12.))
                .cursor_pointer()
                .text_color(theme.muted_foreground)
                .hover(move |style| style.bg(hover).text_color(foreground))
                .child(icon(glyph))
        };
        let has_profiles = Store::global(cx).resolved.profiles.len() > 1;
        let new_tab =
            button(Glyph::Plus, "New Tab").on_click(cx.listener(|this, _, window, cx| {
                this.new_tab(PaneRequest::default(), window, cx);
            }));
        let pick = has_profiles.then(|| {
            button(Glyph::ChevronDown, "New Tab with Profile").on_click(cx.listener(
                |this, _, _, cx| {
                    this.is_profile_menu_open = !this.is_profile_menu_open;
                    cx.notify();
                },
            ))
        });
        div()
            .relative()
            .flex_shrink_0()
            .flex()
            .h_full()
            .border_l_1()
            .border_b_1()
            .border_color(border)
            .child(new_tab)
            .children(pick)
            .when(self.is_profile_menu_open, |this| {
                this.child(deferred(Self::render_profiles(cx)).with_priority(1))
            })
    }

    fn render_profiles(cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let (border, hover) = (theme.border, theme.accent);
        let resolved = &Store::global(cx).resolved;
        let rows: Vec<_> = resolved
            .profiles
            .iter()
            .enumerate()
            .map(|(index, profile)| {
                let name = profile.name.clone();
                let label: SharedString = name.clone().into();
                div()
                    .id(("profile", index))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .h(HEIGHT)
                    .px(px(16.))
                    .whitespace_nowrap()
                    .cursor_pointer()
                    .hover(move |style| style.bg(hover))
                    .when(profile.name == resolved.default_profile, |this| {
                        this.font_weight(FontWeight::BOLD)
                    })
                    .child(
                        div()
                            .w(px(16.))
                            .flex()
                            .justify_center()
                            .font_family(BUNDLED_MONO)
                            .font_weight(FontWeight::NORMAL)
                            .text_size(px(14.))
                            .child(profile_icon(profile).to_owned()),
                    )
                    .child(label)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.is_profile_menu_open = false;
                        this.new_tab(PaneRequest::profile(Some(&name)), window, cx);
                    }))
            })
            .collect();
        div()
            .id("profiles")
            .occlude()
            .absolute()
            .top(HEIGHT)
            .right_0()
            .min_w(px(140.))
            .bg(theme.background)
            .border_1()
            .border_color(border)
            .shadow_lg()
            .on_mouse_down_out(cx.listener(|this, _, _: &mut Window, cx| {
                this.is_profile_menu_open = false;
                cx.notify();
            }))
            .children(rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_tab_under_the_pointer() {
        let at = |offset: f32| tab_at(px(offset), px(600.), 3);
        assert_eq!(
            [at(-50.), at(0.), at(199.), at(201.), at(599.), at(900.)],
            [0, 0, 0, 1, 2, 2]
        );
        assert_eq!(tab_at(px(10.), px(100.), 0), 0);
    }
}
