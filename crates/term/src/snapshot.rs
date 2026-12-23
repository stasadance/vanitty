//! Saves a terminal's screen as text with color escapes, and shows it again
//! above the next shell, with a dated line in between.

use std::fmt::Write as _;

use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::Dimensions as _;
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::cell::{Cell, Flags, Hyperlink};
use alacritty_terminal::term::{Term, TermMode};
use alacritty_terminal::vte::ansi::{Color, NamedColor};

use vanitty_host::session::Divider;

use crate::session::Session;
use crate::text::{SPACERS, is_continuation, push_cell, row_length};

/// Most rows saved; the oldest are left out.
const MAX_ROWS: i32 = 10_000;
/// The blank rows a divider is drawn over.
pub const DIVIDER_ROWS: u32 = 2;
/// Marks the first cell of a divider's rows, so the divider moves with them.
const DIVIDER_URI: &str = "vanitty-divider:";

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Snapshot {
    pub screen: String,
    pub dividers: Vec<Divider>,
}

/// The time of the divider that starts at `cell`, if one does.
pub fn divider_time(cell: &Cell) -> Option<u64> {
    let link = cell.hyperlink()?;
    link.uri().strip_prefix(DIVIDER_URI)?.parse().ok()
}

impl Session {
    /// Screen and scrollback, without what full-screen programs drew.
    pub fn snapshot(&self) -> Snapshot {
        let mut term = self.term().lock();
        if !term.mode().contains(TermMode::ALT_SCREEN) {
            return snapshot(&term);
        }
        // Switching screens clears the alternate one, so put it back after.
        let alternate = term.grid().clone();
        let selection = term.selection.take();
        term.swap_alt();
        let result = snapshot(&term);
        term.swap_alt();
        *term.grid_mut() = alternate;
        term.selection = selection;
        result
    }

    /// Shows a saved screen, then a divider dated `now`. Call it before the
    /// shell starts.
    pub fn restore(&self, saved: &Snapshot, now: u64) {
        self.feed(saved.screen.as_bytes());
        {
            let mut term = self.term().lock();
            for divider in &saved.dividers {
                add_divider(&mut term, *divider);
            }
        }
        // Colors the saved text left on would run into the shell's.
        self.feed("\x1b[0m\r\n".as_bytes());
        self.feed("\r\n".repeat(DIVIDER_ROWS as usize).as_bytes());
        add_divider(
            &mut self.term().lock(),
            Divider {
                rows: DIVIDER_ROWS,
                at: now,
            },
        );
    }
}

fn add_divider<T: EventListener>(term: &mut Term<T>, divider: Divider) {
    let mut line = term.grid().cursor.point.line;
    let mut above = 0;
    while above < divider.rows {
        if !is_continuation(term, line) {
            above += 1;
        }
        if line == term.topmost_line() {
            return;
        }
        line -= 1i32;
    }
    let mark = Hyperlink::new(Some(""), format!("{DIVIDER_URI}{}", divider.at));
    term.grid_mut()[line][Column(0)].set_hyperlink(Some(mark));
}

fn snapshot<T: EventListener>(term: &Term<T>) -> Snapshot {
    let cursor = term.grid().cursor.point.line;
    let mut last = term.bottommost_line();
    while last > cursor && row_length(term, last) == 0 {
        last -= 1i32;
    }
    let first = term.topmost_line().max(last - MAX_ROWS);
    let mut out = Snapshot::default();
    let mut style = Style::default();
    for line in (first.0..=last.0).map(Line) {
        if line > first && !is_continuation(term, line) {
            // A background left on would spill into the next rows.
            if style != Style::default() {
                out.screen.push_str("\x1b[0m");
                style = Style::default();
            }
            out.screen.push_str("\r\n");
            for divider in &mut out.dividers {
                divider.rows += 1;
            }
        }
        if let Some(at) = divider_time(&term.grid()[line][Column(0)]) {
            out.dividers.push(Divider { rows: 0, at });
        }
        let wraps = line < last && is_continuation(term, line + 1i32);
        let length = if wraps {
            term.columns()
        } else {
            row_length(term, line)
        };
        for column in (0..length).map(Column) {
            let cell = &term.grid()[Point::new(line, column)];
            if cell.flags.intersects(SPACERS) {
                continue;
            }
            let next = Style::of(cell);
            if next != style {
                next.write(&mut out.screen);
                style = next;
            }
            push_cell(cell, &mut out.screen);
        }
    }
    if style != Style::default() {
        out.screen.push_str("\x1b[0m");
    }
    out
}

/// A cell's look, as SGR sets it.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Style {
    fg: Color,
    bg: Color,
    flags: Flags,
}

impl Default for Style {
    fn default() -> Self {
        Self::of(&Cell::default())
    }
}

