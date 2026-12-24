//! Colors and shared looks of the settings, made from the user's theme.

use std::cell::Cell;

use gpui::{
    Background, BoxShadow, Fill, Hsla, InteractiveElement, StyleRefinement, Styled, black,
    linear_color_stop, linear_gradient, point, px,
};
use vanitty_config::TermConfig;

use crate::colors::hsla;
use crate::ui::dp;

/// The inks that all shades are mixed from.
#[derive(Clone, Copy)]
enum Ink {
    Background,
    Foreground,
    Border,
    Accent,
    Second,
    Warn,
    Danger,
    Ok,
}

/// The inks of the theme in use.
#[derive(Clone, Copy)]
struct Inks([Hsla; 8]);

thread_local! {
    /// Set when the theme changes. The UI has one thread, and shades are
    /// used where there is no [`App`] to ask.
    static INKS: Cell<Inks> = const { Cell::new(Inks([Hsla { h: 0., s: 0., l: 0., a: 1. }; 8])) };
}

thread_local! {
    static PAGE: Cell<Hsla> = const { Cell::new(Hsla { h: 0., s: 0., l: 0., a: 1. }) };
}

/// The terminal's background, as see-through as the user made it.
pub fn page() -> Hsla {
    PAGE.get()
}

/// A color that follows the user's theme: an ink laid over the background.
#[derive(Clone, Copy)]
pub struct Shade {
    ink: Ink,
    /// How much of the ink covers the background.
    share: f32,
    alpha: f32,
}

impl Shade {
    const fn new(ink: Ink, share: f32) -> Self {
        Self {
            ink,
            share,
            alpha: 1.,
        }
    }

    /// The shade, see-through.
    pub const fn alpha(self, alpha: f32) -> Self {
        Self { alpha, ..self }
    }
}

impl From<Shade> for Hsla {
    fn from(shade: Shade) -> Self {
        let Inks(inks) = INKS.get();
        let top = inks[shade.ink as usize].alpha(shade.share);
        let color = inks[Ink::Background as usize].blend(top);
        color.alpha(shade.alpha)
    }
}

impl From<Shade> for Fill {
    fn from(shade: Shade) -> Self {
        Hsla::from(shade).into()
    }
}

/// Behind text fields and switches.
pub const WELL: Shade = Shade::new(Ink::Background, 1.).alpha(0.4);
/// Fills over the page, see-through so its own opacity shows.
pub const BG1: Shade = TEXT.alpha(0.025);
pub const BG2: Shade = TEXT.alpha(0.06);
pub const BG3: Shade = TEXT.alpha(0.1);
/// Floats over other things, so it's solid.
pub const POPUP: Shade = Shade::new(Ink::Foreground, 0.05);
pub const TEXT: Shade = Shade::new(Ink::Foreground, 1.);
pub const SOFT: Shade = Shade::new(Ink::Foreground, 0.8);
pub const MUTED: Shade = Shade::new(Ink::Foreground, 0.6);
pub const DIM: Shade = Shade::new(Ink::Foreground, 0.42);
pub const BORDER: Shade = Shade::new(Ink::Border, 1.);
pub const BORDER2: Shade = Shade::new(Ink::Foreground, 0.2);
pub const BORDER3: Shade = Shade::new(Ink::Foreground, 0.28);
pub const RAIL: Shade = Shade::new(Ink::Foreground, 0.16);
pub const PINK: Shade = Shade::new(Ink::Accent, 1.);
pub const VIOLET: Shade = Shade::new(Ink::Second, 1.);
pub const FOCUS: Shade = Shade::new(Ink::Second, 0.75);
pub const LILAC: Shade = Shade::new(Ink::Accent, 0.9);
pub const SELECTED: Shade = Shade::new(Ink::Accent, 0.85);
pub const WARN: Shade = Shade::new(Ink::Warn, 1.);
pub const DANGER: Shade = Shade::new(Ink::Danger, 1.);
pub const OK: Shade = Shade::new(Ink::Ok, 1.);
pub const CLEAR: Shade = WELL.alpha(0.);
pub const ROW_HOVER: Shade = TEXT.alpha(0.02);
pub const FLASH: Shade = VIOLET.alpha(0.14);
/// Tags such as "Override": text, fill, border.
pub const TAG_PURPLE: [Shade; 3] = tag_of(Ink::Accent);
/// Fill and border of what marks a profile's scope.
pub const LIT: [Shade; 2] = [VIOLET.alpha(0.1), Shade::new(Ink::Second, 0.6)];
/// The backdrop of the preview.
pub const GLOW: [Shade; 2] = [PINK.alpha(0.22), VIOLET.alpha(0.22)];
/// Border of the scope bar and the chosen profile.
pub const LIT_BAR: Shade = Shade::new(Ink::Second, 0.4);
pub const IMPORT_BORDER: Shade = Shade::new(Ink::Second, 0.3);
pub const IMPORT_HOVER: Shade = Shade::new(Ink::Second, 0.5);
pub const TAG_GREY: [Shade; 3] = [Shade::new(Ink::Foreground, 0.72), BG3, BORDER2];
pub const TAG_AMBER: [Shade; 3] = tag_of(Ink::Warn);
pub const TAG_DANGER: [Shade; 3] = tag_of(Ink::Danger);

