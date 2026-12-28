//! Vanitty's links to the host system, free of any UI toolkit: the saved
//! session and layouts, the `vanitty` command and its single instance, how
//! shells start, updates, and opening links, paths and `ssh://` URLs safely.
//!
//! Nothing here works out where Vanitty's config folder is: functions that
//! keep files take it as a `config_dir` argument.

pub mod about;
pub mod cli;
#[cfg(any(target_os = "macos", all(test, unix)))]
mod elevate;
mod fsutil;
pub mod history;
pub mod host;
pub mod layouts;
pub mod session;
pub mod shell;
pub mod shells;
pub mod ssh;
pub mod updater;
#[cfg(any(windows, test))]
mod user_path;
