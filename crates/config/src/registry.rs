//! A description of every setting, so the settings GUI is generated from
//! data. Keys are dotted paths for [`crate::Settings::get`] and friends.

use serde_json::Value;

use crate::keymap::Platform;
use crate::types::{
    Bell, Choice, ChoiceOption, CursorShape, LinkModifier, MacOptionSelectionMode, Visibility,
    WindowControls,
};

/// Settings GUI pages made of settings, in display order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Category {
    Appearance,
    Text,
    Cursor,
    Window,
    Terminal,
    Profiles,
    Session,
}

impl Category {
    pub const ALL: [Self; 7] = [
        Self::Appearance,
        Self::Text,
        Self::Cursor,
        Self::Window,
        Self::Terminal,
        Self::Profiles,
        Self::Session,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Appearance => "Appearance",
            Self::Text => "Text",
            Self::Cursor => "Cursor",
            Self::Window => "Window",
            Self::Terminal => "Terminal",
            Self::Profiles => "Profiles",
            Self::Session => "Session & Updates",
        }
    }
}

/// How a number is edited.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumberStyle {
    Slider,
    /// A text field with minus and plus buttons, for exact or wide ranges.
    Stepper,
}

/// What editor a setting gets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FieldKind {
    Bool {
        /// The stored value is the opposite of what the switch shows, for
        /// settings named "disable something".
        inverted: bool,
    },
    Number {
        min: f64,
        max: f64,
        step: f64,
        style: NumberStyle,
        /// Whole numbers only.
        integer: bool,
        unit: Option<&'static str>,
    },
    /// One of fixed JSON values.
    Choice(&'static [ChoiceOption]),
    Text {
        placeholder: &'static str,
        /// An empty field is stored as `null`.
        nullable: bool,
    },
    /// A file or folder path.
    Path {
        directory: bool,
        placeholder: &'static str,
        /// An empty field is stored as `null`.
        nullable: bool,
    },
    Color {
        /// Gets an opacity slider of its own, besides the one in the color
        /// picker.
        opacity: bool,
    },
    /// A CSS font family list; `monospace` for terminal fonts.
    Font {
        monospace: bool,
    },
    /// `normal`, `bold` or 100–900.
    FontWeight,
    /// CSS-like padding, e.g. `"12px 14px"`.
    Padding,
    StringList,
    /// String keys to string values (`env`).
    StringMap,
    /// The ANSI palette (`colors`): see [`crate::palette::ANSI_NAMES`].
    Palette,
    /// A theme id from [`crate::ThemeSet`]; `""` for none.
    Theme,
    /// The name of one of `profiles`.
    ProfileName,
    /// The profile list; each profile's `config` takes the fields with
    /// `profile: true`, under `profiles.<n>.config.<key>`.
    Profiles,
}

/// One setting.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Field {
    pub key: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub category: Category,
    /// The heading it goes under on its page.
    pub group: &'static str,
    pub kind: FieldKind,
    /// Profiles can override it.
    pub profile: bool,
    /// Where it does anything; empty means everywhere.
    pub platforms: &'static [Platform],
    /// Kept so old files still work. Shown only once set, or in a search.
    pub legacy: bool,
}

impl Field {
    pub fn applies_to(&self, platform: Platform) -> bool {
        self.platforms.is_empty() || self.platforms.contains(&platform)
    }

    /// Whether every word of `query` is in its name, description, choices or
    /// page.
    pub fn matches(&self, query: &str) -> bool {
        let mut texts = vec![
            self.label,
            self.description,
            self.key,
            self.group,
            self.category.label(),
        ];
        if let FieldKind::Choice(options) = self.kind {
            texts.extend(options.iter().map(|o| o.label));
        }
        matches_words(query, &texts)
    }

    /// Checks limits the setting's type doesn't: number ranges.
    pub fn check(&self, value: &Value) -> Result<(), String> {
        let FieldKind::Number {
            min, max, integer, ..
        } = self.kind
        else {
            return Ok(());
        };
        let number = value.as_f64().ok_or_else(|| "Enter a number.".to_owned())?;
        if !(min..=max).contains(&number) {
            return Err(format!("Must be between {min} and {max}."));
        }
        if integer && number.fract() != 0.0 {
            return Err("Must be a whole number.".to_owned());
        }
        Ok(())
    }
}

