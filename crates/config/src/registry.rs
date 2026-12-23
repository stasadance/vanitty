//! A description of every setting, so the settings GUI is generated from
//! data. Keys are dotted paths for [`crate::Settings::get`] and friends.

use crate::keymap::Platform;
use crate::types::{
    Bell, Choice, ChoiceOption, CursorShape, LinkModifier, MacOptionSelectionMode, Visibility,
    WindowControls,
};

/// Settings GUI sections, in display order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Category {
    Appearance,
    Terminal,
    Cursor,
    Colors,
    Shell,
    Behavior,
    Window,
    Profiles,
    Updates,
}

impl Category {
    pub const ALL: [Self; 9] = [
        Self::Appearance,
        Self::Terminal,
        Self::Cursor,
        Self::Colors,
        Self::Shell,
        Self::Behavior,
        Self::Window,
        Self::Profiles,
        Self::Updates,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Appearance => "Appearance",
            Self::Terminal => "Terminal",
            Self::Cursor => "Cursor",
            Self::Colors => "Colors",
            Self::Shell => "Shell",
            Self::Behavior => "Behavior",
            Self::Window => "Window",
            Self::Profiles => "Profiles",
            Self::Updates => "Updates",
        }
    }
}

/// What editor a setting gets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FieldKind {
    Bool,
    Number {
        min: Option<f64>,
        max: Option<f64>,
        step: f64,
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
    },
    Color,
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
    pub kind: FieldKind,
    /// Profiles can override it.
    pub profile: bool,
    /// Where it does anything; empty means everywhere.
    pub platforms: &'static [Platform],
}

impl Field {
    pub fn applies_to(&self, platform: Platform) -> bool {
        self.platforms.is_empty() || self.platforms.contains(&platform)
    }
}

const fn number(min: f64, max: f64, step: f64, unit: Option<&'static str>) -> FieldKind {
    FieldKind::Number {
        min: Some(min),
        max: Some(max),
        step,
        integer: false,
        unit,
    }
}

const fn text(placeholder: &'static str) -> FieldKind {
    FieldKind::Text {
        placeholder,
        nullable: false,
    }
}

const PX: Option<&str> = Some("px");
const NOT_MAC: &[Platform] = &[Platform::Linux, Platform::Windows];
const MAC: &[Platform] = &[Platform::Macos];
const ALL: &[Platform] = &[];

macro_rules! fields {
    ($( $key:literal, $label:literal, $category:ident, $kind:expr, $profile:literal, $platforms:expr, $description:literal; )*) => {
        /// Every setting, grouped by category in display order.
        pub const FIELDS: &[Field] = &[
            $( Field {
                key: $key,
                label: $label,
                description: $description,
                category: Category::$category,
                kind: $kind,
                profile: $profile,
                platforms: $platforms,
            }, )*
        ];
    };
}

