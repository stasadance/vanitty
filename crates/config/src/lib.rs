//! Vanitty's settings: typed values and defaults, settings.json and
//! keybindings.json storage, themes, a field registry for the settings GUI,
//! and importing Hyper configs. No UI code lives here.

pub mod color;
pub mod families;
pub mod files;
pub mod hyper;
mod hyper_js;
pub mod jsonc;
pub mod keyedit;
pub mod keymap;
pub mod palette;
pub mod profile_icon;
pub mod profiles;
pub mod registry;
pub mod scope;
pub mod settings;
pub mod storage;
pub mod term;
pub mod theme;
pub mod types;
pub mod value;

pub use color::Color;
pub use families::{first_family_installed, font_families, installed_families, join_font_families};
pub use hyper::{HyperFile, HyperKind, Imported, find_hyper_config, import_hyper};
pub use keyedit::{KeyEditor, key_caps};
pub use keymap::{Action, Command, Keymap, Modifiers, Platform, UserBinding};
pub use palette::Palette;
pub use profile_icon::profile_icon;
pub use registry::{Category, FIELDS, Field, FieldKind, NumberStyle};
pub use scope::{Origin, Scope, ScopeView};
pub use settings::{Profile, Resolved, SYSTEM_SHELL, SetError, Settings};
pub use storage::{ConfigDir, Loaded, config_dir};
pub use term::{TermConfig, TermOverlay};
pub use theme::{Theme, ThemeKind, ThemeSet};
pub use types::{
    Bell, Choice, ChoiceOption, ChoiceValue, CursorShape, FontWeight, LinkModifier,
    MacOptionSelectionMode, ModifierKeys, Padding, Visibility, WindowControls,
};