const BOOL: FieldKind = FieldKind::Bool { inverted: false };
const COLOR: FieldKind = FieldKind::Color { opacity: false };
const INVERTED: FieldKind = FieldKind::Bool { inverted: true };

const fn slider(min: f64, max: f64, step: f64, unit: Option<&'static str>) -> FieldKind {
    FieldKind::Number {
        min,
        max,
        step,
        style: NumberStyle::Slider,
        integer: false,
        unit,
    }
}

const fn text(placeholder: &'static str, nullable: bool) -> FieldKind {
    FieldKind::Text {
        placeholder,
        nullable,
    }
}

const fn path(directory: bool, placeholder: &'static str, nullable: bool) -> FieldKind {
    FieldKind::Path {
        directory,
        placeholder,
        nullable,
    }
}

const PX: Option<&str> = Some("px");
const NOT_MAC: &[Platform] = &[Platform::Linux, Platform::Windows];
const MAC: &[Platform] = &[Platform::Macos];
const ALL: &[Platform] = &[];

macro_rules! fields {
    (@legacy) => { false };
    (@legacy legacy) => { true };
    ($(
        $category:ident / $group:literal {
            $( $key:literal, $label:literal, $kind:expr, $profile:literal, $platforms:expr, $description:literal $(, $legacy:ident)?; )*
        }
    )*) => {
        /// Every setting, by page and group in display order.
        pub const FIELDS: &[Field] = &[
            $($( Field {
                key: $key,
                label: $label,
                description: $description,
                category: Category::$category,
                group: $group,
                kind: $kind,
                profile: $profile,
                platforms: $platforms,
                legacy: fields!(@legacy $($legacy)?),
            }, )*)*
        ];
    };
}

