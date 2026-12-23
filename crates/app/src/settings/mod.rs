//! The settings window, made from the field registry in `vanitty-config`.

mod binding;
mod confirm;
mod controls;
mod fonts;
mod gallery;
mod header;
mod keybinding_row;
mod keybindings;
mod layouts;
mod migration;
mod overrides;
mod page;
mod palette;
mod preview;
mod profile_badge;
mod profile_card;
mod profiles;
mod row;
mod search;
mod search_field;
mod shortcut;
mod sidebar;
#[cfg(test)]
mod tests;
mod theme;
mod ui;
mod window;

pub use self::migration::import_hyper;
pub use self::window::{close, is_active, open, open_keybindings, open_themes};
