//! The colored tile with a profile's icon.

use gpui::{Div, Hsla, ParentElement as _, Styled as _, rgb};
use vanitty_config::profile_icon::PROFILE_ICONS;
use vanitty_config::{Profile, profile_icon};

use super::theme::{self, BORDER, TEXT};
use super::ui::{IconName, dp, icon, mono};

/// Tile and glyph color of a preset, by its name.
fn preset_colors(name: &str) -> (u32, u32) {
    match name {
        "bash" => (0x001D_2B1A, 0x006C_D05B),
        "zsh" => (0x002A_1F3A, 0x00D6_A6FF),
        "fish" => (0x000F_2C3A, 0x005C_C8FF),
        "powershell" => (0x0026_71BE, 0x00FF_FFFF),
        "cmd" => (0x000C_0C0C, 0x00CC_CCCC),
        "git-bash" => (0x00F0_5032, 0x00FF_FFFF),
        "linux" => (0x0022_2222, 0x00FC_C624),
        "ubuntu" => (0x00E9_5420, 0x00FF_FFFF),
        "debian" => (0x00A8_0030, 0x00FF_FFFF),
        "arch" => (0x0017_93D1, 0x00FF_FFFF),
        "fedora" => (0x0029_4172, 0x00FF_FFFF),
        "alpine" => (0x000D_597F, 0x00FF_FFFF),
        "opensuse" => (0x0073_BA25, 0x00FF_FFFF),
        "terminal" => (0x006D_4AE0, 0x00FF_FFFF),
        _ => (0x002A_2733, 0x00F7_F5FA),
    }
}

fn tile(size: f32, color: impl Into<Hsla>) -> Div {
    mono()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(dp(size))
        .rounded(dp(size * 0.27))
        .text_size(dp(size * 0.64))
        .line_height(dp(size))
        .text_color(color)
        .border_1()
        .border_color(BORDER)
}

/// A profile's icon: its preset's colors, or grey for any other glyph.
pub fn profile_badge(profile: &Profile, size: f32) -> Div {
    let glyph = profile_icon(profile);
    let name = PROFILE_ICONS
        .iter()
        .find(|(_, g)| *g == glyph)
        .map_or("", |(name, _)| *name);
    preset_badge(name, glyph, size)
}

pub fn preset_badge(name: &str, glyph: &str, size: f32) -> Div {
    let (fill, color) = preset_colors(name);
    tile(size, rgb(color)).bg(rgb(fill)).child(glyph.to_owned())
}

/// The tile for the default scope.
pub fn default_badge(size: f32) -> Div {
    tile(size, TEXT)
        .border_0()
        .bg(theme::brand())
        .child(icon(IconName::Layers, size * 0.52).text_color(TEXT))
}