fields! {
    Appearance / "Theme" {
        "colorTheme", "Theme", FieldKind::Theme, true, ALL,
            "Built-in themes, and JSON files in your themes folder.";
        "themes", "Hyper themes", FieldKind::StringList, false, ALL,
            "Theme names from a Hyper config. Picking a theme above replaces them.", legacy;
    }
    Appearance / "Colors" {
        "foregroundColor", "Foreground", COLOR, true, ALL,
            "Text color.";
        "backgroundColor", "Background", FieldKind::Color { opacity: true }, true, ALL,
            "Background color. A transparent color makes the window see-through.";
        "selectionColor", "Selection", COLOR, true, ALL,
            "Behind selected text.";
        "borderColor", "Border", COLOR, true, ALL,
            "Window border, dividers and tab bar lines.";
        "colors", "ANSI palette", FieldKind::Palette, true, ALL,
            "The 16 ANSI colors programs draw with, and any extra named colors.";
    }

    Text / "Terminal font" {
        "fontFamily", "Font family", FieldKind::Font { monospace: true }, true, ALL,
            "Monospace font used for terminal text, and fonts to try for glyphs it lacks.";
        "fontSize", "Font size", FieldKind::Number { min: 5.0, max: 72.0, step: 1.0, style: NumberStyle::Stepper, integer: false, unit: PX }, true, ALL,
            "Terminal text size.";
        "fontWeight", "Font weight", FieldKind::FontWeight, true, ALL,
            "Weight for regular text.";
        "fontWeightBold", "Bold font weight", FieldKind::FontWeight, true, ALL,
            "Weight for bold text.";
        "disableLigatures", "Font ligatures", INVERTED, true, ALL,
            "Draw sequences like => and != as single glyphs.";
    }
    Text / "Spacing" {
        "lineHeight", "Line height", slider(0.5, 3.0, 0.05, Some("×")), true, ALL,
            "Multiple of the font size.";
        "letterSpacing", "Letter spacing", slider(-5.0, 20.0, 0.5, PX), true, ALL,
            "Extra space between cells.";
    }
    Text / "Interface" {
        "uiFontFamily", "Interface font", FieldKind::Font { monospace: false }, true, ALL,
            "Tabs, menus and other interface text.";
    }

    Cursor / "Cursor" {
        "cursorShape", "Cursor shape", FieldKind::Choice(CursorShape::OPTIONS), true, ALL,
            "How the cursor is drawn.";
        "cursorBlink", "Blinking cursor", BOOL, true, ALL,
            "Blink while the terminal has focus.";
        "cursorColor", "Cursor color", COLOR, true, ALL,
            "Fill of the cursor. Also used for search highlights.";
        "cursorAccentColor", "Cursor text color", COLOR, true, ALL,
            "Character drawn under a block cursor.";
    }

    Window / "Padding" {
        "padding", "Padding", FieldKind::Padding, true, ALL,
            "Space between the window edge and the text.";
    }
    Window / "Frame" {
        "borderRadius", "Window corner radius", slider(0.0, 32.0, 1.0, PX), false, NOT_MAC,
            "Linux: any radius. Windows 11: 0 is square, anything else uses system corners.";
        "showHamburgerMenu", "App menu button", FieldKind::Choice(Visibility::OPTIONS), false, NOT_MAC,
            "Menu button at the left of the tab bar.";
        "showWindowControls", "Window controls", FieldKind::Choice(WindowControls::OPTIONS), false, NOT_MAC,
            "Minimize, maximize and close buttons, and their side.";
    }

    Terminal / "Buffer" {
        "scrollback", "Scrollback", FieldKind::Number { min: 0.0, max: 1_000_000.0, step: 500.0, style: NumberStyle::Stepper, integer: true, unit: Some("lines") }, true, ALL,
            "Lines of history kept per pane.";
    }
    Terminal / "Selection & clipboard" {
        "copyOnSelect", "Copy on select", BOOL, true, ALL,
            "Selected text goes straight to the clipboard.";
        "quickEdit", "Right-click copy & paste", BOOL, true, ALL,
            "Right-click copies the selection, or pastes when nothing is selected.";
        "macOptionSelectionMode", "Option-drag selection", FieldKind::Choice(MacOptionSelectionMode::OPTIONS), true, MAC,
            "Column: Option-drag selects a block. Always: Option-click selects even when an app captures the mouse.";
    }
    Terminal / "Input" {
        "modifierKeys.altIsMeta", "Option as Meta", BOOL, true, MAC,
            "Send Option as Meta (Esc prefix) for readline, Emacs and Vim.";
        "modifierKeys.cmdIsMeta", "Cmd as Meta", BOOL, true, MAC,
            "Kept from Hyper configs. It has no effect.", legacy;
        "webLinksActivationKey", "Open links with", FieldKind::Choice(LinkModifier::OPTIONS), true, ALL,
            "Modifier needed to open links found in the terminal.";
    }
    Terminal / "Features" {
        "imageSupport", "Inline images", BOOL, true, ALL,
            "Show images sent with the Sixel and iTerm2 protocols.";
        "screenReaderMode", "Screen reader support", BOOL, true, ALL,
            "Expose terminal text to assistive tech. Slightly slower.";
    }
    Terminal / "Bell" {
        "bell", "Bell", FieldKind::Choice(Bell::OPTIONS), true, ALL,
            "What happens when a program rings the bell.";
        "bellSoundURL", "Bell sound", path(false, "Built-in chime", true), true, ALL,
            "Audio file to play. Empty plays the built-in chime.";
        "bellSound", "Bell sound (Hyper)", text("", true), true, ALL,
            "Older name for the bell sound. Used when Bell sound is empty.", legacy;
    }

    Profiles / "General" {
        "defaultProfile", "Default profile", FieldKind::ProfileName, false, ALL,
            "Used for new windows, tabs and splits.";
    }
    Profiles / "Profiles" {
        "profiles", "Profiles", FieldKind::Profiles, false, ALL,
            "Named shells, each with its own overrides of the other settings.";
        "shell", "Shell", path(false, "System default", false), true, ALL,
            "Program to launch. Empty uses your system's default shell.";
        "shellArgs", "Arguments", FieldKind::StringList, true, ALL,
            "Passed to the shell. Enter to add, Backspace to remove.";
        "workingDirectory", "Working directory", path(true, "~", false), true, ALL,
            "Where new sessions start. Empty is your home folder.";
        "env", "Environment variables", FieldKind::StringMap, true, ALL,
            "Added to the shell environment.";
    }

    Session / "Session" {
        "preserveCWD", "Open in current directory", BOOL, false, ALL,
            "New tabs and splits start in the focused pane's directory.";
        "restoreSession", "Restore previous session", BOOL, false, ALL,
            "Reopen windows, tabs, splits and their text on launch. When off, Reopen Last Session brings them back.";
        "restorePaneHistory", "Per-pane shell history", BOOL, false, ALL,
            "In bash, keep up-arrow history separate for every pane.";
    }
    Session / "Updates" {
        "disableAutoUpdates", "Install updates automatically", INVERTED, false, ALL,
            "Download updates in the background and apply them on restart.";
    }
}

