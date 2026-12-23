//! What to draw, copied out of the grid while it is locked, so painting
//! doesn't hold up the program's output.

use std::ops::Range;

use gpui::Hsla;
use vanitty_term::alacritty_terminal::event::EventListener;
use vanitty_term::alacritty_terminal::grid::Dimensions as _;
use vanitty_term::alacritty_terminal::index::{Column, Line, Point};
use vanitty_term::alacritty_terminal::selection::SelectionRange;
use vanitty_term::alacritty_terminal::term::Term;
use vanitty_term::alacritty_terminal::term::cell::{Cell, Flags};
use vanitty_term::alacritty_terminal::term::color::Colors;
use vanitty_term::alacritty_terminal::vte::ansi::{Color, CursorShape, NamedColor};
use vanitty_term::image::{ImageCell, image_cell, is_placeholder};
use vanitty_term::text::{SPACERS, first_visible};
use vanitty_term::{Search, divider_time};

use crate::colors::{Palette, dim};

/// A row's characters and faces, packed so rows can be compared and hashed
/// fast. Of the colors only where they change matters to the shapes.
pub type RowKey = Vec<u32>;

const BOLD: u32 = 1 << 21;
const ITALIC: u32 = 1 << 22;
const WIDE: u32 = 1 << 23;
/// The text color changes here, so the font may not join it to what's before.
const BREAK: u32 = 1 << 25;
/// A combining character that belongs to the cell before it.
const MARK: u32 = 1 << 24;

/// One entry of a [`RowKey`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Packed(pub u32);

