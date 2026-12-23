//! Gives the app's own controls (menus, inputs, buttons) the look of the
//! user's settings.

use gpui::{Anchor, App, Hsla, SharedString, px};
use gpui_kit::component::{Theme, ThemeMode};

use crate::colors::hsla;
use crate::fonts::families;
use crate::store::Store;

/// The accent of new output, notices and focus.
pub const ACCENT: u32 = 0x50_e3_c2;
/// Errors and the close button.
pub const DANGER: u32 = 0xfe_35_4e;

/// Mixes a share of `top` into `base`, keeping `base` opaque.
fn mix(base: Hsla, top: Hsla, share: f32) -> Hsla {
    base.alpha(1.).blend(top.alpha(share))
}

/// The first of the user's UI fonts that is installed, else the system's.
fn ui_font(list: &str, cx: &App) -> SharedString {
    let installed = cx.text_system().all_font_names();
    families(list)
        .find(|name| installed.iter().any(|i| i.eq_ignore_ascii_case(name)))
        .map_or_else(|| ".SystemUIFont".into(), |name| name.to_owned().into())
}

fn apply(cx: &mut App) {
    let store = Store::global(cx);
    let term = store.resolved.term.clone();
    #[allow(clippy::cast_possible_truncation)]
    let window_radius = px(store.settings.border_radius.max(0.) as f32);
    let font_family = ui_font(&term.ui_font_family, cx);
    let background = hsla(&term.background_color);
    let foreground = hsla(&term.foreground_color);
    let border = hsla(&term.border_color);
    let selection = hsla(&term.selection_color);
    let panel = background.alpha(1.);
    let raised = mix(background, foreground, 0.05);
    let hover = mix(background, foreground, 0.1);
    let muted = mix(background, foreground, 0.6);
    let mode = if background.l < 0.5 {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    };
    // Switching the mode loads its stock colors, so ours go in after it.
    Theme::update(cx, |theme| theme.mode = mode);
    Theme::update(cx, |theme| {
        theme.font_family = font_family;
        theme.font_size = px(13.);
        theme.window_radius = window_radius;
        theme.notification.placement = Anchor::BottomRight;
        let c = &mut theme.colors;
        c.background = panel;
        c.foreground = foreground;
        c.border = border;
        c.window_border = border;
        c.input = border;
        c.popover = raised;
        c.popover_foreground = foreground;
        c.accent = hover;
        c.accent_foreground = foreground;
        c.muted = raised;
        c.muted_foreground = muted;
        c.secondary = raised;
        c.secondary_hover = hover;
        c.secondary_active = hover;
        c.secondary_foreground = foreground;
        c.button = raised;
        c.button_hover = hover;
        c.button_active = hover;
        c.button_foreground = foreground;
        c.caret = foreground;
        c.ring = border;
        c.selection = selection;
        c.list_active = mix(background, selection, selection.a);
        c.title_bar = panel;
        c.title_bar_border = border;
        c.danger = gpui::rgb(DANGER).into();
    });
}

/// Applies the settings now and whenever they change.
pub fn init(cx: &mut App) {
    apply(cx);
    cx.observe_global::<Store>(apply).detach();
}
