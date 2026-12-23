//! Small value types used by settings: choice enums, padding, font weight.

use std::fmt;
use std::str::FromStr;

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

/// A JSON literal one of a setting's choices is written as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChoiceValue {
    Str(&'static str),
    Bool(bool),
}

impl ChoiceValue {
    pub fn to_value(self) -> Value {
        match self {
            Self::Str(s) => Value::from(s),
            Self::Bool(b) => Value::Bool(b),
        }
    }

    /// Strings compare case-insensitively, so `"block"` reads as `"BLOCK"`.
    pub fn matches(self, value: &Value) -> bool {
        match (self, value) {
            (Self::Str(s), Value::String(v)) => s.eq_ignore_ascii_case(v),
            (Self::Bool(b), Value::Bool(v)) => b == *v,
            _ => false,
        }
    }
}

/// One choice of an enum setting, for the settings GUI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChoiceOption {
    pub value: ChoiceValue,
    pub label: &'static str,
}

/// An enum setting whose variants are written as JSON literals.
pub trait Choice: Sized + Copy + PartialEq + 'static {
    /// In variant order.
    const OPTIONS: &'static [ChoiceOption];
    fn variants() -> &'static [Self];

    fn choice_value(self) -> ChoiceValue {
        let index = Self::variants()
            .iter()
            .position(|v| *v == self)
            .unwrap_or_default();
        Self::OPTIONS[index].value
    }

    fn label(self) -> &'static str {
        let index = Self::variants()
            .iter()
            .position(|v| *v == self)
            .unwrap_or_default();
        Self::OPTIONS[index].label
    }

    fn from_value(value: &Value) -> Option<Self> {
        Self::OPTIONS
            .iter()
            .position(|o| o.value.matches(value))
            .map(|i| Self::variants()[i])
    }
}

macro_rules! choice_enum {
    (
        $(#[$meta:meta])*
        pub enum $name:ident {
            $( $(#[$vmeta:meta])* $variant:ident = $value:expr, $label:literal; )*
        }
        default $default:ident
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum $name {
            $( $(#[$vmeta])* $variant, )*
        }

        impl Default for $name {
            fn default() -> Self {
                Self::$default
            }
        }

        impl Choice for $name {
            const OPTIONS: &'static [ChoiceOption] = &[
                $( ChoiceOption { value: $value, label: $label }, )*
            ];

            fn variants() -> &'static [Self] {
                &[$( Self::$variant, )*]
            }
        }

        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                self.choice_value().to_value().serialize(serializer)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let value = Value::deserialize(deserializer)?;
                <Self as Choice>::from_value(&value).ok_or_else(|| {
                    let allowed: Vec<String> = Self::OPTIONS
                        .iter()
                        .map(|o| o.value.to_value().to_string())
                        .collect();
                    D::Error::custom(format!(
                        "{value} isn't one of {}",
                        allowed.join(", ")
                    ))
                })
            }
        }
    };
}

use ChoiceValue::{Bool, Str};

choice_enum! {
    pub enum CursorShape {
        Block = Str("BLOCK"), "Block";
        Beam = Str("BEAM"), "Beam";
        Underline = Str("UNDERLINE"), "Underline";
    }
    default Block
}

choice_enum! {
    /// What the terminal bell does.
    pub enum Bell {
        Off = Bool(false), "Off";
        Sound = Str("SOUND"), "Play a sound";
    }
    default Off
}

choice_enum! {
    /// `macOptionSelectionMode`.
    pub enum MacOptionSelectionMode {
        Vertical = Str("vertical"), "Column selection";
        Force = Str("force"), "Always select";
    }
    default Vertical
}

choice_enum! {
    /// The modifier needed to open links (`webLinksActivationKey`).
    pub enum LinkModifier {
        None = Str(""), "None (click)";
        Ctrl = Str("ctrl"), "Ctrl";
        Alt = Str("alt"), "Alt";
        Meta = Str("meta"), "Meta (Cmd/Win)";
        Shift = Str("shift"), "Shift";
    }
    default None
}

choice_enum! {
    /// `showHamburgerMenu`: `""` means the platform default.
    pub enum Visibility {
        Auto = Str(""), "Default";
        Show = Bool(true), "Show";
        Hide = Bool(false), "Hide";
    }
    default Auto
}

impl Visibility {
    pub fn is_shown(self, default: bool) -> bool {
        match self {
            Self::Auto => default,
            Self::Show => true,
            Self::Hide => false,
        }
    }
}

choice_enum! {
    /// `showWindowControls`: `""` means the platform default (right side).
    pub enum WindowControls {
        Auto = Str(""), "Default";
        Show = Bool(true), "Show";
        Hide = Bool(false), "Hide";
        Left = Str("left"), "Show on the left";
    }
    default Auto
}

/// A CSS font weight: `normal` (400), `bold` (700) or 1–1000.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FontWeight(pub u16);

impl FontWeight {
    pub const NORMAL: Self = Self(400);
    pub const BOLD: Self = Self(700);
}

impl Serialize for FontWeight {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match *self {
            Self::NORMAL => serializer.serialize_str("normal"),
            Self::BOLD => serializer.serialize_str("bold"),
            Self(n) => serializer.serialize_u16(n),
        }
    }
}

impl<'de> Deserialize<'de> for FontWeight {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = Value::deserialize(deserializer)?;
        let weight = match &value {
            Value::String(s) => match s.trim().to_ascii_lowercase().as_str() {
                "normal" => Some(Self::NORMAL),
                "bold" => Some(Self::BOLD),
                n => n.parse::<u16>().ok().map(Self),
            },
            Value::Number(n) => n.as_u64().and_then(|n| u16::try_from(n).ok()).map(Self),
            _ => None,
        };
        weight
            .filter(|w| (1..=1000).contains(&w.0))
            .ok_or_else(|| D::Error::custom(format!("{value} isn't a font weight")))
    }
}

