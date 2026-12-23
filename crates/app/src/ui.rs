//! The smallest pieces every window is built from.

use gpui::{Div, Styled as _, div, px};
pub use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;

use crate::fonts::BUNDLED_MONO;

/// How much the shadow that Linux windows draw around themselves adds to
/// their width and height.
pub const WINDOW_SHADOW: f32 = if cfg!(target_os = "linux") { 40. } else { 0. };

/// A bundled Lucide icon in the color of the text around it.
pub fn icon(name: IconName, size: f32) -> Icon {
    Icon::new(name).size(px(size)).flex_none()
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