impl Packed {
    pub fn char(self) -> char {
        char::from_u32(self.0 & 0x1f_ffff).unwrap_or(' ')
    }
    pub fn bold(self) -> bool {
        self.0 & BOLD != 0
    }
    pub fn italic(self) -> bool {
        self.0 & ITALIC != 0
    }
    pub fn is_mark(self) -> bool {
        self.0 & MARK != 0
    }
    pub fn is_break(self) -> bool {
        self.0 & BREAK != 0
    }
    pub fn cells(self) -> usize {
        if self.0 & WIDE == 0 { 1 } else { 2 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decoration {
    Underline,
    DoubleUnderline,
    Undercurl,
    Dotted,
    Dashed,
    Strikeout,
}

/// Neighbouring cells of a row drawn alike.
#[derive(Debug, Clone, PartialEq)]
pub struct Span<T> {
    pub columns: Range<usize>,
    pub value: T,
}

/// Adds a cell, joining it to the last span when alike.
fn extend<T: PartialEq>(spans: &mut Vec<Span<T>>, columns: Range<usize>, value: T) {
    match spans.last_mut() {
        Some(last) if last.columns.end == columns.start && last.value == value => {
            last.columns.end = columns.end;
        }
        _ => spans.push(Span { columns, value }),
    }
}

#[derive(Debug, Default)]
pub struct Row {
    pub key: RowKey,
    /// The text color of each column.
    colors: Vec<Hsla>,
    pub backgrounds: Vec<Span<Hsla>>,
    pub decorations: Vec<Span<(Decoration, Hsla)>>,
    pub selected: Option<Range<usize>>,
    /// What the search found, and whether it's the current match.
    pub matches: Vec<Span<bool>>,
    /// Runs of an image's cells, by the first one.
    pub images: Vec<Span<ImageCell>>,
    /// The time shown on a divider that starts here.
    pub divider: Option<u64>,
}

impl Row {
    /// The text color of `column`; nothing shows past the row's end.
    pub fn color(&self, column: usize) -> Hsla {
        self.colors.get(column).copied().unwrap_or_default()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Cursor {
    pub column: usize,
    pub row: usize,
    pub cells: usize,
    pub shape: CursorShape,
    pub blinking: bool,
    pub color: Hsla,
}

#[derive(Debug)]
pub struct Frame {
    pub rows: Vec<Row>,
    /// `None` when hidden or scrolled out of view.
    pub cursor: Option<Cursor>,
    pub background: Hsla,
    /// The terminal's row the first one is.
    pub top: Line,
    /// Rows scrolled up from the bottom.
    pub offset: usize,
    pub history: usize,
}

/// Resolves cell colors, keeping the last ones: runs of cells share them.
struct CellColors<'a> {
    palette: &'a Palette,
    overrides: &'a Colors,
    last: Option<(Color, Color, Flags, Hsla, Option<Hsla>)>,
}

impl CellColors<'_> {
    /// Text color, and background when it isn't the default.
    fn of(&mut self, cell: &Cell) -> (Hsla, Option<Hsla>) {
        let looks = cell.flags & (Flags::BOLD | Flags::DIM | Flags::INVERSE | Flags::HIDDEN);
        if let Some((fg, bg, flags, text, background)) = self.last
            && (fg, bg, flags) == (cell.fg, cell.bg, looks)
        {
            return (text, background);
        }
        let mut text = self
            .palette
            .resolve(brighten(cell.fg, looks), self.overrides);
        let is_default = cell.bg == Color::Named(NamedColor::Background);
        let mut background = (!is_default).then(|| self.palette.resolve(cell.bg, self.overrides));
        if looks.contains(Flags::INVERSE) {
            let behind =
                background.unwrap_or_else(|| self.palette.resolve(cell.bg, self.overrides));
            background = Some(text);
            // Text cut out of a see-through background must stay readable.
            text = Hsla { a: 1., ..behind };
        }
        if looks.contains(Flags::DIM) {
            text = dim(text);
        }
        if looks.contains(Flags::HIDDEN) {
            text.a = 0.;
        }
        self.last = Some((cell.fg, cell.bg, looks, text, background));
        (text, background)
    }
}

/// Bold text in one of the eight basic colors uses its light variant.
fn brighten(color: Color, flags: Flags) -> Color {
    match color {
        _ if !flags.contains(Flags::BOLD) => color,
        Color::Named(name) if (name as usize) < 8 => Color::Named(name.to_bright()),
        Color::Indexed(index @ 0..=7) => Color::Indexed(index + 8),
        other => other,
    }
}

fn decoration(flags: Flags) -> Option<Decoration> {
    [
        (Flags::UNDERLINE, Decoration::Underline),
        (Flags::DOUBLE_UNDERLINE, Decoration::DoubleUnderline),
        (Flags::UNDERCURL, Decoration::Undercurl),
        (Flags::DOTTED_UNDERLINE, Decoration::Dotted),
        (Flags::DASHED_UNDERLINE, Decoration::Dashed),
    ]
    .into_iter()
    .find_map(|(flag, decoration)| flags.contains(flag).then_some(decoration))
}

/// The columns of `line` that `range` covers.
pub fn selected_columns(
    range: &SelectionRange,
    line: Line,
    columns: usize,
) -> Option<Range<usize>> {
    if line < range.start.line || line > range.end.line {
        return None;
    }
    let from = if range.is_block || line == range.start.line {
        range.start.column.0
    } else {
        0
    };
    let to = if range.is_block || line == range.end.line {
        columns.min(range.end.column.0 + 1)
    } else {
        columns
    };
    (from < to).then_some(from..to)
}

impl Frame {
    pub fn new<T: EventListener>(
        term: &Term<T>,
        palette: &Palette,
        search: Option<&Search>,
    ) -> Self {
        let content = term.renderable_content();
        let columns = term.columns();
        let offset = content.display_offset;
        let top = first_visible(term);
        let mut colors = CellColors {
            palette,
            overrides: content.colors,
            last: None,
        };
        let mut rows: Vec<Row> = (0..term.screen_lines())
            .map(|row| {
                let line = top + row;
                let mut out = build_row(&term.grid()[line][..], &mut colors);
                out.selected = content
                    .selection
                    .and_then(|range| selected_columns(&range, line, columns));
                out
            })
            .collect();
        for found in search.map_or_else(Vec::new, |search| search.visible(term)) {
            let (start, end) = (*found.start(), *found.end());
            let is_current = content
                .selection
                .is_some_and(|range| (range.start, range.end) == (start, end));
            for (row, columns) in rows_between(start, end, top, rows.len(), columns) {
                rows[row].matches.push(Span {
                    columns,
                    value: is_current,
                });
            }
        }
        let Point { line, column } = content.cursor.point;
        let row = usize::try_from((line - top).0).ok();
        let cursor = row
            .filter(|row| *row < term.screen_lines() && content.cursor.shape != CursorShape::Hidden)
            .map(|row| Cursor {
                column: column.0,
                row,
                cells: 1 + usize::from(is_wide(&term.grid()[line][..], column.0)),
                shape: content.cursor.shape,
                blinking: term.cursor_style().blinking,
                color: palette.resolve(Color::Named(NamedColor::Cursor), content.colors),
            });
        Self {
            rows,
            cursor,
            background: palette.resolve(Color::Named(NamedColor::Background), content.colors),
            top,
            offset,
            history: term.history_size(),
        }
    }
}

/// Whether the cell at `column` and the next one hold a wide character. The
/// flag alone doesn't tell: programs can erase either half.
fn is_wide(cells: &[Cell], column: usize) -> bool {
    let has = |column: usize, flag| cells.get(column).is_some_and(|c| c.flags.contains(flag));
    has(column, Flags::WIDE_CHAR) && has(column + 1, Flags::WIDE_CHAR_SPACER)
}

fn build_row(cells: &[Cell], colors: &mut CellColors) -> Row {
    let mut row = Row {
        key: Vec::with_capacity(cells.len()),
        colors: Vec::with_capacity(cells.len()),
        ..Row::default()
    };
    for (column, cell) in cells.iter().enumerate() {
        let (text, background) = colors.of(cell);
        row.colors.push(text);
        if let Some(background) = background {
            extend(&mut row.backgrounds, column..column + 1, background);
        }
        if column > 0 && is_wide(cells, column - 1) {
            // The key's WIDE flag stands for both halves.
            if let Some(last) = row.decorations.last_mut()
                && last.columns.end == column
            {
                last.columns.end += 1;
            }
            continue;
        }
        let is_break = column > 0 && row.colors[column - 1] != text;
        push_key(cell, is_wide(cells, column), is_break, &mut row.key);
        if let Some(kind) = decoration(cell.flags) {
            let color = cell
                .underline_color()
                .map_or(text, |c| colors.palette.resolve(c, colors.overrides));
            extend(&mut row.decorations, column..column + 1, (kind, color));
        }
        if cell.flags.contains(Flags::STRIKEOUT) {
            let value = (Decoration::Strikeout, text);
            row.decorations.push(Span {
                columns: column..column + 1,
                value,
            });
        }
        if let Some(image) = image_cell(cell) {
            match row.images.last_mut() {
                Some(last)
                    if last.columns.end == column
                        && last.value.id == image.id
                        && last.value.row == image.row
                        && last.value.column as usize + last.columns.len()
                            == image.column as usize =>
                {
                    last.columns.end += 1;
                }
                _ => row.images.push(Span {
                    columns: column..column + 1,
                    value: image,
                }),
            }
        }
    }
    row.divider = cells.first().and_then(divider_time);
    while row.key.last() == Some(&u32::from(' ')) {
        row.key.pop();
    }
    row
}

fn push_key(cell: &Cell, is_wide: bool, is_break: bool, key: &mut RowKey) {
    let blank = is_placeholder(cell.c)
        || cell.flags.intersects(SPACERS | Flags::HIDDEN)
        || cell.c.is_control();
    if blank || cell.c == ' ' {
        key.push(u32::from(' '));
        return;
    }
    let mut packed = u32::from(cell.c) | if is_break { BREAK } else { 0 };
    for (is_set, bit) in [
        (cell.flags.contains(Flags::BOLD), BOLD),
        (cell.flags.contains(Flags::ITALIC), ITALIC),
        (is_wide, WIDE),
    ] {
        if is_set {
            packed |= bit;
        }
    }
    key.push(packed);
    let marks = cell.zerowidth().into_iter().flatten();
    key.extend(marks.map(|mark| u32::from(*mark) | MARK));
}

/// The rows and columns from `start` to `end`, both included, as laid out
/// with the first row on screen being `top`.
pub fn rows_between(
    start: Point,
    end: Point,
    top: Line,
    rows: usize,
    columns: usize,
) -> impl Iterator<Item = (usize, Range<usize>)> {
    let range = SelectionRange {
        start,
        end,
        is_block: false,
    };
    (0..rows).filter_map(move |row| Some((row, selected_columns(&range, top + row, columns)?)))
}

/// The point at `column` of row `row` on screen.
pub fn point_at<T>(term: &Term<T>, column: usize, row: usize) -> Point {
    Point::new(first_visible(term) + row, Column(column))
}

#[cfg(test)]
mod tests {
    use vanitty_config::TermConfig;
    use vanitty_term::{Session, Size, TermOptions};

    use super::*;

    fn frame(cols: u16, text: &str) -> Frame {
        let options = TermOptions {
            scrollback: 10,
            cursor_shape: CursorShape::Block,
            cursor_blink: true,
            images: true,
        };
        let size = Size {
            cols,
            rows: 4,
            cell_width: 8,
            cell_height: 16,
        };
        let session = Session::new(options, size, |_| {});
        session.feed(text.as_bytes());
        let palette = Palette::new(&TermConfig::default());
        let term = session.term().lock();
        Frame::new(&term, &palette, None)
    }

    fn chars(row: &Row) -> String {
        row.key.iter().map(|k| Packed(*k).char()).collect()
    }

    #[test]
    fn wide_characters_take_two_cells() {
        let frame = frame(10, "a漢\u{1b}[4mb字\u{1b}[0me\u{301}");
        let row = &frame.rows[0];
        assert_eq!(chars(row), "a漢b字e\u{301}");
        let cells: Vec<_> = row.key.iter().map(|k| Packed(*k).cells()).collect();
        assert_eq!(cells, [1, 2, 1, 2, 1, 1]);
        assert!(Packed(row.key[5]).is_mark());
        // The underline covers both halves.
        assert_eq!(row.decorations.len(), 1);
        assert_eq!(row.decorations[0].columns, 3..6);
        assert_eq!(row.colors.len(), 10);
        assert_eq!(frame.cursor.unwrap().column, 7);
    }

    #[test]
    fn halves_of_erased_wide_characters_take_one_cell() {
        for text in [
            // The second half erased, at the row's end and in it.
            "aaaaaaaa漢\u{1b}[1;10H\u{1b}[X",
            "漢字x\u{1b}[1;2H\u{1b}[Xy",
            // The first half erased.
            "漢字x\u{1b}[1;1H\u{1b}[X",
            "漢字x\u{1b}[1;2H\u{1b}[1K",
            "漢字漢字漢\u{1b}[1;4H\u{1b}[3P\u{1b}[1;2H\u{1b}[2@",
        ] {
            let frame = frame(10, text);
            let row = &frame.rows[0];
            let cells = |k: &u32| usize::from(!Packed(*k).is_mark()) * Packed(*k).cells();
            assert!(row.key.iter().map(cells).sum::<usize>() <= 10, "{text:?}");
            assert_eq!(row.colors.len(), 10);
            let x = row.key.iter().position(|k| Packed(*k).char() == 'x');
            if let Some(x) = x {
                assert_eq!(row.key[..x].iter().map(cells).sum::<usize>(), 4, "{text:?}");
            }
            let cursor = frame.cursor.unwrap();
            assert!(cursor.column + cursor.cells <= 10, "{text:?}");
        }
    }

    #[test]
    fn faces_change_the_key_and_colors_do_not() {
        let plain = frame(10, "abc");
        assert_eq!(frame(10, "\u{1b}[31mabc").rows[0].key, plain.rows[0].key);
        assert_ne!(frame(10, "\u{1b}[1mabc").rows[0].key, plain.rows[0].key);
        assert_eq!(plain.rows[1].key.len(), 0);
    }

    #[test]
    fn inverse_and_bold_colors() {
        let palette = Palette::new(&TermConfig::default());
        let red = |index| palette.resolve(Color::Indexed(index), &Colors::default());
        let frame = frame(10, "\u{1b}[1;31ma\u{1b}[0;7;31mb\u{1b}[0;41mcd");
        let row = &frame.rows[0];
        assert_eq!(row.colors[0], red(9));
        assert_eq!(row.colors[1], palette.background);
        let backgrounds: Vec<_> = row.backgrounds.iter().map(|b| b.columns.clone()).collect();
        assert_eq!(backgrounds, vec![1..4]);
    }

    #[test]
    fn selections_cover_the_right_columns() {
        let range = |is_block| SelectionRange {
            start: Point::new(Line(1), Column(4)),
            end: Point::new(Line(3), Column(6)),
            is_block,
        };
        let columns = |block, line| selected_columns(&range(block), Line(line), 10);
        assert_eq!(columns(false, 0), None);
        assert_eq!(columns(false, 1), Some(4..10));
        assert_eq!(columns(false, 2), Some(0..10));
        assert_eq!(columns(false, 3), Some(0..7));
        assert_eq!(columns(true, 2), Some(4..7));
        // Left over from before the terminal got narrower.
        let narrow = |line| selected_columns(&range(false), Line(line), 3);
        assert_eq!(
            [narrow(1), narrow(2), narrow(3)],
            [None, Some(0..3), Some(0..3)]
        );
    }

    #[test]
    fn scrolling_hides_the_cursor() {
        let text = "1\r\n2\r\n3\r\n4\r\n5\r\n6";
        assert_eq!(frame(5, text).history, 2);
        assert!(frame(5, "\u{1b}[?25l").cursor.is_none());
    }
}
