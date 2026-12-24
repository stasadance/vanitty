//! Terminal options that profiles and themes can override.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::color::Color;
use crate::palette::{Palette, PaletteOverlay};
use crate::types::{
    Bell, CursorShape, FontWeight, LinkModifier, MacOptionSelectionMode, ModifierKeys,
    ModifierKeysOverlay, Padding,
};

/// How an override applies to a value: most replace it, palettes and
/// modifier keys merge key by key.
pub trait Merge {
    type Overlay: Clone + std::fmt::Debug + PartialEq + Serialize + for<'de> Deserialize<'de>;
    fn merge_overlay(&mut self, overlay: &Self::Overlay);
}

macro_rules! replace_merge {
    ($($ty:ty),* $(,)?) => {$(
        impl Merge for $ty {
            type Overlay = Self;
            fn merge_overlay(&mut self, overlay: &Self) {
                self.clone_from(overlay);
            }
        }
    )*};
}

replace_merge!(
    f64,
    u32,
    bool,
    String,
    Color,
    FontWeight,
    Padding,
    Vec<String>,
    BTreeMap<String, String>,
    Bell,
    CursorShape,
    LinkModifier,
    MacOptionSelectionMode,
);

impl Merge for Option<String> {
    type Overlay = String;
    fn merge_overlay(&mut self, overlay: &String) {
        *self = Some(overlay.clone());
    }
}

impl Merge for Palette {
    type Overlay = PaletteOverlay;
    fn merge_overlay(&mut self, overlay: &PaletteOverlay) {
        self.apply(overlay);
    }
}

impl Merge for ModifierKeys {
    type Overlay = ModifierKeysOverlay;
    fn merge_overlay(&mut self, overlay: &ModifierKeysOverlay) {
        if let Some(v) = overlay.alt_is_meta {
            self.alt_is_meta = v;
        }
        if let Some(v) = overlay.cmd_is_meta {
            self.cmd_is_meta = v;
        }
    }
}

const DEFAULT_FONT_FAMILY: &str = "\"FiraCode Nerd Font Mono\", Menlo, \"DejaVu Sans Mono\", Consolas, \"Lucida Console\", monospace";
const DEFAULT_UI_FONT_FAMILY: &str = "-apple-system, BlinkMacSystemFont, \"Segoe UI\", \"Roboto\", \"Oxygen\", \"Ubuntu\", \"Cantarell\", \"Fira Sans\", \"Droid Sans\", \"Helvetica Neue\", sans-serif";

fn color(s: &str) -> Color {
    s.parse().unwrap_or(Color::rgb(0, 0, 0))
}

