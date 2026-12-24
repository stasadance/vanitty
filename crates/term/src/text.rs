//! Reads text out of the grid.

use std::ops::Range;

use alacritty_terminal::grid::Dimensions as _;
use alacritty_terminal::index::{Column, Line, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::Term;
use alacritty_terminal::term::cell::{Cell, Flags};

use crate::image::is_placeholder;

/// Most rows looked at to find where a wrapped line starts.
const MAX_WRAPPED: i32 = 64;

/// The second half of a wide character, or the gap before one that wrapped.
pub const SPACERS: Flags = Flags::WIDE_CHAR_SPACER.union(Flags::LEADING_WIDE_CHAR_SPACER);

/// Adds what a cell shows: its character and any combining marks.
pub fn push_cell(cell: &Cell, text: &mut String) {
    let c = cell.c;
    text.push(if is_placeholder(c) || c == '\t' || c == '\0' {
        ' '
    } else {
        c
    });
    text.extend(cell.zerowidth().into_iter().flatten());
}

/// The first row on screen.
pub fn first_visible<T>(term: &Term<T>) -> Line {
    Line(-i32::try_from(term.grid().display_offset()).unwrap_or(0))
}

/// Whether row `line` goes on from the row above it.
pub fn is_continuation<T>(term: &Term<T>, line: Line) -> bool {
    line > term.topmost_line()
        && term.grid()[line - 1i32][term.last_column()]
            .flags
            .contains(Flags::WRAPLINE)
}

/// The first row of the line that row `line` is part of.
pub fn line_start<T>(term: &Term<T>, line: Line) -> Line {
    let mut first = line;
    while is_continuation(term, first) && (line - first).0 < MAX_WRAPPED {
        first -= 1i32;
    }
    first
}

/// The last row of the line whose first row is `first`.
pub fn line_end<T>(term: &Term<T>, first: Line) -> Line {
    let mut last = first;
    while last < term.bottommost_line()
        && (last - first).0 < 2 * MAX_WRAPPED
        && is_continuation(term, last + 1i32)
    {
        last += 1i32;
    }
    last
}

/// A row's cells, without the second halves of wide characters.
pub fn cells_in<T>(term: &Term<T>, line: Line) -> impl Iterator<Item = (Column, &Cell)> {
    term.grid()[line][..]
        .iter()
        .enumerate()
        .map(|(column, cell)| (Column(column), cell))
        .filter(|(_, cell)| !cell.flags.intersects(SPACERS))
}

/// A line as the program printed it, however many rows it wraps over.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LogicalLine {
    pub text: String,
    /// Where each cell's text starts, in bytes, and the cell's place.
    cells: Vec<(usize, Point)>,
}

impl LogicalLine {
    /// The line through `point`.
    pub fn at<T>(term: &Term<T>, point: Point) -> Self {
        Self::starting(term, line_start(term, point.line))
    }

    /// The line whose first row is `first`.
    pub fn starting<T>(term: &Term<T>, first: Line) -> Self {
        let mut line = Self::default();
        for row in first.0..=line_end(term, first).0 {
            for (column, cell) in cells_in(term, Line(row)) {
                line.cells
                    .push((line.text.len(), Point::new(Line(row), column)));
                push_cell(cell, &mut line.text);
            }
        }
        line
    }

    /// The byte offset of the character drawn at `point`, also when it is
    /// the second half of a wide one.
    pub fn offset(&self, point: Point) -> Option<usize> {
        let index = self.cells.partition_point(|(_, p)| *p <= point);
        Some(self.cells.get(index.checked_sub(1)?)?.0)
    }

    /// The first and last cell of a non-empty byte range.
    pub fn cells(&self, range: &Range<usize>) -> Option<(Point, Point)> {
        let cell_of = |byte: usize| {
            let index = self.cells.partition_point(|(start, _)| *start <= byte);
            Some(self.cells.get(index.checked_sub(1)?)?.1)
        };
        Some((cell_of(range.start)?, cell_of(range.end.checked_sub(1)?)?))
    }
}

/// The selected text, ready for the clipboard. `None` when it is empty.
pub fn selection_text<T>(term: &Term<T>) -> Option<String> {
    let mut text = term.selection_to_string()?;
    text.retain(|c| !is_placeholder(c));
    if matches!(&term.selection, Some(s) if s.ty == SelectionType::Lines) {
        // Pasting a line into a shell shouldn't run it.
        text.truncate(text.trim_end_matches('\n').len());
    }
    (!text.is_empty()).then_some(text)
}

