//! The title bar: dragging the window, its title, and on Linux and Windows
//! the menu button and window controls. macOS keeps its traffic lights.

use gpui::{
    App, Context, Decorations, Hsla, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, Pixels, Point, SharedString, StatefulInteractiveElement as _, Styled as _,
    Window, WindowControlArea, div, point, prelude::FluentBuilder as _, px, rgb,
};
use gpui_kit::component::{ActiveTheme as _, TitleBar};
use vanitty_config::{Visibility, WindowControls};

use super::{Workspace, menus, platform};
use crate::colors::hsla;
use crate::store::Store;
use crate::ui::{IconName, icon, row};
use crate::ui_theme::DANGER;

/// The height of the title bar, and of the tab bar under it.
pub const HEIGHT: Pixels = px(34.);
const BUTTON_WIDTH: Pixels = px(40.);
pub const ICON_SIZE: f32 = 15.;
/// Room for the traffic lights, or for the buttons on either side.
const TITLE_MARGIN: Pixels = px(130.);

/// The bars share the terminals' background, see-through or not.
pub fn background(cx: &gpui::App) -> Hsla {
    hsla(&Store::global(cx).resolved.term.background_color)
}

/// Where the window's own buttons go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Buttons {
    has_menu: bool,
    has_controls: bool,
    /// Controls on the left and the menu on the right, instead of the reverse.
    is_mirrored: bool,
}

impl Buttons {
    fn new(menu: Visibility, controls: WindowControls, draws_frame: bool) -> Self {
        if cfg!(target_os = "macos") {
            return Self {
                has_menu: false,
                has_controls: false,
                is_mirrored: false,
            };
        }
        Self {
            has_menu: menu != Visibility::Hide,
            has_controls: draws_frame && controls != WindowControls::Hide,
            is_mirrored: controls == WindowControls::Left,
        }
    }
}

impl Workspace {
    pub(super) fn render_title_bar(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let settings = &Store::global(cx).settings;
        // Without a compositor on X11, the window manager draws the frame
        // and its buttons.
        let draws_frame = !cfg!(target_os = "linux")
            || matches!(window.window_decorations(), Decorations::Client { .. });
        let buttons = Buttons::new(
            settings.show_hamburger_menu,
            settings.show_window_controls,
            draws_frame,
        );
        let has_tabs = self.tabs.len() > 1;
        let title: SharedString = if has_tabs {
            "Vanitty".into()
        } else {
            self.window_title.clone()
        };
        let menu = buttons.has_menu.then(|| Self::render_menu_button(cx));
        let controls = buttons
            .has_controls
            .then(|| Self::render_controls(buttons.is_mirrored, window, cx));
        let side = |is_left: bool| {
            div().absolute().top_0().bottom_0().flex().map(|this| {
                if is_left {
                    this.left_0()
                } else {
                    this.right_0()
                }
            })
        };
        let content = row()
            .id("title")
            // Over the whole bar, so the title is in the middle of the window.
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .justify_center()
            .px(TITLE_MARGIN)
            .map(|this| {
                if cfg!(windows) {
                    // Windows opens its own menu here unless told not to.
                    this.on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                        .on_mouse_up(MouseButton::Right, |event, window, cx| {
                            open_menu(event.position, window, cx);
                        })
                } else {
                    this.on_mouse_down(MouseButton::Right, |event, window, cx| {
                        open_menu(event.position, window, cx);
                    })
                }
            })
            .child(div().min_w_0().truncate().child(title))
            .children(menu.map(|menu| side(!buttons.is_mirrored).child(menu)))
            .children(controls.map(|controls| side(buttons.is_mirrored).children(controls)));
        // The bar itself moves the window, and maximizes it on a double click.
        TitleBar::new()
            .window_controls(false)
            .h(HEIGHT)
            .pl_0()
            .bg(background(cx))
            .when(!has_tabs, gpui::Styled::border_b_0)
            .child(content)
    }

