//! Colors and shared looks of the settings window, and the same colors for
//! gpui-kit's own components.

use gpui::{
    App, Background, BoxShadow, Global, Hsla, InteractiveElement, Rgba, SharedString,
    StyleRefinement, Styled, linear_color_stop, linear_gradient, point, px,
};
use gpui_kit::base::Theme as BaseTheme;
use gpui_kit::component::{Theme, ThemeMode};
use vanitty_config::first_family_installed;

use crate::store::Store;

const fn hex(rgb: u32) -> Rgba {
    hexa(rgb, 1.0)
}

#[allow(clippy::cast_precision_loss)] // one byte at a time
const fn hexa(rgb: u32, a: f32) -> Rgba {
    Rgba {
        r: ((rgb >> 16) & 0xff) as f32 / 255.0,
        g: ((rgb >> 8) & 0xff) as f32 / 255.0,
        b: (rgb & 0xff) as f32 / 255.0,
        a,
    }
}

pub const BG0: Rgba = hex(0x000B_0A0E);
pub const BG1: Rgba = hex(0x0012_1016);
pub const BG2: Rgba = hex(0x001A_1820);
pub const BG3: Rgba = hex(0x0022_1F2A);
pub const POPUP: Rgba = hex(0x0017_151C);
pub const TEXT: Rgba = hex(0x00F7_F5FA);
pub const SOFT: Rgba = hex(0x00C9_C5D3);
pub const MUTED: Rgba = hex(0x008E_8A99);
pub const DIM: Rgba = hex(0x005E_5A69);
pub const BORDER: Rgba = hex(0x002A_2733);
pub const BORDER2: Rgba = hex(0x0035_313F);
pub const BORDER3: Rgba = hex(0x004A_4457);
pub const RAIL: Rgba = hex(0x002E_2A38);
pub const PINK: Rgba = hex(0x00F8_1CE5);
pub const VIOLET: Rgba = hex(0x007B_5CFF);
pub const FOCUS: Rgba = hex(0x006B_4CC2);
pub const LILAC: Rgba = hex(0x00E8_A6FF);
pub const SELECTED: Rgba = hex(0x00C0_4CF5);
pub const WARN: Rgba = hex(0x00FF_B547);
pub const DANGER: Rgba = hex(0x00FF_8FA3);
pub const OK: Rgba = hex(0x004A_DE80);
pub const CLEAR: Rgba = hexa(0, 0.0);
pub const ROW_HOVER: Rgba = hexa(0x00FF_FFFF, 0.015);
pub const FLASH: Rgba = hexa(0x00B0_6CFF, 0.14);
/// Tags such as "Override": text, fill, border.
pub const TAG_PURPLE: [Rgba; 3] = [hex(0x00F3_B7FF), hex(0x002A_1533), hex(0x0057_306A)];
/// Fill and border of what marks a profile's scope.
pub const LIT: [Rgba; 2] = [hex(0x001B_1226), hex(0x006B_3FA0)];
/// Border of the scope bar and the chosen profile.
pub const LIT_BAR: Rgba = hex(0x004A_2F6B);
pub const IMPORT_BORDER: Rgba = hex(0x003A_2B52);
pub const IMPORT_HOVER: Rgba = hex(0x005D_3F8A);
pub const TAG_GREY: [Rgba; 3] = [hex(0x00B8_B3C4), BG3, BORDER2];
pub const TAG_AMBER: [Rgba; 3] = [WARN, hex(0x0023_1B0E), hex(0x005A_4520)];
pub const TAG_DANGER: [Rgba; 3] = [DANGER, hex(0x001C_0F14), hex(0x004A_2230)];

/// Width under which the sidebar shrinks to icons and grids get narrower.
pub const NARROW: gpui::Pixels = px(800.);

/// A gradient of two colors at a CSS angle.
pub fn blend(angle: f32, from: impl Into<Hsla>, to: impl Into<Hsla>) -> Background {
    linear_gradient(
        angle,
        linear_color_stop(from, 0.),
        linear_color_stop(to, 1.),
    )
}

/// The brand gradient.
pub fn brand() -> Background {
    blend(135., PINK, VIOLET)
}

/// The brand gradient, see-through.
pub fn brand_tint(angle: f32, from: f32, to: f32) -> Background {
    blend(angle, PINK.alpha(from), VIOLET.alpha(to))
}

fn shadow(color: Rgba, y: f32, blur: f32, spread: f32) -> BoxShadow {
    BoxShadow {
        color: color.into(),
        offset: point(px(0.), px(y)),
        blur_radius: px(blur),
        spread_radius: px(spread),
        inset: false,
    }
}

