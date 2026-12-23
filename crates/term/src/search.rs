//! Finds text in the screen and scrollback.

use std::ops::RangeInclusive;

use alacritty_terminal::grid::Dimensions as _;
use alacritty_terminal::index::{Line, Point};
use alacritty_terminal::term::Term;
use regex::{Regex, RegexBuilder};

use crate::text::{LogicalLine, cells_in, line_end, line_start, push_cell};

/// Most matches counted; a one-letter search in a huge scrollback stops here.
pub const MAX_MATCHES: usize = 20_000;

/// The first and last cell of what was found.
pub type Match = RangeInclusive<Point>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SearchFlags {
    pub case_sensitive: bool,
    pub whole_word: bool,
    pub regex: bool,
}

/// A compiled search. Not alacritty's own, which doesn't know where lines
/// start and end.
#[derive(Debug, Clone)]
pub struct Search(Regex);

impl Search {
    /// `None` when there is nothing to look for or the regex isn't valid.
    pub fn new(text: &str, flags: SearchFlags) -> Option<Self> {
        if text.is_empty() {
            return None;
        }
        let compile = |pattern: &str| {
            RegexBuilder::new(pattern)
                .case_insensitive(!flags.case_sensitive)
                .build()
                .ok()
        };
        let pattern = if flags.regex {
            text.to_owned()
        } else {
            regex::escape(text)
        };
        // Compiled alone first, so a stray bracket can't reach the wrapping.
        let alone = compile(&pattern)?;
        if flags.whole_word {
            compile(&format!(r"\b(?:{pattern})\b")).map(Self)
        } else {
            Some(Self(alone))
        }
    }

    /// Every match, from the oldest line down.
    pub fn all<T>(&self, term: &Term<T>) -> Vec<Match> {
        self.between(term, term.topmost_line(), term.bottommost_line())
    }

    /// Matches touching the rows on screen.
    pub fn visible<T>(&self, term: &Term<T>) -> Vec<Match> {
        let top = Line(-i32::try_from(term.grid().display_offset()).unwrap_or(0));
        let bottom = top + term.screen_lines() - 1;
        let mut matches = self.between(term, line_start(term, top), bottom);
        matches.retain(|found| found.end().line >= top && found.start().line <= bottom);
        matches
    }

    /// Matches in the lines that start between two rows.
    fn between<T>(&self, term: &Term<T>, top: Line, bottom: Line) -> Vec<Match> {
        let mut matches = Vec::new();
        let mut text = String::new();
        let mut row = top;
        while row <= bottom && matches.len() < MAX_MATCHES {
            let last = line_end(term, row);
            text.clear();
            for row in row.0..=last.0 {
                for (_, cell) in cells_in(term, Line(row)) {
                    push_cell(cell, &mut text);
                }
            }
            // Blank cells at the end aren't part of the line.
            let mut found = self.0.find_iter(text.trim_end()).peekable();
            if found.peek().is_some() {
                // Where each cell is takes longer, so only for these lines.
                let line = LogicalLine::starting(term, row);
                let cells = found.filter_map(|found| line.cells(&found.range()));
                matches.extend(cells.map(|(start, end)| start..=end));
            }
            row = last + 1i32;
        }
        matches.truncate(MAX_MATCHES);
        matches
    }
}

#[cfg(test)]
mod tests {
    use alacritty_terminal::index::Column;

    use super::*;
    use crate::text::tests::terminal;

    fn count(text: &str, flags: SearchFlags) -> usize {
        let term = terminal(20, 3, "foo Foo\nfoobar (a+b)\nlast\nfoo");
        Search::new(text, flags).map_or(0, |search| search.all(&term).len())
    }

    #[test]
    fn flags() {
        let plain = SearchFlags::default();
        let case = SearchFlags {
            case_sensitive: true,
            ..plain
        };
        let word = SearchFlags {
            whole_word: true,
            ..plain
        };
        let regex = SearchFlags {
            regex: true,
            ..plain
        };
        assert_eq!(count("foo", plain), 4);
        assert_eq!(count("FOO", plain), 4);
        assert_eq!(count("foo", case), 3);
        assert_eq!(count("Foo", case), 1);
        assert_eq!(count("foo", word), 3);
        assert_eq!(count("(a+b)", plain), 1);
        assert_eq!(count("fo+|last", regex), 5);
        assert_eq!(count("^foo$", regex), 1);
        assert_eq!(count("(", regex), 0);
        assert_eq!(count(")(", regex), 0);
        assert_eq!(count("", plain), 0);
    }

    #[test]
    fn matches_cross_wrapped_rows() {
        let term = terminal(4, 4, "abcdefgh");
        let search = Search::new("def", SearchFlags::default()).unwrap();
        let found = search.visible(&term);
        assert_eq!(
            found,
            [Point::new(Line(0), Column(3))..=Point::new(Line(1), Column(1))]
        );
    }
}