    fn render_menu_button(cx: &Context<Self>) -> impl IntoElement + use<> {
        let foreground = cx.theme().foreground;
        bar_button("menu", "Menu", IconName::Menu, foreground, cx).on_click(cx.listener(
            |_, _, window, cx| {
                Self::open_hamburger(window, cx);
            },
        ))
    }

    /// Opens the menu under its button. False on macOS, whose menu bar has it.
    pub(super) fn open_hamburger(window: &mut Window, cx: &mut Context<Self>) -> bool {
        if cfg!(target_os = "macos") {
            return false;
        }
        let settings = &Store::global(cx).settings;
        let is_mirrored = settings.show_window_controls == WindowControls::Left;
        let frame = window.fully_visible_bounds();
        let inset = gpui_kit::component::window_paddings(window);
        let x = if is_mirrored {
            frame.right() - inset.right - px(8.)
        } else {
            inset.left + px(8.)
        };
        let position: Point<Pixels> = point(x, inset.top + HEIGHT);
        window.defer(cx, move |window, cx| {
            menus::show_hamburger(position, window, cx);
        });
        true
    }

    fn render_controls(
        is_mirrored: bool,
        window: &Window,
        cx: &Context<Self>,
    ) -> Vec<impl IntoElement + use<>> {
        let foreground = cx.theme().foreground;
        let supported = window.window_controls();
        let zoom = if window.is_maximized() {
            ("Restore", IconName::WindowRestore)
        } else {
            ("Maximize", IconName::WindowMaximize)
        };
        let minimize = supported.minimize.then(|| {
            bar_button(
                "minimize",
                "Minimize",
                IconName::WindowMinimize,
                foreground,
                cx,
            )
            .window_control_area(WindowControlArea::Min)
            .on_click(|_, window, _| window.minimize_window())
        });
        let maximize = supported.maximize.then(|| {
            bar_button("maximize", zoom.0, zoom.1, foreground, cx)
                .window_control_area(WindowControlArea::Max)
                .on_click(|_, window, _| platform::toggle_zoom(window))
        });
        let close = bar_button(
            "close",
            "Close",
            IconName::WindowClose,
            rgb(DANGER).into(),
            cx,
        )
        .window_control_area(WindowControlArea::Close)
        .on_click(cx.listener(|this, _, window, cx| this.close_window(window, cx)));
        // The close button stays at the window's edge.
        let mut controls = vec![Some(close), minimize, maximize];
        if !is_mirrored {
            controls.rotate_left(1);
        }
        controls.into_iter().flatten().collect()
    }
}

/// Opens our right-click menu instead of the system's.
fn open_menu(position: Point<Pixels>, window: &Window, cx: &mut App) {
    cx.stop_propagation();
    window.defer(cx, move |window, cx| {
        menus::show_title_bar(position, window, cx);
    });
}

fn bar_button(
    id: &'static str,
    label: &'static str,
    name: IconName,
    hover: Hsla,
    cx: &Context<Workspace>,
) -> gpui::Stateful<gpui::Div> {
    let theme = cx.theme();
    div()
        .id(id)
        .role(gpui::Role::Button)
        .aria_label(label)
        .occlude()
        .flex()
        .items_center()
        .justify_center()
        .w(BUTTON_WIDTH)
        .h_full()
        .text_color(theme.muted_foreground)
        .hover(move |style| style.text_color(hover))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(icon(name, ICON_SIZE))
}

#[cfg(all(test, not(target_os = "macos")))]
mod tests {
    use super::*;

    #[test]
    fn buttons_follow_the_settings() {
        let auto = Buttons::new(Visibility::Auto, WindowControls::Auto, true);
        assert!(auto.has_menu && auto.has_controls && !auto.is_mirrored);
        let left = Buttons::new(Visibility::Hide, WindowControls::Left, true);
        assert!(!left.has_menu && left.has_controls && left.is_mirrored);
        assert!(!Buttons::new(Visibility::Auto, WindowControls::Hide, true).has_controls);
        assert!(!Buttons::new(Visibility::Auto, WindowControls::Auto, false).has_controls);
    }
}
