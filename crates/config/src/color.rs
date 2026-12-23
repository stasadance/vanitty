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
        let lower = text.to_ascii_lowercase();
        let [r, g, b, a] = parse_hex(&lower)
            .or_else(|| parse_function(&lower))
            .or_else(|| named(&lower))
            .ok_or_else(|| ColorError(text.to_owned()))?;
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

fn parse_hex(s: &str) -> Option<[u8; 4]> {
    let hex = s.strip_prefix('#')?;
    if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let digit = |i: usize| u8::from_str_radix(&hex[i..=i], 16).ok();
    let pair = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    match hex.len() {
        3 | 4 => {
            let mut out = [255; 4];
            for (i, slot) in out.iter_mut().enumerate().take(hex.len()) {
                *slot = digit(i)? * 17;
            }
            Some(out)
        }
        6 | 8 => {
            let mut out = [255; 4];
            for (i, slot) in out.iter_mut().enumerate().take(hex.len() / 2) {
                *slot = pair(i * 2)?;
            }
            Some(out)
        }
        _ => None,
    }
}

/// `rgb()`, `rgba()`, `hsl()` and `hsla()`, with commas or spaces and an
/// optional `/ alpha`.
fn parse_function(s: &str) -> Option<[u8; 4]> {
    let open = s.find('(')?;
    let name = s[..open].trim();
    let args = s[open + 1..].strip_suffix(')')?;
    let parts: Vec<&str> = args
        .split([',', ' ', '/'])
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .collect();
    if !(3..=4).contains(&parts.len()) {
        return None;
    }
    let alpha = match parts.get(3) {
        Some(a) => to_byte(fraction(a)?),
        None => 255,
    };
    match name {
        "rgb" | "rgba" => {
            let channel = |p: &str| -> Option<u8> {
                let value = match p.strip_suffix('%') {
                    Some(pct) => pct.parse::<f64>().ok()? / 100.0,
                    None => p.parse::<f64>().ok()? / 255.0,
                };
                Some(to_byte(value))
            };
            Some([
                channel(parts[0])?,
                channel(parts[1])?,
                channel(parts[2])?,
                alpha,
            ])
        }
        "hsl" | "hsla" => {
            let hue = parts[0].trim_end_matches("deg").parse::<f64>().ok()?;
            let sat = parts[1].strip_suffix('%')?.parse::<f64>().ok()? / 100.0;
            let light = parts[2].strip_suffix('%')?.parse::<f64>().ok()? / 100.0;
            let [r, g, b] = hsl_to_rgb(hue, sat.clamp(0.0, 1.0), light.clamp(0.0, 1.0));
            Some([to_byte(r), to_byte(g), to_byte(b), alpha])
        }
        _ => None,
    }
}

