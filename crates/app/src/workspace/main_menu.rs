//! The panel under the menu button: what people do most as buttons, and a
//! search over every other command.

use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, Render, ScrollHandle,
    SharedString, Stateful, StatefulInteractiveElement as _, Styled as _, Subscription, WeakEntity,
    Window, deferred, div, prelude::FluentBuilder as _,
};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use vanitty_config::registry::matches_words;
use vanitty_config::{Action, Command, WindowControls, key_caps};

use super::Workspace;
use super::menus::{self, Named};
use super::title_bar::HEIGHT;
use crate::keys::canonical_key;
use crate::settings::profile_badge::profile_badge;
use crate::settings::ui::tooltip;
use crate::store::{PLATFORM, Store};
use crate::ui::{IconName, column, dp, icon, row};

const WIDTH: f32 = 300.;

/// The buttons on top.
const TILES: [(IconName, Action); 4] = [
    (IconName::Plus, Action::TabNew),
    (IconName::Columns2, Action::PaneSplitRight),
    (IconName::Rows2, Action::PaneSplitDown),
    (IconName::AppWindow, Action::WindowNew),
];

/// The rows under the text size.
const LINKS: [(IconName, &str, Action); 4] = [
    (IconName::Palette, "Themes", Action::WindowThemes),
    (
        IconName::LayoutTemplate,
        "Open a saved layout",
        Action::WindowOpenLayout,
    ),
    (
        IconName::Keyboard,
        "Keyboard shortcuts",
        Action::WindowKeybindings,
    ),
    (IconName::Settings, "Settings", Action::WindowPreferences),
];

/// The buttons at the bottom, which never scroll away.
const FOOTER: [(IconName, &str, Action); 2] = [
    (
        IconName::RefreshCw,
        "Check for updates",
        Action::AppCheckForUpdates,
    ),
    (IconName::Info, "About", Action::AppAbout),
];

const PROFILE_HEIGHT: f32 = 30.;
/// More rows of profiles than this scroll.
const PROFILE_ROWS: f32 = 3.;

/// What the panel asks its window to do.
pub enum MenuEvent {
    Close,
    /// Close, then run a command.
    Run(Command),
    /// Run a command and stay open.
    Adjust(Action),
}

pub struct MainMenu {
    workspace: WeakEntity<Workspace>,
    search: Entity<InputState>,
    /// Which search result Enter runs.
    selected: usize,
    scroll: ScrollHandle,
    _subscriptions: [Subscription; 2],
}

impl EventEmitter<MenuEvent> for MainMenu {}

impl Focusable for MainMenu {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.search.focus_handle(cx)
    }
}

/// A command's first shortcut, such as "Ctrl+Shift+T".
fn shortcut(command: &Command, cx: &App) -> Option<SharedString> {
    let key = Store::global(cx).keymap.key_for(command)?;
    let glue = if cfg!(target_os = "macos") { "" } else { "+" };
    Some(key_caps(PLATFORM, key).join(glue).into())
}

fn caption(text: &str, cx: &App) -> gpui::Div {
    div()
        .px(dp(8.))
        .pt(dp(8.))
        .pb(dp(3.))
        .text_size(dp(10.))
        .text_color(cx.theme().muted_foreground)
        .child(text.to_uppercase())
}

/// A box that lights up under the pointer.
fn choice(id: impl Into<gpui::ElementId>, label: &SharedString, cx: &App) -> Stateful<gpui::Div> {
    let hover = cx.theme().accent;
    div()
        .id(id)
        .role(gpui::Role::Button)
        .aria_label(label.clone())
        .rounded(dp(6.))
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
}