const fn tag_of(ink: Ink) -> [Shade; 3] {
    [
        Shade::new(ink, 1.),
        Shade::new(ink, 1.).alpha(0.12),
        Shade::new(ink, 0.35),
    ]
}

/// Takes the inks from the user's terminal colors.
pub fn mix(config: &TermConfig) {
    let page = hsla(&config.background_color);
    PAGE.set(page);
    let background = page.alpha(1.);
    // Bright colors are for dark backgrounds.
    let bright = if background.l < 0.5 { 8 } else { 0 };
    let ansi = |index: usize| hsla(&config.colors.ansi[index + bright]);
    let border = hsla(&config.border_color);
    INKS.set(Inks([
        background,
        hsla(&config.foreground_color).alpha(1.),
        background.blend(border),
        ansi(5),
        ansi(4),
        ansi(3),
        ansi(1),
        ansi(2),
    ]));
}

/// Width under which the sidebar shrinks to icons and grids get narrower.
pub const NARROW: gpui::Pixels = dp(700.);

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

fn shadow(color: impl Into<Hsla>, y: f32, blur: f32, spread: f32) -> BoxShadow {
    BoxShadow {
        color: color.into(),
        offset: point(px(0.), dp(y)),
        blur_radius: dp(blur),
        spread_radius: dp(spread),
        inset: false,
    }
}

/// The glow around a focused control.
pub fn ring() -> Vec<BoxShadow> {
    vec![shadow(VIOLET.alpha(0.35), 0., 0., 3.)]
}

/// An edge drawn inside, so it doesn't shine through a see-through fill.
pub fn inner_ring(color: Shade) -> BoxShadow {
    BoxShadow {
        inset: true,
        ..shadow(color, 0., 0., 2.)
    }
}

/// A solid outline outside the box.
pub fn outline(color: Shade, width: f32) -> Vec<BoxShadow> {
    vec![shadow(color, 0., 0., width)]
}

pub fn popup_shadow() -> Vec<BoxShadow> {
    vec![
        shadow(black().opacity(0.6), 18., 50., 0.),
        shadow(black().opacity(0.4), 2., 8., 0.),
    ]
}

pub fn small_shadow() -> Vec<BoxShadow> {
    vec![shadow(black().opacity(0.5), 1., 4., 0.)]
}

/// Shows where keyboard focus is.
pub trait FocusRing: InteractiveElement + Sized {
    fn focus_ring(self) -> Self {
        // Inside the edge, so it doesn't fill controls without a background.
        self.focus_visible(|s: StyleRefinement| s.shadow(vec![inner_ring(FOCUS)]))
    }
}

impl<T: InteractiveElement> FocusRing for T {}
