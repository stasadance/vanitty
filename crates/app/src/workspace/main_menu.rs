//! The panel under the menu button: what people do most as buttons, and a
//! search over every other command.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    Anchor, AnyElement, App, AppContext as _, Bounds, Context, Entity, EventEmitter, FocusHandle,
    Focusable, HoverListenerMode, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, Pixels, Render, ScrollHandle, SharedString, Stateful,
    StatefulInteractiveElement as _, Styled as _, Subscription, Task, WeakEntity, Window, anchored,
    canvas, deferred, div, point, prelude::FluentBuilder as _, px,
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

/// The rows at the bottom.
const LINKS: [(IconName, &str, Action); 6] = [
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
    (
        IconName::RefreshCw,
        "Check for updates",
        Action::AppCheckForUpdates,
    ),
    (IconName::Info, "About Vanitty", Action::AppAbout),
];

const FLYOUT_WIDTH: f32 = 167.;
const FLYOUT_PADDING: f32 = 5.;
/// Between the panel and its flyout.
const FLYOUT_GAP: f32 = 3.;
/// How long the pointer may be elsewhere before the flyout closes, such as
/// on its way there.
const FLYOUT_WAIT: Duration = Duration::from_millis(300);
/// Around the rows of the panel.
const PADDING: f32 = 6.;
const BORDER: Pixels = px(1.);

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
    /// Whether the profiles are open next to the panel.
    has_flyout: bool,
    /// Whether the pointer is on the row that opens them, and on them.
    is_on_row: bool,
    is_on_flyout: bool,
    closing_flyout: Option<Task<()>>,
    /// Where the row that opens them was drawn last.
    profiles_row: Rc<Cell<Bounds<Pixels>>>,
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

/// What the panel and its flyout are drawn on.
fn surface(cx: &App) -> gpui::Div {
    let theme = cx.theme();
    column()
        .occlude()
        .bg(theme.popover)
        .text_color(theme.popover_foreground)
        .border(BORDER)
        .border_color(theme.border)
        .rounded(dp(10.))
        .shadow_lg()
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
                this.close_flyout(cx);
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
            has_flyout: false,
            is_on_row: false,
            is_on_flyout: false,
            closing_flyout: None,
            profiles_row: Rc::default(),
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
        if key == "esc" && self.has_flyout {
            self.close_flyout(cx);
            return true;
        }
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

    fn open_flyout(&mut self, cx: &mut Context<Self>) {
        self.closing_flyout = None;
        self.has_flyout = true;
        cx.notify();
    }

    fn close_flyout(&mut self, cx: &mut Context<Self>) {
        self.closing_flyout = None;
        self.has_flyout = false;
        self.is_on_flyout = false;
        cx.notify();
    }

    /// Closes the flyout a moment after the pointer left both it and its row.
    /// The pointer can reach one before it leaves the other.
    fn update_closing(&mut self, cx: &mut Context<Self>) {
        self.closing_flyout = (!self.is_on_row && !self.is_on_flyout).then(|| {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(FLYOUT_WAIT).await;
                // Gone when the menu closed first.
                let _ = this.update(cx, Self::close_flyout);
            })
        });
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

    /// The row that opens the profiles, when there's more than one.
    fn profiles(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let has_choice = Store::global(cx).resolved.profiles.len() > 1;
        has_choice.then(|| {
            let bounds = self.profiles_row.clone();
            let label = "New tab with";
            choice("profiles", &label.into(), cx)
                .debug_selector(|| "profiles".into())
                .relative()
                .flex()
                .flex_none()
                .items_center()
                .gap(dp(10.))
                .h(dp(30.))
                .px(dp(8.))
                .when(self.has_flyout, |this| this.bg(cx.theme().accent))
                .hover_listener_mode(HoverListenerMode::InputModalityIndependent)
                .on_hover(cx.listener(|this, is_hovered, _, cx| {
                    this.is_on_row = *is_hovered;
                    if *is_hovered {
                        this.open_flyout(cx);
                    } else {
                        this.update_closing(cx);
                    }
                }))
                .on_click(cx.listener(|this, _, _, cx| this.open_flyout(cx)))
                .child(
                    canvas(move |drawn, _, _| bounds.set(drawn), |_, (), _, _| {})
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full(),
                )
                .child(icon(IconName::Terminal, 16.))
                .child(div().flex_1().child(label))
                .child(icon(IconName::ChevronRight, 14.))
        })
    }

    /// The profiles, next to their row. Goes to the other side of the panel,
    /// or over it, where the window has no room.
    fn flyout(&self, room: Pixels, cx: &Context<Self>) -> impl IntoElement + use<> {
        let profiles = &Store::global(cx).resolved.profiles;
        let rows = profiles.iter().enumerate().map(|(index, profile)| {
            let label = SharedString::from(profile.name.clone());
            let command = Command::WithProfile(Action::TabNew, profile.name.clone());
            choice(("profile", index), &label, cx)
                .debug_selector(|| format!("profile:{index}"))
                .flex()
                .flex_none()
                .items_center()
                .gap(dp(10.))
                .h(dp(30.))
                .px(dp(8.))
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(MenuEvent::Run(command.clone()))))
                .child(profile_badge(profile, 18.))
                .child(div().flex_1().min_w_0().truncate().child(label))
        });
        anchored()
            .attach(self.profiles_row.get(), Anchor::TopRight)
            .offset(point(
                dp(PADDING + FLYOUT_GAP) + BORDER,
                -dp(FLYOUT_PADDING) - BORDER,
            ))
            .snap_to_window_with_margin(dp(PADDING))
            .child(
                surface(cx)
                    .id("flyout")
                    .debug_selector(|| "flyout".into())
                    .w(dp(FLYOUT_WIDTH))
                    .max_h(room)
                    .p(dp(FLYOUT_PADDING))
                    .overflow_y_scroll()
                    .hover_listener_mode(HoverListenerMode::InputModalityIndependent)
                    .on_hover(cx.listener(|this, is_hovered, _, cx| {
                        this.is_on_flyout = *is_hovered;
                        this.update_closing(cx);
                    }))
                    .children(rows),
            )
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
            .p(dp(PADDING))
            .child(Self::tiles(cx))
            .children(self.profiles(cx))
            .child(line().flex_none())
            .child(self.text_size(cx))
            .children(links)
            .into_any_element()
    }
}

impl Render for MainMenu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match self.found(cx) {
            Some(found) => self.results(found, cx),
            None => self.home(cx),
        };
        let theme = cx.theme();
        let room = window.viewport_size().height - HEIGHT - dp(48.);
        let panel = surface(cx)
            .debug_selector(|| "main-menu".into())
            .w(dp(WIDTH))
            .max_h(room.min(dp(460.)))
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
            .child(body);
        let flyout = self.has_flyout.then(|| self.flyout(room, cx));
        div().child(panel).children(flyout)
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