impl MainMenu {
    pub fn new(
        workspace: WeakEntity<Workspace>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search all commands"));
        let typed = cx.subscribe(&search, |this, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                this.selected = 0;
                this.scroll.scroll_to_item(0);
                cx.notify();
            }
        });
        // The text field would take Enter and the arrows first.
        let this = cx.weak_entity();
        let keys = cx.intercept_keystrokes(move |event, window, cx| {
            let key = canonical_key(&event.keystroke);
            let is_done = this.update(cx, |this, cx| {
                this.focus_handle(cx).is_focused(window) && this.on_key(&key, cx)
            });
            if is_done.unwrap_or(false) {
                cx.stop_propagation();
            }
        });
        Self {
            workspace,
            search,
            selected: 0,
            scroll: ScrollHandle::new(),
            _subscriptions: [typed, keys],
        }
    }

    /// The commands that match the search. None while there is none.
    fn found(&self, cx: &App) -> Option<Vec<Named>> {
        let query = self.search.read(cx).value();
        let query = query.trim();
        (!query.is_empty()).then(|| {
            let mut all = menus::commands(cx);
            all.retain(|named| matches_words(query, &[&named.label, named.section]));
            all
        })
    }

    fn on_key(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        if key == "esc" {
            cx.emit(MenuEvent::Close);
            return true;
        }
        let Some(found) = self.found(cx) else {
            return false;
        };
        let last = found.len().saturating_sub(1);
        match key {
            "up" => self.selected = self.selected.checked_sub(1).unwrap_or(last),
            "down" if self.selected >= last => self.selected = 0,
            "down" => self.selected += 1,
            "enter" => {
                if let Some(named) = found.into_iter().nth(self.selected) {
                    cx.emit(MenuEvent::Run(named.command));
                }
            }
            _ => return false,
        }
        self.scroll.scroll_to_item(self.selected);
        cx.notify();
        true
    }

    /// A row that runs a command.
    fn line(
        id: impl Into<gpui::ElementId>,
        start: impl IntoElement,
        label: SharedString,
        command: Command,
        cx: &Context<Self>,
    ) -> Stateful<gpui::Div> {
        let keys = shortcut(&command, cx);
        choice(id, &label, cx)
            .flex()
            .flex_none()
            .items_center()
            .gap(dp(10.))
            .h(dp(30.))
            .px(dp(8.))
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(MenuEvent::Run(command.clone()))))
            .child(start)
            .child(div().flex_1().min_w_0().truncate().child(label))
            .children(keys.map(|keys| {
                div()
                    .flex_none()
                    .text_size(dp(10.5))
                    .text_color(cx.theme().muted_foreground)
                    .child(keys)
            }))
    }

    fn results(&self, found: Vec<Named>, cx: &Context<Self>) -> AnyElement {
        if found.is_empty() {
            return div()
                .p(dp(16.))
                .text_center()
                .text_color(cx.theme().muted_foreground)
                .child("No commands match.")
                .into_any_element();
        }
        let selected = cx.theme().accent;
        let rows = found.into_iter().enumerate().map(|(index, named)| {
            let section = div()
                .flex_none()
                .w(dp(52.))
                .text_size(dp(10.5))
                .text_color(cx.theme().muted_foreground)
                .child(named.section);
            Self::line(("found", index), section, named.label, named.command, cx)
                .when(index == self.selected, |this| this.bg(selected))
        });
        column()
            .id("results")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .p(dp(6.))
            .children(rows)
            .into_any_element()
    }

    fn tiles(cx: &Context<Self>) -> impl IntoElement + use<> {
        row()
            .flex_none()
            .gap(dp(4.))
            .children(TILES.map(|(name, action)| {
                let label = SharedString::from(action.label());
                let hint = match shortcut(&action.into(), cx) {
                    Some(keys) => format!("{label} ({keys})").into(),
                    None => label.clone(),
                };
                choice(action.id(), &label, cx)
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .h(dp(30.))
                    .tooltip(tooltip(hint))
                    .on_click(
                        cx.listener(move |_, _, _, cx| cx.emit(MenuEvent::Run(action.into()))),
                    )
                    .child(icon(name, 17.))
            }))
    }

    /// Opens a tab with a profile, when there's more than one.
    fn profiles(cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let profiles = &Store::global(cx).resolved.profiles;
        (profiles.len() > 1).then(|| {
            let cells = profiles.iter().enumerate().map(|(index, profile)| {
                let label = SharedString::from(profile.name.clone());
                let command = Command::WithProfile(Action::TabNew, profile.name.clone());
                choice(("profile", index), &label, cx)
                    .flex()
                    .items_center()
                    .gap(dp(8.))
                    .min_w_0()
                    .h(dp(PROFILE_HEIGHT))
                    .px(dp(8.))
                    .on_click(
                        cx.listener(move |_, _, _, cx| cx.emit(MenuEvent::Run(command.clone()))),
                    )
                    .child(profile_badge(profile, 18.))
                    .child(div().flex_1().min_w_0().truncate().child(label))
            });
            column()
                .flex_none()
                .child(caption("New tab with", cx))
                .child(
                    div()
                        .id("profiles")
                        .max_h(dp(PROFILE_HEIGHT * PROFILE_ROWS))
                        .overflow_y_scroll()
                        .child(div().grid().grid_cols(2).gap_x(dp(4.)).children(cells)),
                )
        })
    }

    fn footer(cx: &Context<Self>) -> impl IntoElement + use<> {
        row()
            .flex_none()
            .gap(dp(4.))
            .px(dp(6.))
            .py(dp(3.))
            .border_t_1()
            .border_color(cx.theme().border)
            .children(FOOTER.map(|(name, label, action)| {
                choice(action.id(), &action.label().into(), cx)
                    .debug_selector(|| action.id().into())
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(dp(8.))
                    .h(dp(27.))
                    .on_click(
                        cx.listener(move |_, _, _, cx| cx.emit(MenuEvent::Run(action.into()))),
                    )
                    .child(icon(name, 14.))
                    .child(label)
            }))
    }

    fn text_size(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        // Gone only while its window closes.
        let zoom = self
            .workspace
            .upgrade()
            .map_or(0., |workspace| workspace.read(cx).zoom);
        let size = Store::global(cx).resolved.term.font_size + f64::from(zoom);
        let step = |label: &'static str, name: IconName, action: Action| {
            choice(label, &label.into(), cx)
                .flex()
                .items_center()
                .justify_center()
                .size(dp(26.))
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(MenuEvent::Adjust(action))))
                .child(icon(name, 14.))
        };
        row()
            .flex_none()
            .h(dp(30.))
            .pl(dp(8.))
            .gap(dp(10.))
            .child(icon(IconName::ALargeSmall, 16.))
            .child(div().flex_1().child("Text size"))
            .child(
                row()
                    .child(step("Smaller text", IconName::Minus, Action::ZoomOut))
                    .child(
                        choice("reset-size", &"Reset text size".into(), cx)
                            .min_w(dp(30.))
                            .py(dp(4.))
                            .text_center()
                            .on_click(cx.listener(|_, _, _, cx| {
                                cx.emit(MenuEvent::Adjust(Action::ZoomReset));
                            }))
                            .child(size.to_string()),
                    )
                    .child(step("Larger text", IconName::Plus, Action::ZoomIn)),
            )
    }

    fn home(&self, cx: &Context<Self>) -> AnyElement {
        let line = || div().my(dp(6.)).h(gpui::px(1.)).bg(cx.theme().border);
        let links = LINKS.map(|(name, label, action)| {
            Self::line(
                action.id(),
                icon(name, 16.),
                label.into(),
                action.into(),
                cx,
            )
            .debug_selector(|| action.id().into())
        });
        column()
            .id("home")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p(dp(6.))
            .child(Self::tiles(cx))
            .children(Self::profiles(cx))
            .child(line().flex_none())
            .child(self.text_size(cx))
            .children(links)
            .into_any_element()
    }
}