/// The glow around a focused control.
pub fn ring() -> Vec<BoxShadow> {
    vec![shadow(VIOLET.alpha(0.35), 0., 0., 3.)]
}

/// The edge of a focused button.
fn inner_ring() -> BoxShadow {
    BoxShadow {
        inset: true,
        ..shadow(FOCUS, 0., 0., 2.)
    }
}

/// A solid outline outside the box.
pub fn outline(color: Rgba, width: f32) -> Vec<BoxShadow> {
    vec![shadow(color, 0., 0., width)]
}

pub fn popup_shadow() -> Vec<BoxShadow> {
    vec![
        shadow(hexa(0, 0.6), 18., 50., 0.),
        shadow(hexa(0, 0.4), 2., 8., 0.),
    ]
}

pub fn small_shadow() -> Vec<BoxShadow> {
    vec![shadow(hexa(0, 0.5), 1., 4., 0.)]
}

/// Shows where keyboard focus is.
pub trait FocusRing: InteractiveElement + Sized {
    fn focus_ring(self) -> Self {
        // Inside the edge, so it doesn't fill controls without a background.
        self.focus_visible(|s: StyleRefinement| s.shadow(vec![inner_ring()]))
    }
}

impl<T: InteractiveElement> FocusRing for T {}

/// gpui-kit's theme in this window's colors.
///
/// The app has one gpui-kit theme, which follows the user's terminal colors.
/// So ours only goes in while this window draws: see [`Look::wear`].
pub struct Look {
    component: Theme,
    base: BaseTheme,
    /// The font setting it was made with.
    font_setting: String,
    is_worn: bool,
}

impl Global for Look {}

/// Puts a theme in place and returns the one that was there.
fn swap(cx: &mut App, component: Theme, base: BaseTheme) -> (Theme, BaseTheme) {
    (
        std::mem::replace(Theme::global_mut(cx), component),
        std::mem::replace(cx.global_mut::<BaseTheme>(), base),
    )
}

impl Look {
    /// Makes the look, again when the interface font has changed.
    pub fn install(cx: &mut App) {
        let setting = Store::global(cx).resolved.term.ui_font_family.clone();
        if cx
            .try_global::<Self>()
            .is_some_and(|look| look.font_setting == setting)
        {
            return;
        }
        let outer = (Theme::global(cx).clone(), cx.global::<BaseTheme>().clone());
        paint(&setting, cx);
        let (component, base) = swap(cx, outer.0, outer.1);
        cx.set_global(Self {
            component,
            base,
            font_setting: setting,
            is_worn: false,
        });
    }

    /// Uses the look until this frame is drawn, popups included.
    pub fn wear(cx: &mut App) {
        let look = cx.global_mut::<Self>();
        if std::mem::replace(&mut look.is_worn, true) {
            return;
        }
        let ours = (look.component.clone(), look.base.clone());
        let outer = swap(cx, ours.0, ours.1);
        // Runs once the window's draw is over, before any other window's.
        cx.defer(move |cx| {
            swap(cx, outer.0, outer.1);
            cx.global_mut::<Self>().is_worn = false;
        });
    }
}

/// Colors gpui-kit's components to match, and uses the user's interface font.
fn paint(font_setting: &str, cx: &mut App) {
    let font: SharedString =
        first_family_installed(font_setting, &cx.text_system().all_font_names())
            .map_or_else(|| ".SystemUIFont".into(), SharedString::from);
    Theme::change(ThemeMode::Dark, None, cx);
    Theme::update(cx, |theme| {
        theme.font_family = font;
        theme.mono_font_family = crate::fonts::BUNDLED_MONO.into();
        theme.radius = px(7.);
        theme.radius_lg = px(10.);
        theme.window_radius = px(12.);
        let c = &mut theme.colors;
        c.background = BG0.into();
        c.foreground = TEXT.into();
        c.border = BORDER.into();
        c.window_border = BORDER2.into();
        c.input = BORDER.into();
        c.ring = FOCUS.into();
        c.caret = TEXT.into();
        c.selection = VIOLET.alpha(0.4).into();
        c.muted = BG2.into();
        c.muted_foreground = MUTED.into();
        c.accent = BG3.into();
        c.accent_foreground = TEXT.into();
        c.popover = POPUP.into();
        c.popover_foreground = TEXT.into();
        c.list = POPUP.into();
        c.list_hover = BG3.into();
        c.list_active = BG3.into();
        c.list_active_border = BORDER2.into();
        c.primary = VIOLET.into();
        c.scrollbar = CLEAR.into();
        c.scrollbar_thumb = BORDER.into();
        c.scrollbar_thumb_hover = BORDER3.into();
        c.title_bar = BG1.into();
        c.title_bar_border = BORDER.into();
    });
}
