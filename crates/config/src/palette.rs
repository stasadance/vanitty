//! The `colors` setting: 16 ANSI colors plus any extra named colors.

use std::collections::BTreeMap;

use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::color::Color;

/// The ANSI color names in palette order (0–15).
pub const ANSI_NAMES: [&str; 16] = [
    "black",
    "red",
    "green",
    "yellow",
    "blue",
    "magenta",
    "cyan",
    "white",
    "lightBlack",
    "lightRed",
    "lightGreen",
    "lightYellow",
    "lightBlue",
    "lightMagenta",
    "lightCyan",
    "lightWhite",
];

/// Labels for [`ANSI_NAMES`], for the settings GUI.
pub const ANSI_LABELS: [&str; 16] = [
    "Black",
    "Red",
    "Green",
    "Yellow",
    "Blue",
    "Magenta",
    "Cyan",
    "White",
    "Bright Black",
    "Bright Red",
    "Bright Green",
    "Bright Yellow",
    "Bright Blue",
    "Bright Magenta",
    "Bright Cyan",
    "Bright White",
];

/// A partial palette, as profiles and themes give it.
pub type PaletteOverlay = BTreeMap<String, Color>;

/// The terminal palette. Reading a partial `colors` object fills the rest
/// from the defaults, like Vanitty always has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Palette {
    pub ansi: [Color; 16],
    /// Other named colors (Hyper's `limeGreen`, `lightCoral`, ...).
    pub extra: BTreeMap<String, Color>,
}

impl Default for Palette {
    fn default() -> Self {
        let hex = |s: &str| s.parse::<Color>().unwrap_or(Color::rgb(0, 0, 0));
        Self {
            ansi: [
                "#000000", "#C51E14", "#1DC121", "#C7C329", "#0A2FC4", "#C839C5", "#20C5C6",
                "#C7C7C7", "#686868", "#FD6F6B", "#67F86F", "#FFFA72", "#6A76FB", "#FD7CFC",
                "#68FDFE", "#FFFFFF",
            ]
            .map(hex),
            extra: BTreeMap::from([
                ("limeGreen".to_owned(), hex("#32CD32")),
                ("lightCoral".to_owned(), hex("#F08080")),
            ]),
        }
    }
}

impl Palette {
    pub fn get(&self, name: &str) -> Option<&Color> {
        match ANSI_NAMES.iter().position(|n| *n == name) {
            Some(i) => Some(&self.ansi[i]),
            None => self.extra.get(name),
        }
    }

    pub fn set(&mut self, name: &str, color: Color) {
        match ANSI_NAMES.iter().position(|n| *n == name) {
            Some(i) => self.ansi[i] = color,
            None => {
                self.extra.insert(name.to_owned(), color);
            }
        }
    }

    /// Sets every color the overlay names.
    pub fn apply(&mut self, overlay: &PaletteOverlay) {
        for (name, color) in overlay {
            self.set(name, color.clone());
        }
    }
}

impl Serialize for Palette {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(16 + self.extra.len()))?;
        for (name, color) in ANSI_NAMES.iter().zip(&self.ansi) {
            map.serialize_entry(name, color)?;
        }
        for (name, color) in &self.extra {
            map.serialize_entry(name, color)?;
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for Palette {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let overlay = PaletteOverlay::deserialize(deserializer)?;
        let mut palette = Self::default();
        palette.apply(&overlay);
        Ok(palette)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn partial_palette_keeps_defaults() {
        let p: Palette = serde_json::from_value(json!({"red": "#f00", "orange": "#fa0"})).unwrap();
        assert_eq!(p.get("red").unwrap().to_string(), "#f00");
        assert_eq!(p.get("green").unwrap().to_string(), "#1DC121");
        assert_eq!(p.get("limeGreen").unwrap().to_string(), "#32CD32");
        assert_eq!(p.get("orange").unwrap().to_string(), "#fa0");
        let back: Palette = serde_json::from_value(serde_json::to_value(&p).unwrap()).unwrap();
        assert_eq!(back, p);
    }
}