impl Style {
    fn of(cell: &Cell) -> Self {
        let layout = SPACERS | Flags::WIDE_CHAR | Flags::WRAPLINE;
        Self {
            fg: cell.fg,
            bg: cell.bg,
            flags: cell.flags - layout,
        }
    }

    /// Starts over from no styles, then sets these.
    fn write(self, out: &mut String) {
        const CODES: [(Flags, &str); 11] = [
            (Flags::BOLD, "1"),
            (Flags::DIM, "2"),
            (Flags::ITALIC, "3"),
            (Flags::UNDERLINE, "4"),
            (Flags::DOUBLE_UNDERLINE, "4:2"),
            (Flags::UNDERCURL, "4:3"),
            (Flags::DOTTED_UNDERLINE, "4:4"),
            (Flags::DASHED_UNDERLINE, "4:5"),
            (Flags::INVERSE, "7"),
            (Flags::HIDDEN, "8"),
            (Flags::STRIKEOUT, "9"),
        ];
        out.push_str("\x1b[0");
        for (flag, code) in CODES {
            if self.flags.contains(flag) {
                let _ = write!(out, ";{code}");
            }
        }
        write_color(self.fg, 30, out);
        write_color(self.bg, 40, out);
        out.push('m');
    }
}

/// `base` is 30 for text and 40 for backgrounds.
fn write_color(color: Color, base: usize, out: &mut String) {
    let _ = match color {
        Color::Named(name) => match name as usize {
            index @ 0..=7 => write!(out, ";{}", base + index),
            index @ 8..=15 => write!(out, ";{}", base + 60 + index - 8),
            dim if (NamedColor::DimBlack as usize..=NamedColor::DimWhite as usize)
                .contains(&dim) =>
            {
                write!(out, ";{}", base + dim - NamedColor::DimBlack as usize)
            }
            _ => Ok(()),
        },
        Color::Indexed(index) => write!(out, ";{};5;{index}", base + 8),
        Color::Spec(rgb) => write!(out, ";{};2;{};{};{}", base + 8, rgb.r, rgb.g, rgb.b),
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::{Size, TermOptions};
    use crate::text::tests::{print, terminal};
    use alacritty_terminal::vte::ansi::CursorShape;

    fn session(cols: u16) -> Session {
        let options = TermOptions {
            scrollback: 100,
            cursor_shape: CursorShape::Block,
            cursor_blink: false,
            images: true,
        };
        let size = Size {
            cols,
            rows: 6,
            cell_width: 8,
            cell_height: 16,
        };
        Session::new(options, size, |_| {})
    }

    #[test]
    fn colors_and_styles_round_trip() {
        let text = "plain \x1b[1;31mbold red\x1b[0m\n\x1b[4:3;38;5;200;48;2;1;2;3m漢字\x1b[0m x\n\x1b[91;7m  \x1b[0m";
        let term = terminal(20, 5, text);
        let saved = snapshot(&term);
        assert_eq!(
            saved.screen,
            "plain \x1b[0;1;31mbold red\x1b[0m\r\n\x1b[0;4:3;38;5;200;48;2;1;2;3m漢字\x1b[0m x\r\n\x1b[0;7;91m  \x1b[0m"
        );
        let mut again = terminal(20, 5, "");
        print(&mut again, &saved.screen.replace("\r\n", "\n"));
        assert_eq!(snapshot(&again), saved);
    }

    #[test]
    fn wrapped_lines_stay_one_line() {
        let term = terminal(4, 3, "abcdefgh\nend ");
        assert_eq!(snapshot(&term).screen, "abcdefgh\r\nend");
    }

    #[test]
    fn full_screen_programs_are_left_out() {
        let session = session(20);
        session.feed(b"shell\r\n$ \x1b[?1049h\x1b[Hvim");
        assert_eq!(session.snapshot().screen, "shell\r\n$");
        // And the program's screen is still there.
        let term = session.term().lock();
        assert!(term.mode().contains(TermMode::ALT_SCREEN));
        assert_eq!(term.grid()[Line(0)][Column(0)].c, 'v');
    }

    #[test]
    fn restoring_adds_a_divider_that_is_saved_again() {
        let first = session(20);
        first.restore(
            &Snapshot {
                screen: "one\r\ntwo".to_owned(),
                dividers: Vec::new(),
            },
            1000,
        );
        first.feed(b"$ ls\r\na line that is wrapped\r\n$ ");
        let saved = first.snapshot();
        assert_eq!(
            saved.screen,
            "one\r\ntwo\r\n\r\n\r\n$ ls\r\na line that is wrapped\r\n$"
        );
        assert_eq!(saved.dividers, [Divider { rows: 4, at: 1000 }]);

        // Narrower, so the same lines take more rows.
        let second = session(8);
        second.restore(&saved, 2000);
        assert_eq!(
            second.snapshot().dividers,
            [Divider { rows: 7, at: 1000 }, Divider { rows: 2, at: 2000 }]
        );
    }
}