/// Padding around the terminal, in pixels, written like CSS: `"12px 14px"`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Padding {
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub left: f64,
}

impl Padding {
    pub const fn uniform(px: f64) -> Self {
        Self {
            top: px,
            right: px,
            bottom: px,
            left: px,
        }
    }

    pub const fn symmetric(vertical: f64, horizontal: f64) -> Self {
        Self {
            top: vertical,
            right: horizontal,
            bottom: vertical,
            left: horizontal,
        }
    }
}

/// Why a padding didn't parse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaddingError(pub String);

impl fmt::Display for PaddingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "not a padding: {:?} (use 1 to 4 pixel values, e.g. \"12px 14px\")",
            self.0
        )
    }
}

impl std::error::Error for PaddingError {}

impl FromStr for Padding {
    type Err = PaddingError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let error = || PaddingError(s.to_owned());
        let values = s
            .split_whitespace()
            .map(|part| {
                let number = part.strip_suffix("px").unwrap_or(part);
                number
                    .parse::<f64>()
                    .ok()
                    .filter(|n| n.is_finite() && *n >= 0.0)
            })
            .collect::<Option<Vec<f64>>>()
            .ok_or_else(error)?;
        match values[..] {
            [all] => Ok(Self::uniform(all)),
            [v, h] => Ok(Self::symmetric(v, h)),
            [top, h, bottom] => Ok(Self {
                top,
                right: h,
                bottom,
                left: h,
            }),
            [top, right, bottom, left] => Ok(Self {
                top,
                right,
                bottom,
                left,
            }),
            _ => Err(error()),
        }
    }
}

impl fmt::Display for Padding {
    #[allow(clippy::float_cmp)]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            top,
            right,
            bottom,
            left,
        } = *self;
        if right == left {
            if top == bottom {
                if top == right {
                    return write!(f, "{top}px");
                }
                return write!(f, "{top}px {right}px");
            }
            return write!(f, "{top}px {right}px {bottom}px");
        }
        write!(f, "{top}px {right}px {bottom}px {left}px")
    }
}

impl Serialize for Padding {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Padding {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        match Value::deserialize(deserializer)? {
            Value::Number(n) => n
                .as_f64()
                .filter(|n| *n >= 0.0)
                .map(Self::uniform)
                .ok_or_else(|| D::Error::custom("padding can't be negative")),
            Value::String(s) => s.parse().map_err(D::Error::custom),
            other => Err(D::Error::custom(format!("{other} isn't a padding"))),
        }
    }
}

/// `modifierKeys`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ModifierKeys {
    /// Use Option as Meta on macOS.
    pub alt_is_meta: bool,
    /// Kept for Hyper compatibility.
    pub cmd_is_meta: bool,
}

/// A profile's partial `modifierKeys`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModifierKeysOverlay {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alt_is_meta: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cmd_is_meta: Option<bool>,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn choices_round_trip() {
        for (value, bell) in [(json!(false), Bell::Off), (json!("SOUND"), Bell::Sound)] {
            assert_eq!(serde_json::from_value::<Bell>(value.clone()).unwrap(), bell);
            assert_eq!(serde_json::to_value(bell).unwrap(), value);
        }
        assert_eq!(
            serde_json::from_value::<CursorShape>(json!("beam")).unwrap(),
            CursorShape::Beam
        );
        assert_eq!(
            serde_json::to_value(WindowControls::Left).unwrap(),
            json!("left")
        );
        assert_eq!(
            serde_json::from_value::<Visibility>(json!("")).unwrap(),
            Visibility::Auto
        );
        assert!(serde_json::from_value::<Bell>(json!("LOUD")).is_err());
        assert_eq!(LinkModifier::Meta.label(), "Meta (Cmd/Win)");
    }

    #[test]
    fn font_weight() {
        let w = |v: Value| serde_json::from_value::<FontWeight>(v).unwrap();
        assert_eq!(w(json!("normal")), FontWeight::NORMAL);
        assert_eq!(w(json!("bold")), FontWeight::BOLD);
        assert_eq!(w(json!(600)), FontWeight(600));
        assert_eq!(w(json!("300")), FontWeight(300));
        assert_eq!(
            serde_json::to_value(FontWeight(700)).unwrap(),
            json!("bold")
        );
        assert_eq!(serde_json::to_value(FontWeight(500)).unwrap(), json!(500));
        assert!(serde_json::from_value::<FontWeight>(json!("heavy")).is_err());
    }

    #[test]
    fn padding() {
        let p = |s: &str| s.parse::<Padding>().unwrap();
        assert_eq!(p("12px 14px"), Padding::symmetric(12.0, 14.0));
        assert_eq!(p("8"), Padding::uniform(8.0));
        assert_eq!(
            p("1px 2px 3px 4px"),
            Padding {
                top: 1.0,
                right: 2.0,
                bottom: 3.0,
                left: 4.0
            }
        );
        assert_eq!(p("1px 2px 3px").to_string(), "1px 2px 3px");
        assert_eq!(p("12px 14px").to_string(), "12px 14px");
        assert_eq!(p("0").to_string(), "0px");
        assert_eq!(p("1.5px").to_string(), "1.5px");
        assert!("1em".parse::<Padding>().is_err());
        assert!("".parse::<Padding>().is_err());
        assert!("1 2 3 4 5".parse::<Padding>().is_err());
        assert_eq!(
            serde_json::from_value::<Padding>(json!(10)).unwrap(),
            Padding::uniform(10.0)
        );
    }
}
