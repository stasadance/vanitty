//! What `vanitty --about` prints and the About tab shows: the icon, version, links and the theme's
//! colors.

use std::fmt::Write as _;
use std::io::{self, IsTerminal as _};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;

const ICON: &[u8] = include_bytes!("../../../packaging/icons/icon.png");
/// The icon's size, in cells. It's as tall as the text next to it.
const ICON_WIDTH: usize = 18;
const ICON_HEIGHT: usize = 9;
/// How far from the left edge everything starts.
const MARGIN: usize = 2;
/// Where the text next to the icon starts.
const BESIDE_ICON: usize = MARGIN + ICON_WIDTH + 3;
/// The widest line of the text.
const TEXT_WIDTH: usize = 29;
/// The width of the names in front of the text.
const NAME_WIDTH: usize = 10;

/// What the terminal it prints to can show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Looks {
    has_color: bool,
    has_icon: bool,
}

impl Looks {
    fn detect() -> Self {
        let has_color = io::stdout().is_terminal()
            && std::env::var_os("NO_COLOR").is_none_or(|value| value.is_empty())
            && reads_codes();
        let width = terminal_size::terminal_size().map_or(0, |(width, _)| usize::from(width.0));
        // Windows' own console sits in between there and moves the picture.
        let is_vanitty = !cfg!(windows)
            && std::env::var_os("TERM_PROGRAM").is_some_and(|name| name == "Vanitty");
        Self {
            has_color,
            has_icon: has_color && is_vanitty && fits_icon(width),
        }
    }
}

/// Whether the terminal reads escape codes. Windows' console has to be told to.
#[cfg(windows)]
fn reads_codes() -> bool {
    use windows_sys::Win32::System::Console::{
        ENABLE_VIRTUAL_TERMINAL_PROCESSING, GetConsoleMode, GetStdHandle, STD_OUTPUT_HANDLE,
        SetConsoleMode,
    };

    let mut mode = 0;
    // SAFETY: plain Win32 calls; `mode` outlives the one that writes to it.
    unsafe {
        let console = GetStdHandle(STD_OUTPUT_HANDLE);
        GetConsoleMode(console, &raw mut mode) != 0
            && SetConsoleMode(console, mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING) != 0
    }
}

#[cfg(not(windows))]
fn reads_codes() -> bool {
    true
}

fn fits_icon(width: usize) -> bool {
    width > BESIDE_ICON + TEXT_WIDTH
}

/// The text for the terminal this runs in.
pub(crate) fn text() -> String {
    render(Looks::detect())
}

/// The text for a terminal of our own, `width` cells wide. It goes to the
/// terminal without a program in between, so its lines end like theirs do.
pub fn tab_text(width: usize, shows_images: bool) -> String {
    let looks = Looks {
        has_color: true,
        has_icon: shows_images && fits_icon(width),
    };
    render(looks).replace('\n', "\r\n")
}

fn render(looks: Looks) -> String {
    let link = |text: &str, url: &str| {
        if looks.has_color {
            format!("\x1b]8;;{url}\x1b\\\x1b[96m{text}\x1b[39m\x1b]8;;\x1b\\")
        } else {
            url.to_owned()
        }
    };
    let mut lines: Vec<String> = [
        ("Vanitty", env!("CARGO_PKG_VERSION").to_owned()),
        ("System", system()),
        ("Website", link("vanitty.dev", "https://vanitty.dev")),
        (
            "GitHub",
            link(
                "stasadance/vanitty",
                "https://github.com/stasadance/vanitty",
            ),
        ),
        (
            "Changes",
            link(
                "Release notes",
                "https://github.com/stasadance/vanitty/releases",
            ),
        ),
        ("License", "MIT".to_owned()),
    ]
    .into_iter()
    .map(|(name, value)| {
        let name = format!("{name:<NAME_WIDTH$}");
        if looks.has_color {
            format!("\x1b[1;95m{name}\x1b[0m{value}")
        } else {
            name + &value
        }
    })
    .collect();
    if looks.has_color {
        lines.push(String::new());
        for first in [40, 100] {
            let swatches = (first..first + 8).fold(String::new(), |mut all, color| {
                let _ = write!(all, "\x1b[{color}m   ");
                all
            });
            lines.push(swatches + "\x1b[0m");
        }
    }

    let mut out = String::from("\n");
    if looks.has_icon {
        // Makes room first, so the screen can't scroll between the icon and
        // the text. Then goes back up, and returns there after the icon.
        let _ = write!(
            out,
            "{}\x1b[{ICON_HEIGHT}A\x1b7\x1b[{MARGIN}C\x1b]1337;File=inline=1;width={ICON_WIDTH};height={ICON_HEIGHT}:{}\x07\x1b8",
            "\n".repeat(ICON_HEIGHT),
            BASE64.encode(ICON),
        );
        for line in lines {
            let _ = writeln!(out, "\x1b[{BESIDE_ICON}C{line}");
        }
    } else {
        for line in lines {
            let _ = writeln!(out, "{:MARGIN$}{line}", "");
        }
    }
    out.push('\n');
    out
}

/// This computer's system and processor, such as "macOS arm64".
fn system() -> String {
    let os = match std::env::consts::OS {
        "macos" => "macOS",
        "windows" => "Windows",
        "linux" => "Linux",
        other => other,
    };
    let processor = match std::env::consts::ARCH {
        "aarch64" => "arm64",
        "x86_64" => "x64",
        other => other,
    };
    format!("{os} {processor}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_plain_without_color() {
        let text = render(Looks {
            has_color: false,
            has_icon: false,
        });
        assert!(!text.contains('\x1b'));
        assert!(text.contains(concat!("  Vanitty   ", env!("CARGO_PKG_VERSION"), "\n")));
        assert!(text.contains("  Website   https://vanitty.dev\n"));
    }

    #[test]
    fn shows_the_icon_only_where_it_can() {
        let shows_icon = |has_icon| {
            let looks = Looks {
                has_color: true,
                has_icon,
            };
            render(looks).contains("\x1b]1337;File=")
        };
        assert!(shows_icon(true));
        assert!(!shows_icon(false));
    }
}