/// Defines [`TermConfig`] and [`TermOverlay`] from one field list. `look`
/// fields are the ones a theme may change.
macro_rules! term_config {
    ($( $(#[$meta:meta])* $kind:ident $field:ident : $ty:ty = $default:expr; )*) => {
        /// Options a profile may override per session.
        #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
        #[allow(clippy::struct_excessive_bools)] // mirrors the JSON file
        #[serde(rename_all = "camelCase", default)]
        pub struct TermConfig {
            $( $(#[$meta])* pub $field: $ty, )*
        }

        impl Default for TermConfig {
            fn default() -> Self {
                Self { $( $field: $default, )* }
            }
        }

        /// A partial [`TermConfig`]: what a profile or theme sets. Keys it
        /// doesn't know (such as `webGLRenderer`) are kept in `extra`.
        #[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
        #[serde(rename_all = "camelCase")]
        pub struct TermOverlay {
            $(
                $(#[$meta])*
                #[serde(default, skip_serializing_if = "Option::is_none")]
                pub $field: Option<<$ty as Merge>::Overlay>,
            )*
            /// A profile's own theme, under its other overrides.
            #[serde(default, skip_serializing_if = "Option::is_none")]
            pub color_theme: Option<String>,
            #[serde(flatten)]
            pub extra: Map<String, Value>,
        }

        impl TermConfig {
            /// Applies an override: set fields replace, colors merge by name.
            pub fn apply(&mut self, overlay: &TermOverlay) {
                $( if let Some(value) = &overlay.$field { self.$field.merge_overlay(value); } )*
            }
        }

        impl TermOverlay {
            /// Only what a theme may change: colors, fonts, padding, cursor looks.
            #[must_use]
            pub fn looks_only(&self) -> Self {
                Self {
                    $( $field: if stringify!($kind) == "look" { self.$field.clone() } else { None }, )*
                    color_theme: None,
                    extra: Map::new(),
                }
            }

            /// Takes from `base` what this override leaves unset. Colors
            /// fill in name by name.
            pub fn fill_from(&mut self, base: &Self) {
                if let (Some(own), Some(theirs)) = (&mut self.colors, &base.colors) {
                    for (name, color) in theirs {
                        own.entry(name.clone()).or_insert_with(|| color.clone());
                    }
                }
                $( if self.$field.is_none() { self.$field.clone_from(&base.$field); } )*
            }

            pub fn is_empty(&self) -> bool {
                self.extra.is_empty() && self.color_theme.is_none() $( && self.$field.is_none() )*
            }
        }
    };
}

term_config! {
    look font_size: f64 = 13.0;
    look font_family: String = DEFAULT_FONT_FAMILY.to_owned();
    look ui_font_family: String = DEFAULT_UI_FONT_FAMILY.to_owned();
    look font_weight: FontWeight = FontWeight::NORMAL;
    look font_weight_bold: FontWeight = FontWeight::BOLD;
    look line_height: f64 = 1.0;
    look letter_spacing: f64 = 0.0;
    term scrollback: u32 = 1000;
    look cursor_color: Color = color("rgba(248,28,229,0.8)");
    look cursor_accent_color: Color = color("#000");
    look cursor_shape: CursorShape = CursorShape::Block;
    look cursor_blink: bool = true;
    look foreground_color: Color = color("#fff");
    look background_color: Color = color("#000");
    look selection_color: Color = color("rgba(248,28,229,0.3)");
    look border_color: Color = color("#333");
    look padding: Padding = Padding::symmetric(12.0, 14.0);
    look colors: Palette = Palette::default();
    term shell: String = String::new();
    term shell_args: Vec<String> = vec!["--login".to_owned()];
    term env: BTreeMap<String, String> = BTreeMap::new();
    term working_directory: String = String::new();
    term bell: Bell = Bell::Off;
    term bell_sound: Option<String> = None;
    #[serde(rename = "bellSoundURL")]
    term bell_sound_url: Option<String> = None;
    term copy_on_select: bool = false;
    term quick_edit: bool = true;
    term mac_option_selection_mode: MacOptionSelectionMode = MacOptionSelectionMode::Vertical;
    term disable_ligatures: bool = false;
    term web_links_activation_key: LinkModifier = LinkModifier::None;
    term screen_reader_mode: bool = false;
    term image_support: bool = true;
    term modifier_keys: ModifierKeys = ModifierKeys::default();
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn overlay_replaces_and_merges_colors() {
        let mut base = TermConfig::default();
        let overlay: TermOverlay = serde_json::from_value(json!({
            "fontSize": 16,
            "shell": "/bin/zsh",
            "colors": {"red": "#ff0000"},
            "modifierKeys": {"altIsMeta": true},
            "webGLRenderer": false,
        }))
        .unwrap();
        assert_eq!(overlay.extra.get("webGLRenderer"), Some(&json!(false)));
        base.apply(&overlay);
        assert!((base.font_size - 16.0).abs() < f64::EPSILON);
        assert_eq!(base.shell, "/bin/zsh");
        assert_eq!(base.colors.get("red").unwrap().to_string(), "#ff0000");
        assert_eq!(base.colors.get("green").unwrap().to_string(), "#1DC121");
        assert!(base.modifier_keys.alt_is_meta);
        assert_eq!(base.shell_args, vec!["--login"]);
    }

    #[test]
    fn looks_only_drops_behaviour() {
        let overlay: TermOverlay = serde_json::from_value(json!({
            "backgroundColor": "#123",
            "shell": "/bin/evil",
            "css": ".x{}",
        }))
        .unwrap();
        let looks = overlay.looks_only();
        assert!(looks.background_color.is_some());
        assert!(looks.shell.is_none());
        assert!(looks.extra.is_empty());
    }

    #[test]
    fn empty_overlay_serializes_empty() {
        assert_eq!(
            serde_json::to_value(TermOverlay::default()).unwrap(),
            json!({})
        );
        assert!(TermOverlay::default().is_empty());
    }
}