/// Profile fields other than `config`.
pub const PROFILE_NAME: Field = profile_field("name", "Name", "Shown in the new tab menu.");

pub const PROFILE_ICON: Field = profile_field(
    "icon",
    "Icon",
    "A preset or any Nerd Font glyph. Picked from the shell when empty.",
);

const fn profile_field(key: &'static str, label: &'static str, description: &'static str) -> Field {
    Field {
        key,
        label,
        description,
        category: Category::Profiles,
        group: "Profiles",
        kind: text(label, true),
        profile: false,
        platforms: ALL,
        legacy: false,
    }
}

/// Whether every word of `query` appears somewhere in `texts`, ignoring case.
pub fn matches_words(query: &str, texts: &[&str]) -> bool {
    let text = texts.join(" ").to_lowercase();
    query
        .to_lowercase()
        .split_whitespace()
        .all(|word| text.contains(word))
}

pub fn field(key: &str) -> Option<&'static Field> {
    FIELDS.iter().find(|f| f.key == key)
}

pub fn fields_in(category: Category) -> impl Iterator<Item = &'static Field> {
    FIELDS.iter().filter(move |f| f.category == category)
}

/// The fields a profile can override.
pub fn profile_fields() -> impl Iterator<Item = &'static Field> {
    FIELDS.iter().filter(|f| f.profile)
}

/// The key of a profile's override of `field`, e.g. `profiles.2.config.shell`.
pub fn profile_key(index: usize, field: &Field) -> String {
    format!("profiles.{index}.config.{}", field.key)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use serde_json::json;

    use super::*;
    use crate::Settings;

    #[test]
    fn every_field_exists_and_every_setting_has_a_field() {
        let defaults = Settings::default();
        for f in FIELDS {
            assert!(defaults.get(f.key).is_some(), "{} has no default", f.key);
        }
        let Value::Object(map) = defaults.to_value() else {
            panic!()
        };
        let keys: BTreeSet<&str> = FIELDS
            .iter()
            .map(|f| f.key.split('.').next().unwrap_or(f.key))
            .collect();
        for key in map.keys() {
            assert!(keys.contains(key.as_str()), "{key} has no field");
        }
        let unique: BTreeSet<&str> = FIELDS.iter().map(|f| f.key).collect();
        assert_eq!(unique.len(), FIELDS.len());
        let mut cats: Vec<Category> = FIELDS.iter().map(|f| f.category).collect();
        cats.dedup();
        assert!(
            cats.windows(2).all(|w| w[0] < w[1]),
            "fields grouped by category"
        );
        let mut groups: Vec<_> = FIELDS.iter().map(|f| (f.category, f.group)).collect();
        groups.dedup();
        let unique: BTreeSet<_> = groups.iter().collect();
        assert_eq!(unique.len(), groups.len(), "each group is in one piece");
    }

    #[test]
    fn number_limits() {
        let size = field("fontSize").unwrap();
        assert!(size.check(&json!(13)).is_ok());
        assert!(size.check(&json!(13.5)).is_ok());
        assert!(size.check(&json!(400)).is_err());
        assert!(size.check(&json!("x")).is_err());
        assert!(field("scrollback").unwrap().check(&json!(1.5)).is_err());
        assert!(
            FIELDS
                .iter()
                .all(|f| { f.check(&Settings::default().get(f.key).unwrap()).is_ok() })
        );
    }

    #[test]
    fn search() {
        let hits = |q: &str| -> Vec<&str> {
            FIELDS
                .iter()
                .filter(|f| f.matches(q))
                .map(|f| f.key)
                .collect()
        };
        assert_eq!(hits("blinking"), ["cursorBlink"]);
        assert_eq!(hits("BELL sound file"), ["bellSoundURL"]);
        assert!(hits("no such thing").is_empty());
    }

    #[test]
    fn profile_fields_are_settable_on_a_profile() {
        let mut s = Settings::default();
        for f in profile_fields() {
            let value = Settings::default().get(f.key).unwrap();
            let value = if value.is_null() { json!("x") } else { value };
            s.set(&profile_key(0, f), value)
                .unwrap_or_else(|e| panic!("{e}"));
        }
        assert!(s.profiles[0].config.extra.is_empty());
    }
}
