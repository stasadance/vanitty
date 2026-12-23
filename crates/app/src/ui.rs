//! The smallest pieces every window is built from.

use gpui::{Div, Pixels, Styled as _, div, px};
pub use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;

use crate::fonts::BUNDLED_MONO;

/// How much the shadow that Linux windows draw around themselves adds to
/// their width and height.
pub const WINDOW_SHADOW: f32 = if cfg!(target_os = "linux") { 40. } else { 0. };

/// How much larger than written everything is drawn, terminal text included.
/// Linux and Windows show text smaller than macOS at the same size.
pub const UI_SCALE: f32 = if cfg!(target_os = "macos") { 1. } else { 1.2 };

/// A length of the interface, at [`UI_SCALE`].
pub const fn dp(length: f32) -> Pixels {
    px(length * UI_SCALE)
}

/// A bundled Lucide icon in the color of the text around it.
pub fn icon(name: IconName, size: f32) -> Icon {
    Icon::new(name).size(dp(size)).flex_none()
}

pub fn row() -> Div {
    div().flex().items_center()
}

pub fn column() -> Div {
    div().flex().flex_col()
}

pub fn mono() -> Div {
    div().font_family(BUNDLED_MONO)
}
