//! Finds text in the screen and scrollback.

use std::ops::RangeInclusive;
use std::sync::Arc;

use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::Dimensions as _;
use alacritty_terminal::index::{Column, Line, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::Term;
use regex::{Regex, RegexBuilder};

use crate::session::Shared;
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

    /// Matches touching the rows on screen.
    pub fn visible<T>(&self, term: &Term<T>) -> Vec<Match> {
        let top = Line(-i32::try_from(term.grid().display_offset()).unwrap_or(0));
        let bottom = top + term.screen_lines() - 1;
        let mut matches = Vec::new();
        self.between(term, line_start(term, top), bottom, &mut matches);
        matches.retain(|found| found.end().line >= top && found.start().line <= bottom);
        matches
    }

    /// Adds the matches in the lines that start between two rows, and returns
    /// the row after them.
    fn between<T>(
        &self,
        term: &Term<T>,
        top: Line,
        bottom: Line,
        matches: &mut Vec<Match>,
    ) -> Line {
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
        row
    }
}

/// What to do with the matches. The current one is the terminal's selection,
/// which moves along when output scrolls it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Goal {
    /// Only count them.
    Count,
    /// Go to the current one if it still matches, else the next.
    Nearest,
    Next,
    Previous,
}

/// How many matches there are, and which is the current one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Found {
    pub count: usize,
    pub current: Option<usize>,
}

/// Searches a whole terminal, a few rows at a time so others get to use it
/// in between.
pub struct Searcher(Arc<Shared>);

/// Rows searched before others get a turn.
const SLICE: i32 = 1000;

impl Searcher {
    pub(crate) fn new(shared: Arc<Shared>) -> Self {
        Self(shared)
    }

    /// Finds every match and moves to one as `goal` says. `None` when
    /// `is_wanted` turns false first. The program's output waits meanwhile.
    pub fn run(
        &self,
        search: &Search,
        goal: Goal,
        mut is_wanted: impl FnMut() -> bool,
    ) -> Option<Found> {
        let _paused = self.0.output.lock();
        let mut matches = Vec::new();
        // Where to go on, and the revision that is a row of.
        let mut next: Option<(Line, u64)> = None;
        while is_wanted() {
            let mut term = self.0.term.lock();
            let revision = self.0.revision();
            let row = match next {
                Some((row, seen)) if seen == revision => row,
                _ => {
                    matches.clear();
                    term.topmost_line()
                }
            };
            let bottom = term.bottommost_line();
            let row = search.between(&term, row, bottom.min(row + SLICE), &mut matches);
            if row > bottom || matches.len() >= MAX_MATCHES {
                return Some(reach(goal, &matches, &mut term));
            }
            next = Some((row, revision));
        }
        None
    }
}

/// Selects the match `goal` asks for and scrolls to it.
fn reach<T: EventListener>(goal: Goal, matches: &[Match], term: &mut Term<T>) -> Found {
    let selected = term.selection.as_ref().and_then(|s| s.to_range(term));
    let selected = selected.map(|range| range.start);
    let mut current = matches
        .iter()
        .position(|found| Some(*found.start()) == selected);
    if goal != Goal::Count {
        let top = Line(-i32::try_from(term.grid().display_offset()).unwrap_or(0));
        let row = match goal {
            Goal::Previous => top + term.screen_lines() - 1,
            _ => top,
        };
        let mut from = selected.unwrap_or(Point::new(row, Column(0)));
        if goal == Goal::Next && current.is_some() {
            from.column += 1;
        }
        current = step(matches, from, goal == Goal::Previous);
        term.selection = None;
        if let Some(index) = current {
            let (start, end) = (*matches[index].start(), *matches[index].end());
            let mut selection = Selection::new(SelectionType::Simple, start, Side::Left);
            selection.update(end, Side::Right);
            term.selection = Some(selection);
            term.scroll_to_point(start);
        }
    }
    Found {
        count: matches.len(),
        current,
    }
}

/// The match to go to from `from`, around the ends. Going forward it is the
/// first one at or after it, going back the last one before it.
fn step(matches: &[Match], from: Point, is_backwards: bool) -> Option<usize> {
    let after = matches.partition_point(|found| *found.start() < from);
    match (matches.len(), is_backwards) {
        (0, _) => None,
        (count, true) => Some(after.checked_sub(1).unwrap_or(count - 1)),
        (count, false) => Some(if after == count { 0 } else { after }),
    }
}

#[cfg(test)]
mod tests {
    use alacritty_terminal::vte::ansi::CursorShape;

    use super::*;
    use crate::session::{Session, Size, TermOptions};
    use crate::text::tests::terminal;

    fn all<T>(search: &Search, term: &Term<T>) -> Vec<Match> {
        let mut matches = Vec::new();
        search.between(
            term,
            term.topmost_line(),
            term.bottommost_line(),
            &mut matches,
        );
        matches
    }

    fn count(text: &str, flags: SearchFlags) -> usize {
        let term = terminal(20, 3, "foo Foo\nfoobar (a+b)\nlast\nfoo");
        Search::new(text, flags).map_or(0, |search| all(&search, &term).len())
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

    #[test]
    fn steps_wrap_around() {
        let at = |line| Point::new(Line(line), Column(3));
        let matches: Vec<Match> = [-5, 0, 2].map(|line| at(line)..=at(line)).into();
        assert_eq!(step(&matches, at(0), false), Some(1));
        assert_eq!(step(&matches, at(1), false), Some(2));
        assert_eq!(step(&matches, at(3), false), Some(0));
        assert_eq!(step(&matches, at(0), true), Some(0));
        assert_eq!(step(&matches, at(-5), true), Some(2));
        assert_eq!(step(&[], at(0), true), None);
    }

    #[test]
    fn whole_terminals_are_searched_in_slices() {
        let options = TermOptions {
            scrollback: 10_000,
            cursor_shape: CursorShape::Block,
            cursor_blink: false,
            images: false,
        };
        let size = Size {
            cols: 20,
            rows: 5,
            cell_width: 8,
            cell_height: 16,
        };
        let session = Session::new(options, size, |_| {});
        session.feed("foo\r\nbar\r\n".repeat(2000).as_bytes());
        let search = Search::new("foo", SearchFlags::default()).unwrap();
        let searcher = session.searcher();
        let found = |count, current| Some(Found { count, current });
        let run = |goal| searcher.run(&search, goal, || true);
        assert_eq!(run(Goal::Count), found(2000, None));
        // The screen shows the last two, with the prompt's row below.
        assert_eq!(run(Goal::Nearest), found(2000, Some(1998)));
        assert_eq!(run(Goal::Nearest), found(2000, Some(1998)));
        assert_eq!(run(Goal::Next), found(2000, Some(1999)));
        assert_eq!(run(Goal::Next), found(2000, Some(0)));
        assert_eq!(session.term().lock().grid().display_offset(), 3996);
        assert_eq!(run(Goal::Previous), found(2000, Some(1999)));
        assert_eq!(run(Goal::Count), found(2000, Some(1999)));

        // It stops when asked, and the view can use the terminal meanwhile.
        let mut slices = 0;
        let stopped = searcher.run(&search, Goal::Count, || {
            drop(session.term().lock());
            slices += 1;
            slices < 3
        });
        assert_eq!((stopped, slices), (None, 3));

        // Lines that move under it make it start over.
        let mut slices = 0;
        let moved = searcher.run(&search, Goal::Count, || {
            slices += 1;
            if slices == 3 {
                session.feed(b"foo\r\n");
            }
            true
        });
        assert_eq!(moved.unwrap().count, 2001);
    }
}