impl Render for MainMenu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (body, footer) = match self.found(cx) {
            Some(found) => (self.results(found, cx), None),
            None => (self.home(cx), Some(Self::footer(cx))),
        };
        let theme = cx.theme();
        let room = window.viewport_size().height - HEIGHT - dp(48.);
        column()
            .occlude()
            .w(dp(WIDTH))
            .max_h(room.min(dp(460.)))
            .bg(theme.popover)
            .text_color(theme.popover_foreground)
            .border_1()
            .border_color(theme.border)
            .rounded(dp(10.))
            .shadow_lg()
            .overflow_hidden()
            .child(
                row()
                    .flex_none()
                    .gap(dp(4.))
                    .pl(dp(14.))
                    .py(dp(4.))
                    .border_b_1()
                    .border_color(theme.border)
                    .child(icon(IconName::Search, 14.).text_color(theme.muted_foreground))
                    .child(Input::new(&self.search).appearance(false)),
            )
            .child(body)
            .children(footer)
    }
}

/// The open panel.
pub struct OpenMenu {
    view: Entity<MainMenu>,
    /// What had the keyboard before.
    before: Option<FocusHandle>,
    _events: Subscription,
}

impl Workspace {
    /// Opens the panel, or closes it. False on macOS, whose menu bar has it all.
    pub(super) fn toggle_main_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if cfg!(target_os = "macos") {
            return false;
        }
        if self.main_menu.is_some() {
            self.close_main_menu(window, cx);
            return true;
        }
        let workspace = cx.weak_entity();
        let before = window.focused(cx);
        let view = cx.new(|cx| MainMenu::new(workspace, window, cx));
        view.focus_handle(cx).focus(window, cx);
        let events = cx.subscribe_in(&view, window, |this, _, event, window, cx| match event {
            MenuEvent::Close => this.close_main_menu(window, cx),
            MenuEvent::Run(command) => {
                this.close_main_menu(window, cx);
                this.run_from_menu(command, window, cx);
            }
            MenuEvent::Adjust(action) => {
                this.run(&(*action).into(), window, cx);
                cx.notify();
            }
        });
        self.main_menu = Some(OpenMenu {
            view,
            before,
            _events: events,
        });
        cx.notify();
        true
    }

    pub(super) fn close_main_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(menu) = self.main_menu.take() {
            match menu.before {
                Some(before) => before.focus(window, cx),
                None => self.focus_active(window, cx),
            }
            cx.notify();
        }
    }

    /// The panel over everything else. A press next to it closes it.
    pub(super) fn render_main_menu(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let menu = self.main_menu.as_ref()?;
        let controls = Store::global(cx).settings.show_window_controls;
        let close = |button| {
            (
                button,
                cx.listener(|this, _: &gpui::MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.close_main_menu(window, cx);
                }),
            )
        };
        let (left, on_left) = close(MouseButton::Left);
        let (right, on_right) = close(MouseButton::Right);
        Some(deferred(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .on_mouse_down(left, on_left)
                .on_mouse_down(right, on_right)
                .child(
                    div()
                        .absolute()
                        .top(HEIGHT)
                        .map(|this| {
                            if controls == WindowControls::Left {
                                this.right(dp(6.))
                            } else {
                                this.left(dp(6.))
                            }
                        })
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                        .child(menu.view.clone()),
                ),
        ))
    }
}