fields! {
    "colorTheme", "Theme", Appearance, FieldKind::Theme, false, ALL,
        "A built-in theme, or a JSON file in the themes folder of your config directory.";
    "fontFamily", "Font", Appearance, FieldKind::Font { monospace: true }, true, ALL,
        "Terminal font family, with fallbacks.";
    "fontSize", "Font size", Appearance, number(5.0, 72.0, 1.0, PX), true, ALL,
        "Font size in pixels.";
    "fontWeight", "Font weight", Appearance, FieldKind::FontWeight, true, ALL,
        "Font weight: normal, bold, or 100-900.";
    "fontWeightBold", "Bold font weight", Appearance, FieldKind::FontWeight, true, ALL,
        "Font weight for bold text.";
    "lineHeight", "Line height", Appearance, number(0.5, 3.0, 0.05, None), true, ALL,
        "Line height as a multiple of the font size.";
    "letterSpacing", "Letter spacing", Appearance, number(-5.0, 20.0, 0.5, PX), true, ALL,
        "Extra space between letters, in pixels.";
    "uiFontFamily", "Interface font", Appearance, FieldKind::Font { monospace: false }, true, ALL,
        "Font family for tabs and other UI.";
    "padding", "Padding", Appearance, FieldKind::Padding, true, ALL,
        "Space around the terminal, like CSS: \"12px 14px\" is 12px top and bottom, 14px left and right.";
    "disableLigatures", "Disable ligatures", Appearance, FieldKind::Bool, true, ALL,
        "Turn off font ligatures such as => and !=.";
    "themes", "Hyper themes", Appearance, FieldKind::StringList, false, ALL,
        "Hyper theme names, e.g. \"hyper-snazzy\". Each applies when Vanitty has a theme of that name.";

    "scrollback", "Scrollback", Terminal, FieldKind::Number { min: Some(0.0), max: Some(1_000_000.0), step: 100.0, integer: true, unit: Some("lines") }, true, ALL,
        "Lines kept in the scrollback buffer.";
    "bell", "Bell", Terminal, FieldKind::Choice(Bell::OPTIONS), true, ALL,
        "Play a sound on the terminal bell, or do nothing.";
    "bellSoundURL", "Bell sound", Terminal, FieldKind::Text { placeholder: "Default sound", nullable: true }, true, ALL,
        "Path or URL of a custom bell sound.";
    "bellSound", "Bell sound (Hyper)", Terminal, FieldKind::Text { placeholder: "", nullable: true }, true, ALL,
        "Hyper's older bell sound option. Used when Bell sound is empty.";
    "webLinksActivationKey", "Link modifier", Terminal, FieldKind::Choice(LinkModifier::OPTIONS), true, ALL,
        "Modifier needed to open links. None opens them on click.";
    "imageSupport", "Inline images", Terminal, FieldKind::Bool, true, ALL,
        "Show inline images (sixel and iTerm2 protocol).";
    "screenReaderMode", "Screen reader support", Terminal, FieldKind::Bool, true, ALL,
        "Expose terminal content to screen readers.";
    "modifierKeys.altIsMeta", "Option as Meta", Terminal, FieldKind::Bool, true, MAC,
        "Use Option as Meta on macOS.";
    "modifierKeys.cmdIsMeta", "Cmd as Meta", Terminal, FieldKind::Bool, true, MAC,
        "Reserved for compatibility with Hyper.";

    "cursorShape", "Cursor shape", Cursor, FieldKind::Choice(CursorShape::OPTIONS), true, ALL,
        "Cursor shape.";
    "cursorBlink", "Blink", Cursor, FieldKind::Bool, true, ALL,
        "Blink the cursor.";
    "cursorColor", "Cursor color", Cursor, FieldKind::Color, true, ALL,
        "Cursor color. Also used for search highlights.";
    "cursorAccentColor", "Text under cursor", Cursor, FieldKind::Color, true, ALL,
        "Color of the text under a block cursor.";

    "foregroundColor", "Text", Colors, FieldKind::Color, true, ALL,
        "Text color.";
    "backgroundColor", "Background", Colors, FieldKind::Color, true, ALL,
        "Background color. A transparent color makes the window see-through.";
    "selectionColor", "Selection", Colors, FieldKind::Color, true, ALL,
        "Selection color.";
    "borderColor", "Border", Colors, FieldKind::Color, true, ALL,
        "Window border, divider and tab color.";
    "colors", "ANSI colors", Colors, FieldKind::Palette, true, ALL,
        "The 16 ANSI colors.";

    "shell", "Shell", Shell, FieldKind::Path { directory: false }, true, ALL,
        "Shell to run. Empty uses $SHELL (or COMSPEC on Windows).";
    "shellArgs", "Shell arguments", Shell, FieldKind::StringList, true, ALL,
        "Arguments passed to the shell.";
    "env", "Environment", Shell, FieldKind::StringMap, true, ALL,
        "Extra environment variables.";
    "workingDirectory", "Start in", Shell, FieldKind::Path { directory: true }, true, ALL,
        "Directory new sessions start in. Empty uses your home directory.";
    "preserveCWD", "Keep directory", Shell, FieldKind::Bool, false, ALL,
        "Open new tabs and splits in the current directory.";
    "restorePaneHistory", "Per-pane history", Shell, FieldKind::Bool, false, ALL,
        "In bash, keep each pane's commands so a reopened pane gets them back on the up arrow.";

    "copyOnSelect", "Copy on select", Behavior, FieldKind::Bool, true, ALL,
        "Copy text to the clipboard when you select it.";
    "quickEdit", "Right-click copy and paste", Behavior, FieldKind::Bool, true, ALL,
        "Right-click copies the selection, or pastes when nothing is selected.";
    "macOptionSelectionMode", "Option-click selection", Behavior, FieldKind::Choice(MacOptionSelectionMode::OPTIONS), true, MAC,
        "\"Always select\" makes Option+click always select on macOS.";
    "restoreSession", "Restore session", Behavior, FieldKind::Bool, false, ALL,
        "Reopen your windows, tabs, splits, folders and terminal text on launch. When off, Reopen Last Session brings them back.";

    "showHamburgerMenu", "Menu button", Window, FieldKind::Choice(Visibility::OPTIONS), false, NOT_MAC,
        "Show the menu button.";
    "showWindowControls", "Window controls", Window, FieldKind::Choice(WindowControls::OPTIONS), false, NOT_MAC,
        "Show window controls, optionally on the left.";
    "borderRadius", "Corner radius", Window, number(0.0, 32.0, 1.0, PX), false, NOT_MAC,
        "Window corner radius on Linux. On Windows 11, 0 makes corners square.";

    "defaultProfile", "Default profile", Profiles, FieldKind::ProfileName, false, ALL,
        "Profile used for new tabs.";
    "profiles", "Profiles", Profiles, FieldKind::Profiles, false, ALL,
        "Named profiles. Each overrides any terminal option, such as shell or colors.";

    "disableAutoUpdates", "Disable automatic updates", Updates, FieldKind::Bool, false, ALL,
        "Stop downloading updates in the background.";
}

/// Profile fields other than `config`.
pub const PROFILE_NAME: Field = Field {
    key: "name",
    label: "Name",
    description: "Shown in the new tab menu.",
    category: Category::Profiles,
    kind: text("Profile name"),
    profile: false,
    platforms: ALL,
};

pub const PROFILE_ICON: Field = Field {
    key: "icon",
    label: "Icon",
    description: "A preset name or any Nerd Font glyph. Guessed from the shell when empty.",
    category: Category::Profiles,
    kind: FieldKind::Text {
        placeholder: "Automatic",
        nullable: true,
    },
    profile: false,
    platforms: ALL,
};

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

    use serde_json::{Value, json};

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