/// Selects the whole buffer, down to the last row in use.
pub fn select_all<T>(term: &mut Term<T>) {
    let mut bottom = term.bottommost_line();
    let cursor = term.grid().cursor.point.line;
    while bottom > cursor && row_length(term, bottom) == 0 {
        bottom -= 1i32;
    }
    let start = Point::new(term.topmost_line(), Column(0));
    let mut selection = Selection::new(SelectionType::Simple, start, Side::Left);
    selection.update(Point::new(bottom, term.last_column()), Side::Right);
    term.selection = Some(selection);
}

/// How many of a row's cells are in use, not counting blank ones at its end.
pub fn row_length<T>(term: &Term<T>, line: Line) -> usize {
    let row = &term.grid()[line];
    let blank = Cell::default();
    (0..term.columns())
        .rev()
        .find(|column| {
            let cell = &row[Column(*column)];
            let shown = Flags::INVERSE | Flags::ALL_UNDERLINES | Flags::STRIKEOUT;
            !(cell.c == ' ' || cell.c == '\0' || is_placeholder(cell.c))
                || cell.bg != blank.bg
                || cell.flags.intersects(shown)
        })
        .map_or(0, |column| column + 1)
}

#[cfg(test)]
pub(crate) mod tests {
    use alacritty_terminal::event::VoidListener;
    use alacritty_terminal::term::Config;
    use alacritty_terminal::vte::ansi::Processor;

    use super::*;
    use crate::session::Size;

    /// A terminal of `cols` by `rows` that has printed `text`.
    pub fn terminal(cols: u16, rows: u16, text: &str) -> Term<VoidListener> {
        let size = Size {
            cols,
            rows,
            cell_width: 8,
            cell_height: 16,
        };
        let mut term = Term::new(Config::default(), &size, VoidListener);
        print(&mut term, text);
        term
    }

    pub fn print(term: &mut Term<VoidListener>, text: &str) {
        let mut parser: Processor = Processor::new();
        parser.advance(term, text.replace('\n', "\r\n").as_bytes());
    }

    fn at(line: i32, column: usize) -> Point {
        Point::new(Line(line), Column(column))
    }

    fn select(term: &mut Term<VoidListener>, ty: SelectionType, from: Point, to: Point) {
        let mut selection = Selection::new(ty, from, Side::Left);
        selection.update(to, Side::Right);
        term.selection = Some(selection);
    }

    #[test]
    fn logical_lines_join_rows_and_map_back() {
        let term = terminal(5, 4, "x\nab漢cdef\ny");
        let line = LogicalLine::at(&term, at(2, 0));
        assert_eq!(line.text, "ab漢cdef  ");
        assert_eq!(line.cells(&(2..5)), Some((at(1, 2), at(1, 2))));
        assert_eq!(line.cells(&(5..8)), Some((at(1, 4), at(2, 1))));
        // The second half of the wide character belongs to it.
        assert_eq!(line.offset(at(1, 3)), Some(2));
        assert_eq!(line.cells(&(3..3)), Some((at(1, 2), at(1, 2))));
        assert_eq!(line.cells(&(0..0)), None);
    }

    #[test]
    fn selections_become_text() {
        let mut term = terminal(8, 4, "one two \nthree\nabcdefghij");
        select(&mut term, SelectionType::Simple, at(0, 4), at(1, 2));
        assert_eq!(selection_text(&term).as_deref(), Some("two\nthr"));
        // A wrapped line comes out whole, without its line break.
        select(&mut term, SelectionType::Lines, at(3, 1), at(3, 1));
        assert_eq!(selection_text(&term).as_deref(), Some("abcdefghij"));
        select(&mut term, SelectionType::Block, at(0, 1), at(1, 2));
        assert_eq!(selection_text(&term).as_deref(), Some("ne\nhr"));
        select(&mut term, SelectionType::Semantic, at(0, 5), at(0, 5));
        assert_eq!(selection_text(&term).as_deref(), Some("two"));
        term.selection = None;
        assert_eq!(selection_text(&term), None);
    }

    #[test]
    fn selecting_all_includes_scrollback() {
        let mut term = terminal(8, 2, "1\n2\n3\n4");
        select_all(&mut term);
        assert_eq!(selection_text(&term).as_deref(), Some("1\n2\n3\n4"));
    }
}
