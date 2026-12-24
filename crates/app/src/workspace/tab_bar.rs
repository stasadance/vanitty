//! The row of tabs, with the new tab button and its profile menu. Hidden
//! while there is only one tab.

use gpui::{
    Anchor, App, AppContext as _, Context, DragMoveEvent, Empty, FontWeight,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, Pixels, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _, px, rgb,
};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu};
use vanitty_config::{Action, Command};

use super::Workspace;
use super::actions::RunCommand;
use super::panes::PaneRequest;
use super::tabs::{Tab, TabId};
use super::title_bar::{HEIGHT, ICON_SIZE};
use crate::settings::profile_badge::profile_badge;
use crate::store::Store;
use crate::ui::{IconName, dp, icon, row};
use crate::ui_theme::ACCENT;

const TAB_WIDTH: Pixels = dp(200.);
/// Tabs shrink to this; then the row scrolls.
const MIN_TAB_WIDTH: Pixels = dp(100.);

/// The tab being dragged.
#[derive(Debug, Clone, Copy)]
struct DraggedTab(TabId);

/// Which tab is at `x`, given where each ends. Past the last is the last.
fn tab_at(x: Pixels, ends: impl IntoIterator<Item = Pixels>) -> usize {
    let mut last = 0;
    for (index, end) in ends.into_iter().enumerate() {
        if x < end {
            return index;
        }
        last = index;
    }
    last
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
                        .overflow_x_scroll()
                        .track_scroll(&self.tab_scroll)
                        .on_drag_move(cx.listener(
                            move |this, event: &DragMoveEvent<DraggedTab>, window, cx| {
                                let DraggedTab(tab) = *event.drag(cx);
                                let scroll = &this.tab_scroll;
                                let ends = (0..count).map_while(|i| scroll.bounds_for_item(i));
                                let offset = scroll.offset().x;
                                let ends = ends.map(|tab| tab.right() + offset);
                                let index = tab_at(event.event.position.x, ends);
                                if this.tabs.reorder(tab, index) {
                                    this.changed(window, cx);
                                }
                            },
                        ))
                        .children(tabs),
                )
                .child(Self::render_new_tab(cx))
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
            .id(("tab", id.0))
            .role(gpui::Role::Tab)
            .aria_label(title.clone())
            .group("tab")
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .gap(dp(6.))
            .h_full()
            .w(TAB_WIDTH)
            .flex_shrink(1.)
            .min_w(MIN_TAB_WIDTH)
            .px(dp(24.))
            .border_color(theme.border)
            .when(index > 0, gpui::Styled::border_l_1)
            .when(!is_active, |this| {
                this.border_b_1().text_color(theme.muted_foreground)
            })
            // Set on the shown tab too: GPUI only notices the pointer leaving
            // while there is a hover style.
            .hover(move |style| style.text_color(foreground))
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
                        .size(dp(6.))
                        .rounded_full()
                        .bg(rgb(ACCENT)),
                )
            })
            .child(div().min_w_0().truncate().child(title))
            .child(
                div()
                    .id("close")
                    .aria_label("Close Tab")
                    .debug_selector(move || format!("close-tab:{index}"))
                    // Not `occlude`: the tab has to stay hovered, or this hides again.
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .absolute()
                    .right(dp(6.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(dp(16.))
                    .rounded_full()
                    .when(!is_active, |this| {
                        this.invisible().group_hover("tab", gpui::Styled::visible)
                    })
                    .hover(move |style| style.bg(hover))
                    .child(icon(IconName::X, 12.))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.close_tab(id, window, cx);
                    })),
            )
    }

    fn render_new_tab(cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let resolved = &Store::global(cx).resolved;
        let has_profiles = resolved.profiles.len() > 1;
        let button = |label: &'static str, name: IconName| {
            ghost_button(label)
                .icon(icon(name, ICON_SIZE))
                .text_color(cx.theme().muted_foreground)
                .rounded(px(0.))
                .h_full()
        };
        let new_tab =
            button("New Tab", IconName::Plus).on_click(cx.listener(|this, _, window, cx| {
                this.new_tab(PaneRequest::default(), window, cx);
            }));
        let pick = has_profiles.then(|| {
            button("New Tab with Profile", IconName::ChevronDown)
                .dropdown_menu_with_anchor(Anchor::TopRight, |menu, _, cx| list_profiles(menu, cx))
        });
        div()
            .flex_shrink_0()
            .flex()
            .h_full()
            .border_l_1()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(new_tab)
            .children(pick)
    }
}

/// A button with an icon that leaves the keyboard to the terminal.
pub fn ghost_button(label: &'static str) -> Button {
    Button::new(label)
        .accessibility_label(label)
        .tab_stop(false)
        .ghost()
}

/// Adds each profile with its icon, the default one in bold.
fn list_profiles(menu: PopupMenu, cx: &App) -> PopupMenu {
    let resolved = &Store::global(cx).resolved;
    resolved.profiles.iter().fold(menu, |menu, profile| {
        let name = profile.name.clone();
        let profile = profile.clone();
        let is_default = profile.name == resolved.default_profile;
        let command = RunCommand(Command::WithProfile(Action::TabNew, name.clone()));
        menu.menu_element(Box::new(command), move |_, _| {
            row()
                .gap(dp(10.))
                .child(profile_badge(&profile, 18.))
                .child(
                    div()
                        .when(is_default, |this| this.font_weight(FontWeight::BOLD))
                        .child(name.clone()),
                )
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_tab_under_the_pointer() {
        let at = |x: f32| tab_at(px(x), [200., 400., 600.].map(px));
        assert_eq!(
            [at(-50.), at(0.), at(199.), at(201.), at(599.), at(900.)],
            [0, 0, 0, 1, 2, 2]
        );
        assert_eq!(tab_at(px(10.), []), 0);
    }
}
