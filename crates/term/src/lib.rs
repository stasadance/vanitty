//! Terminal core: an `alacritty_terminal` grid fed by a PTY, with no UI dependency.

mod keys;
mod session;

pub use alacritty_terminal;
pub use keys::{Key, Modifiers, encode_key};
pub use session::{Event, Session, Size, SpawnOptions};
