//! The bundled terminal font, and turning CSS-style font lists into fonts.

use std::borrow::Cow;

use gpui::{App, Font, FontFallbacks, FontFeatures, FontStyle, FontWeight, font};
use vanitty_config::TermConfig;

/// The terminal font that ships with Vanitty (OFL, see assets/fonts).
pub const BUNDLED_MONO: &str = "FiraCode Nerd Font Mono";

pub fn load(cx: &App) {
    let fonts = vec![
        Cow::Borrowed(
            include_bytes!("../assets/fonts/FiraCodeNerdFontMono-Regular.ttf").as_slice(),
        ),
        Cow::Borrowed(include_bytes!("../assets/fonts/FiraCodeNerdFontMono-Bold.ttf").as_slice()),
    ];
    if let Err(error) = cx.text_system().add_fonts(fonts) {
        log::error!("failed to load bundled fonts: {error:#}");
    }
}

/// The families named in a CSS-style font list, so existing settings keep
/// working. Generic ones such as `monospace` are left out.
pub fn families(list: &str) -> impl Iterator<Item = &str> {
    const GENERIC: [&str; 6] = [
        "monospace",
        "sans-serif",
        "serif",
        "system-ui",
        "-apple-system",
        "BlinkMacSystemFont",
    ];
    list.split(',')
        .map(|name| name.trim().trim_matches(['"', '\'']))
        .filter(|name| !name.is_empty() && !GENERIC.contains(name))
}

/// The first installed family of `list`, else `default`, with the list's
/// other installed families and `default` standing in for missing characters.
pub fn from_list(list: &str, default: &str, cx: &App) -> Font {
    let installed = cx.text_system().all_font_names();
    let mut found: Vec<String> = Vec::new();
    for name in families(list) {
        let known = installed.iter().find(|i| i.eq_ignore_ascii_case(name));
        if let Some(known) = known.filter(|k| !found.contains(k)) {
            found.push(known.clone());
        }
    }
    if !found.iter().any(|name| name == default) {
        found.push(default.to_owned());
    }
    let family = found.remove(0);
    Font {
        fallbacks: (!found.is_empty()).then(|| FontFallbacks::from_fonts(found)),
        ..font(family)
    }
}

/// Each system's color emoji. Without asking for them, text fonts that have
/// plain drawings of some emoji come first.
const EMOJI: [&str; 4] = [
    "Apple Color Emoji",
    "Segoe UI Emoji",
    "Noto Color Emoji",
    "Twemoji",
];

/// The four faces terminal text uses, and one for emoji.
#[derive(Clone, PartialEq)]
pub struct TermFonts {
    faces: [Font; 4],
    emoji: Font,
}

impl TermFonts {
    pub fn new(config: &TermConfig, cx: &App) -> Self {
        let base = Font {
            features: if config.disable_ligatures {
                FontFeatures(vec![("calt".to_owned(), 0), ("liga".to_owned(), 0)].into())
            } else {
                FontFeatures::default()
            },
            ..from_list(&config.font_family, BUNDLED_MONO, cx)
        };
        let face = |weight: vanitty_config::FontWeight, style| Font {
            weight: FontWeight(f32::from(weight.0)),
            style,
            ..base.clone()
        };
        let (normal, bold) = (config.font_weight, config.font_weight_bold);
        let installed = cx.text_system().all_font_names();
        let emoji = EMOJI
            .iter()
            .find(|name| installed.iter().any(|i| i == *name));
        Self {
            emoji: emoji.map_or_else(|| base.clone(), |name| font(*name)),
            faces: [
                face(normal, FontStyle::Normal),
                face(bold, FontStyle::Normal),
                face(normal, FontStyle::Italic),
                face(bold, FontStyle::Italic),
            ],
        }
    }

    pub fn regular(&self) -> &Font {
        &self.faces[0]
    }

    pub fn emoji(&self) -> &Font {
        &self.emoji
    }

    pub fn face(&self, bold: bool, italic: bool) -> &Font {
        &self.faces[usize::from(bold) + 2 * usize::from(italic)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_css_font_lists() {
        let list = "\"FiraCode Nerd Font Mono\", Menlo, 'DejaVu Sans Mono',, monospace";
        let names: Vec<_> = families(list).collect();
        assert_eq!(
            names,
            ["FiraCode Nerd Font Mono", "Menlo", "DejaVu Sans Mono"]
        );
    }
}
