//! CSS colors as themes and settings write them.

use std::fmt;
use std::str::FromStr;
use std::sync::Arc;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// An sRGB color with alpha. Remembers how it was written, so saving
/// settings.json keeps `"#fff"` as `"#fff"`.
#[derive(Clone, Debug)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
    text: Option<Arc<str>>,
}

impl PartialEq for Color {
    fn eq(&self, other: &Self) -> bool {
        self.rgba() == other.rgba()
    }
}

impl Eq for Color {}

impl Color {
    pub const fn rgba8(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self {
            r,
            g,
            b,
            a,
            text: None,
        }
    }

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self::rgba8(r, g, b, 255)
    }

    /// `[r, g, b, a]` bytes.
    pub fn rgba(&self) -> [u8; 4] {
        [self.r, self.g, self.b, self.a]
    }

    /// `0xRRGGBBAA`.
    pub fn to_u32(&self) -> u32 {
        u32::from_be_bytes(self.rgba())
    }

    /// Components in 0.0–1.0.
    pub fn to_f32(&self) -> [f32; 4] {
        self.rgba().map(|c| f32::from(c) / 255.0)
    }

    /// Hue in degrees, then saturation, value and alpha in 0.0–1.0.
    pub fn to_hsva(&self) -> [f32; 4] {
        csscolorparser::Color::from_rgba8(self.r, self.g, self.b, self.a).to_hsva()
    }

    /// The opposite of [`Color::to_hsva`].
    #[allow(clippy::many_single_char_names)] // the usual names of color parts
    pub fn from_hsva([h, s, v, a]: [f32; 4]) -> Self {
        let [r, g, b, a] = csscolorparser::Color::from_hsva(h, s, v, a).to_rgba8();
        Self::rgba8(r, g, b, a)
    }

    /// Alpha in 0.0–1.0.
    pub fn alpha(&self) -> f32 {
        f32::from(self.a) / 255.0
    }

    pub fn is_opaque(&self) -> bool {
        self.a == 255
    }

    /// The same color with a new alpha, written canonically.
    #[must_use]
    pub fn with_alpha(&self, a: u8) -> Self {
        Self::rgba8(self.r, self.g, self.b, a)
    }

    /// Light by the YIQ rule the `color` npm package uses (`isLight`).
    pub fn is_light(&self) -> bool {
        let yiq =
            (u32::from(self.r) * 2126 + u32::from(self.g) * 7152 + u32::from(self.b) * 722) / 10000;
        yiq >= 128
    }

    /// `#rrggbb` when opaque, else `rgba(r,g,b,a)`.
    pub fn canonical(&self) -> String {
        if self.is_opaque() {
            format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
        } else {
            let alpha = (f64::from(self.a) / 255.0 * 1000.0).round() / 1000.0;
            format!("rgba({},{},{},{alpha})", self.r, self.g, self.b)
        }
    }
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.text {
            Some(text) => f.write_str(text),
            None => f.write_str(&self.canonical()),
        }
    }
}

/// Why a color didn't parse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColorError(pub String);

impl fmt::Display for ColorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "not a color: {:?}", self.0)
    }
}

impl std::error::Error for ColorError {}

impl FromStr for Color {
    type Err = ColorError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        let text = input.trim();
        let error = || ColorError(text.to_owned());
        // The crate also takes hex without `#`, which CSS doesn't. No color
        // name is made of hex digits alone.
        if text.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(error());
        }
        let [r, g, b, a] = csscolorparser::parse(text).map_err(|_| error())?.to_rgba8();
        Ok(Self {
            text: Some(text.into()),
            ..Self::rgba8(r, g, b, a)
        })
    }
}

impl Serialize for Color {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Color {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rgba(s: &str) -> [u8; 4] {
        s.parse::<Color>().unwrap().rgba()
    }

    #[test]
    fn hex_forms() {
        assert_eq!(rgba("#000"), [0, 0, 0, 255]);
        assert_eq!(rgba("#fff"), [255, 255, 255, 255]);
        assert_eq!(rgba("#C51E14"), [0xc5, 0x1e, 0x14, 255]);
        assert_eq!(rgba("#11223344"), [0x11, 0x22, 0x33, 0x44]);
        assert_eq!(rgba("#f008"), [255, 0, 0, 0x88]);
        assert!("#12345".parse::<Color>().is_err());
        assert!("#ggg".parse::<Color>().is_err());
    }

    #[test]
    fn functions() {
        assert_eq!(rgba("rgba(248,28,229,0.8)"), [248, 28, 229, 204]);
        assert_eq!(rgba("rgb(1, 2, 3)"), [1, 2, 3, 255]);
        assert_eq!(rgba("rgb(1 2 3 / 50%)"), [1, 2, 3, 128]);
        assert_eq!(rgba("RGBA(0,0,0,0)"), [0, 0, 0, 0]);
        assert_eq!(rgba("hsl(0, 100%, 50%)"), [255, 0, 0, 255]);
        assert_eq!(rgba("hsla(120, 100%, 25%, 1)"), [0, 128, 0, 255]);
        assert!("rgb(1,2)".parse::<Color>().is_err());
    }

    #[test]
    fn named_colors() {
        assert_eq!(rgba("white"), [255, 255, 255, 255]);
        assert_eq!(rgba("LimeGreen"), [0x32, 0xcd, 0x32, 255]);
        assert_eq!(rgba("transparent"), [0, 0, 0, 0]);
        assert!("notacolor".parse::<Color>().is_err());
        assert!("fff".parse::<Color>().is_err());
    }

    #[test]
    fn keeps_spelling_and_compares_by_value() {
        let c: Color = "#FFF".parse().unwrap();
        assert_eq!(c.to_string(), "#FFF");
        assert_eq!(c, Color::rgb(255, 255, 255));
        assert_eq!(Color::rgb(1, 2, 3).to_string(), "#010203");
        assert_eq!(Color::rgba8(0, 0, 0, 51).to_string(), "rgba(0,0,0,0.2)");
        assert_eq!(serde_json::to_string(&c).unwrap(), "\"#FFF\"");
    }

    #[test]
    fn lightness() {
        assert!(Color::rgb(255, 255, 255).is_light());
        assert!(!"#1e1e2e".parse::<Color>().unwrap().is_light());
        assert!("#eff1f5".parse::<Color>().unwrap().is_light());
    }
}
