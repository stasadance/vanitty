//! The bundled terminal font, and turning CSS-style font lists into fonts.

use std::borrow::Cow;

use gpui::{App, Font, FontFallbacks, FontFeatures, FontStyle, FontWeight, font};
use vanitty_config::{TermConfig, installed_families};

/// The terminal font that ships with Vanitty (OFL, see assets/fonts).
pub const BUNDLED_MONO: &str = "FiraCode Nerd Font Mono";

pub fn load(cx: &App) {
    macro_rules! faces {
        ($($weight:literal),*) => {
            vec![$(Cow::Borrowed(include_bytes!(concat!(
                "../assets/fonts/FiraCodeNerdFontMono-", $weight, ".ttf"
            )).as_slice())),*]
        };
    }
    let fonts = faces!["Light", "Regular", "Medium", "SemiBold", "Bold"];
    if let Err(error) = cx.text_system().add_fonts(fonts) {
        log::error!("failed to load bundled fonts: {error:#}");
    }
}

/// The first installed family of `list`, else `default`, with the list's
/// other installed families and `default` standing in for missing characters.
pub fn from_list(list: &str, default: &str, cx: &App) -> Font {
    let installed = cx.text_system().all_font_names();
    let mut found: Vec<String> = Vec::new();
    for family in installed_families(list, &installed) {
        if !found.contains(family) {
            found.push(family.clone());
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
