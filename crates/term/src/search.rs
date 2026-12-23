//! Finds text in the screen and scrollback.

use alacritty_terminal::grid::Dimensions as _;
use alacritty_terminal::index::{Column, Direction, Line, Point};
use alacritty_terminal::term::Term;
use alacritty_terminal::term::search::{Match, RegexIter, RegexSearch};

use crate::text::is_continuation;

/// Most matches counted; a one-letter search in a huge scrollback stops here.
pub const MAX_MATCHES: usize = 20_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SearchFlags {
    pub case_sensitive: bool,
    pub whole_word: bool,
    pub regex: bool,
}

/// A compiled search.
#[derive(Clone)]
pub struct Search(RegexSearch);

impl Search {
    /// `None` when there is nothing to look for or the regex isn't valid.
    pub fn new(text: &str, flags: SearchFlags) -> Option<Self> {
        if text.is_empty() {
            return None;
        }
        let pattern = if flags.regex {
            text.to_owned()
        } else {
            regex::escape(text)
        };
        // Checked alone, so a stray bracket can't reach the wrapping below.
        regex::Regex::new(&pattern).ok()?;
        let case = if flags.case_sensitive { "-i" } else { "i" };
        let pattern = if flags.whole_word {
            format!(r"(?{case}:(?-u:\b)(?:{pattern})(?-u:\b))")
        } else {
            format!("(?{case}:{pattern})")
        };
        RegexSearch::new(&pattern).ok().map(Self)
    }

    /// Every match, from the oldest line down.
    pub fn all<T>(&mut self, term: &Term<T>) -> Vec<Match> {
        self.between(term, term.topmost_line(), term.bottommost_line())
    }

    /// Matches touching the rows on screen.
    pub fn visible<T>(&mut self, term: &Term<T>) -> Vec<Match> {
        let top = Line(-i32::try_from(term.grid().display_offset()).unwrap_or(0));
        let bottom = top + term.screen_lines() - 1;
        let mut first = top;
        // Bounded, as one line can fill the whole scrollback.
        while is_continuation(term, first) && (top - first).0 < 64 {
            first -= 1i32;
        }
        let mut matches = self.between(term, first, bottom);
        matches.retain(|found| found.end().line >= top);
        matches
    }

    fn between<T>(&mut self, term: &Term<T>, top: Line, bottom: Line) -> Vec<Match> {
        let start = Point::new(top, Column(0));
        let end = Point::new(bottom, term.last_column());
        RegexIter::new(start, end, Direction::Right, term, &mut self.0)
            .filter(|found| found.start() <= found.end())
            .take(MAX_MATCHES)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::tests::terminal;

    fn count(text: &str, flags: SearchFlags) -> usize {
        let term = terminal(20, 3, "foo Foo\nfoobar (a+b)\nlast\nfoo");
        Search::new(text, flags).map_or(0, |mut search| search.all(&term).len())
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
        assert_eq!(count("(", regex), 0);
        assert_eq!(count(")(", regex), 0);
        assert_eq!(count("", plain), 0);
    }

    #[test]
    fn matches_cross_wrapped_rows() {
        let term = terminal(4, 4, "abcdefgh");
        let mut search = Search::new("def", SearchFlags::default()).unwrap();
        let found = search.visible(&term);
        assert_eq!(
            found,
            [Point::new(Line(0), Column(3))..=Point::new(Line(1), Column(1))]
        );
    }
}
