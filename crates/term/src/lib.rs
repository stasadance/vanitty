//! Terminal core: an `alacritty_terminal` grid fed by a PTY, with no UI dependency.

pub mod image;
mod keys;
pub mod links;
mod mouse;
mod reader;
mod search;
mod session;
mod snapshot;
pub mod text;

pub use alacritty_terminal;
pub use keys::{Key, Modifiers, encode_key};
pub use mouse::{MouseAction, MouseButton, encode_mouse};
pub use search::{Found, Goal, MAX_MATCHES, Search, SearchFlags, Searcher};
pub use session::{Event, Listener, Session, Size, SpawnOptions, TermOptions};
pub use snapshot::{DIVIDER_ROWS, Snapshot, divider_time};