/// `0.5` or `50%`.
fn fraction(p: &str) -> Option<f64> {
    match p.strip_suffix('%') {
        Some(pct) => Some(pct.parse::<f64>().ok()? / 100.0),
        None => p.parse::<f64>().ok(),
    }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn to_byte(unit: f64) -> u8 {
    (unit.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn hsl_to_rgb(hue: f64, sat: f64, light: f64) -> [f64; 3] {
    let chroma = (1.0 - (2.0 * light - 1.0).abs()) * sat;
    let sector = hue.rem_euclid(360.0) / 60.0;
    let second = chroma * (1.0 - (sector % 2.0 - 1.0).abs());
    let [red, green, blue] = match sector {
        s if s < 1.0 => [chroma, second, 0.0],
        s if s < 2.0 => [second, chroma, 0.0],
        s if s < 3.0 => [0.0, chroma, second],
        s if s < 4.0 => [0.0, second, chroma],
        s if s < 5.0 => [second, 0.0, chroma],
        _ => [chroma, 0.0, second],
    };
    let offset = light - chroma / 2.0;
    [red + offset, green + offset, blue + offset]
}

fn named(s: &str) -> Option<[u8; 4]> {
    if s == "transparent" {
        return Some([0, 0, 0, 0]);
    }
    let index = NAMED.binary_search_by(|(name, _)| name.cmp(&s)).ok()?;
    parse_hex(NAMED[index].1)
}

/// CSS named colors, sorted for binary search.
const NAMED: &[(&str, &str)] = &[
    ("aliceblue", "#f0f8ff"),
    ("antiquewhite", "#faebd7"),
    ("aqua", "#00ffff"),
    ("aquamarine", "#7fffd4"),
    ("azure", "#f0ffff"),
    ("beige", "#f5f5dc"),
    ("bisque", "#ffe4c4"),
    ("black", "#000000"),
    ("blanchedalmond", "#ffebcd"),
    ("blue", "#0000ff"),
    ("blueviolet", "#8a2be2"),
    ("brown", "#a52a2a"),
    ("burlywood", "#deb887"),
    ("cadetblue", "#5f9ea0"),
    ("chartreuse", "#7fff00"),
    ("chocolate", "#d2691e"),
    ("coral", "#ff7f50"),
    ("cornflowerblue", "#6495ed"),
    ("cornsilk", "#fff8dc"),
    ("crimson", "#dc143c"),
    ("cyan", "#00ffff"),
    ("darkblue", "#00008b"),
    ("darkcyan", "#008b8b"),
    ("darkgoldenrod", "#b8860b"),
    ("darkgray", "#a9a9a9"),
    ("darkgreen", "#006400"),
    ("darkgrey", "#a9a9a9"),
    ("darkkhaki", "#bdb76b"),
    ("darkmagenta", "#8b008b"),
    ("darkolivegreen", "#556b2f"),
    ("darkorange", "#ff8c00"),
    ("darkorchid", "#9932cc"),
    ("darkred", "#8b0000"),
    ("darksalmon", "#e9967a"),
    ("darkseagreen", "#8fbc8f"),
    ("darkslateblue", "#483d8b"),
    ("darkslategray", "#2f4f4f"),
    ("darkslategrey", "#2f4f4f"),
    ("darkturquoise", "#00ced1"),
    ("darkviolet", "#9400d3"),
    ("deeppink", "#ff1493"),
    ("deepskyblue", "#00bfff"),
    ("dimgray", "#696969"),
    ("dimgrey", "#696969"),
    ("dodgerblue", "#1e90ff"),
    ("firebrick", "#b22222"),
    ("floralwhite", "#fffaf0"),
    ("forestgreen", "#228b22"),
    ("fuchsia", "#ff00ff"),
    ("gainsboro", "#dcdcdc"),
    ("ghostwhite", "#f8f8ff"),
    ("gold", "#ffd700"),
    ("goldenrod", "#daa520"),
    ("gray", "#808080"),
    ("green", "#008000"),
    ("greenyellow", "#adff2f"),
    ("grey", "#808080"),
    ("honeydew", "#f0fff0"),
    ("hotpink", "#ff69b4"),
    ("indianred", "#cd5c5c"),
    ("indigo", "#4b0082"),
    ("ivory", "#fffff0"),
    ("khaki", "#f0e68c"),
    ("lavender", "#e6e6fa"),
    ("lavenderblush", "#fff0f5"),
    ("lawngreen", "#7cfc00"),
    ("lemonchiffon", "#fffacd"),
    ("lightblue", "#add8e6"),
    ("lightcoral", "#f08080"),
    ("lightcyan", "#e0ffff"),
    ("lightgoldenrodyellow", "#fafad2"),
    ("lightgray", "#d3d3d3"),
    ("lightgreen", "#90ee90"),
    ("lightgrey", "#d3d3d3"),
    ("lightpink", "#ffb6c1"),
    ("lightsalmon", "#ffa07a"),
    ("lightseagreen", "#20b2aa"),
    ("lightskyblue", "#87cefa"),
    ("lightslategray", "#778899"),
    ("lightslategrey", "#778899"),
    ("lightsteelblue", "#b0c4de"),
    ("lightyellow", "#ffffe0"),
    ("lime", "#00ff00"),
    ("limegreen", "#32cd32"),
    ("linen", "#faf0e6"),
    ("magenta", "#ff00ff"),
    ("maroon", "#800000"),
    ("mediumaquamarine", "#66cdaa"),
    ("mediumblue", "#0000cd"),
    ("mediumorchid", "#ba55d3"),
    ("mediumpurple", "#9370db"),
    ("mediumseagreen", "#3cb371"),
    ("mediumslateblue", "#7b68ee"),
    ("mediumspringgreen", "#00fa9a"),
    ("mediumturquoise", "#48d1cc"),
    ("mediumvioletred", "#c71585"),
    ("midnightblue", "#191970"),
    ("mintcream", "#f5fffa"),
    ("mistyrose", "#ffe4e1"),
    ("moccasin", "#ffe4b5"),
    ("navajowhite", "#ffdead"),
    ("navy", "#000080"),
    ("oldlace", "#fdf5e6"),
    ("olive", "#808000"),
    ("olivedrab", "#6b8e23"),
    ("orange", "#ffa500"),
    ("orangered", "#ff4500"),
    ("orchid", "#da70d6"),
    ("palegoldenrod", "#eee8aa"),
    ("palegreen", "#98fb98"),
    ("paleturquoise", "#afeeee"),
    ("palevioletred", "#db7093"),
    ("papayawhip", "#ffefd5"),
    ("peachpuff", "#ffdab9"),
    ("peru", "#cd853f"),
    ("pink", "#ffc0cb"),
    ("plum", "#dda0dd"),
    ("powderblue", "#b0e0e6"),
    ("purple", "#800080"),
    ("rebeccapurple", "#663399"),
    ("red", "#ff0000"),
    ("rosybrown", "#bc8f8f"),
    ("royalblue", "#4169e1"),
    ("saddlebrown", "#8b4513"),
    ("salmon", "#fa8072"),
    ("sandybrown", "#f4a460"),
    ("seagreen", "#2e8b57"),
    ("seashell", "#fff5ee"),
    ("sienna", "#a0522d"),
    ("silver", "#c0c0c0"),
    ("skyblue", "#87ceeb"),
    ("slateblue", "#6a5acd"),
    ("slategray", "#708090"),
    ("slategrey", "#708090"),
    ("snow", "#fffafa"),
    ("springgreen", "#00ff7f"),
    ("steelblue", "#4682b4"),
    ("tan", "#d2b48c"),
    ("teal", "#008080"),
    ("thistle", "#d8bfd8"),
    ("tomato", "#ff6347"),
    ("turquoise", "#40e0d0"),
    ("violet", "#ee82ee"),
    ("wheat", "#f5deb3"),
    ("white", "#ffffff"),
    ("whitesmoke", "#f5f5f5"),
    ("yellow", "#ffff00"),
    ("yellowgreen", "#9acd32"),
];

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
        assert!(NAMED.windows(2).all(|w| w[0].0 < w[1].0));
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
