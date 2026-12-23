//! Shapes rows of text onto the grid, and keeps the result: a row that comes
//! back unchanged, even at another height, isn't shaped again.

use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use gpui::{Font, FontId, GlyphId, Hsla, Pixels, TextRun, Window, px};

use unicode_properties::UnicodeEmoji as _;
use unicode_properties::emoji::{is_emoji_presentation_selector, is_text_presentation_selector};

use super::boxdraw::{self, Shape};
use super::frame::{Packed, RowKey};
use super::metrics::Metrics;
use crate::fonts::TermFonts;

/// A shaped character, placed from its row's left edge.
#[derive(Debug, Clone, Copy)]
pub struct Glyph {
    pub font: FontId,
    pub id: GlyphId,
    pub size: Pixels,
    pub x: Pixels,
    /// From the baseline.
    pub y: Pixels,
    pub column: usize,
    pub is_emoji: bool,
}

/// A shaped row.
#[derive(Debug, Default)]
pub struct RowShapes {
    pub glyphs: Vec<Glyph>,
    /// Characters drawn without the font, by column.
    pub drawn: Vec<(usize, Vec<Shape>)>,
}

struct Cached {
    shapes: Rc<RowShapes>,
    used: u64,
}

/// Shaped rows by their content.
pub struct RowCache {
    rows: HashMap<RowKey, Cached>,
    metrics: Option<Metrics>,
    frame: u64,
}

/// Rows kept before old ones are dropped.
const MAX_ROWS: usize = 1024;

impl RowCache {
    pub fn new() -> Self {
        Self {
            rows: HashMap::new(),
            metrics: None,
            frame: 0,
        }
    }

    /// Forgets everything, after fonts change.
    pub fn clear(&mut self) {
        self.rows.clear();
    }

    /// Call at the start of each frame.
    pub fn begin(&mut self, metrics: Metrics) {
        self.frame += 1;
        if self.metrics != Some(metrics) {
            self.metrics = Some(metrics);
            self.clear();
        }
        if self.rows.len() > MAX_ROWS {
            let last = self.frame - 1;
            self.rows.retain(|_, cached| cached.used >= last);
        }
    }

    pub fn get(
        &mut self,
        key: &RowKey,
        fonts: &TermFonts,
        metrics: &Metrics,
        window: &Window,
    ) -> Rc<RowShapes> {
        if let Some(cached) = self.rows.get_mut(key) {
            cached.used = self.frame;
            return Rc::clone(&cached.shapes);
        }
        let shapes = Rc::new(shape(key, fonts, metrics, window));
        self.rows.insert(
            key.clone(),
            Cached {
                shapes: Rc::clone(&shapes),
                used: self.frame,
            },
        );
        shapes
    }
}

/// Text shaped in one go.
#[derive(Debug, PartialEq, Eq)]
enum Segment {
    /// Neighbouring ASCII characters of one face, so the font can join them.
    Run {
        text: String,
        bold: bool,
        italic: bool,
    },
    /// One character with its marks, over one or two cells.
    Cluster {
        text: String,
        cells: usize,
        bold: bool,
        italic: bool,
    },
    Drawn(char),
}

/// Splits a row at blanks, face changes and characters outside ASCII. Each
/// segment comes with its first column.
fn segments(key: &[u32]) -> Vec<(usize, Segment)> {
    let mut segments: Vec<(usize, Segment)> = Vec::new();
    let mut column = 0;
    let mut joins = false;
    for (index, packed) in key.iter().copied().map(Packed).enumerate() {
        let c = packed.char();
        if packed.is_mark() {
            continue;
        }
        let marks: Range<usize> = {
            let end = key[index + 1..]
                .iter()
                .position(|k| !Packed(*k).is_mark())
                .map_or(key.len(), |n| index + 1 + n);
            index + 1..end
        };
        let (bold, italic, cells) = (packed.bold(), packed.italic(), packed.cells());
        if c == ' ' && marks.is_empty() {
            joins = false;
        } else if c.is_ascii() && marks.is_empty() {
            match segments.last_mut() {
                Some((
                    _,
                    Segment::Run {
                        text,
                        bold: b,
                        italic: i,
                    },
                )) if joins && !packed.is_break() && (*b, *i) == (bold, italic) => text.push(c),
                _ => segments.push((
                    column,
                    Segment::Run {
                        text: c.into(),
                        bold,
                        italic,
                    },
                )),
            }
            joins = true;
        } else {
            joins = false;
            let segment = if marks.is_empty() && is_drawn(c) {
                Segment::Drawn(c)
            } else {
                let mut text = String::from(c);
                text.extend(key[marks].iter().map(|k| Packed(*k).char()));
                Segment::Cluster {
                    text,
                    cells,
                    bold,
                    italic,
                }
            };
            segments.push((column, segment));
        }
        column += cells;
    }
    segments
}

/// Whether a character shows as a color emoji: those two cells wide do, and
/// others when a selector asks for it.
fn is_color_emoji(text: &str, cells: usize) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(char::is_emoji_char)
        && match chars.next() {
            Some(mark) if is_text_presentation_selector(mark) => false,
            Some(mark) if is_emoji_presentation_selector(mark) => true,
            _ => cells == 2,
        }
}

fn is_drawn(c: char) -> bool {
    boxdraw::shapes(c, 8, 16).is_some()
}

fn shape(key: &RowKey, fonts: &TermFonts, metrics: &Metrics, window: &Window) -> RowShapes {
    let mut out = RowShapes::default();
    let (width, height) = metrics.device_cell();
    for (column, segment) in segments(key) {
        match segment {
            Segment::Drawn(c) => {
                if let Some(shapes) = boxdraw::shapes(c, width.into(), height.into()) {
                    out.drawn.push((column, shapes));
                }
            }
            Segment::Run { text, bold, italic } => {
                let font = fonts.face(bold, italic);
                shape_run(&text, column, font, metrics, window, &mut out.glyphs);
            }
            Segment::Cluster {
                text,
                cells,
                bold,
                italic,
            } => {
                let font = if is_color_emoji(&text, cells) {
                    fonts.emoji()
                } else {
                    fonts.face(bold, italic)
                };
                shape_cluster(
                    &text,
                    column..column + cells,
                    font,
                    metrics,
                    window,
                    &mut out,
                );
            }
        }
    }
    out
}

fn layout(
    text: &str,
    font: &Font,
    size: Pixels,
    window: &Window,
) -> std::sync::Arc<gpui::LineLayout> {
    let run = TextRun {
        len: text.len(),
        font: font.clone(),
        color: Hsla::default(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    window.text_system().layout_line(text, size, &[run], None)
}

#[allow(clippy::cast_precision_loss)] // columns are small
fn cell_x(column: usize, metrics: &Metrics) -> Pixels {
    metrics.cell.width * column as f32 + metrics.inset
}

/// Every glyph starts at the cell of the character it came from, whatever
/// the font's own spacing, so joined characters can't shift the columns.
fn shape_run(
    text: &str,
    column: usize,
    font: &Font,
    metrics: &Metrics,
    window: &Window,
    glyphs: &mut Vec<Glyph>,
) {
    let line = layout(text, font, metrics.font_size, window);
    let mut last = None;
    let mut same = 0;
    for run in &line.runs {
        for glyph in run.glyphs.iter() {
            // Glyphs merged into one cluster still take a cell each.
            same = if last == Some(glyph.index) {
                same + 1
            } else {
                0
            };
            last = Some(glyph.index);
            let column = column + (glyph.index + same).min(text.len() - 1);
            glyphs.push(Glyph {
                font: run.font_id,
                id: glyph.id,
                size: metrics.font_size,
                x: cell_x(column, metrics),
                y: glyph.position.y,
                column,
                is_emoji: glyph.is_emoji,
            });
        }
    }
}

/// Centers a character over its cells, made smaller when it is too wide.
fn shape_cluster(
    text: &str,
    columns: Range<usize>,
    font: &Font,
    metrics: &Metrics,
    window: &Window,
    out: &mut RowShapes,
) {
    let line = layout(text, font, metrics.font_size, window);
    #[allow(clippy::cast_precision_loss)]
    let space = metrics.cell.width * columns.len() as f32;
    let fit = if line.width > space {
        space / line.width
    } else {
        1.
    };
    let start = cell_x(columns.start, metrics) + (space - line.width * fit).max(px(0.)) / 2.;
    for run in &line.runs {
        for glyph in run.glyphs.iter() {
            out.glyphs.push(Glyph {
                font: run.font_id,
                id: glyph.id,
                size: metrics.font_size * fit,
                x: start + glyph.position.x * fit,
                y: glyph.position.y * fit,
                column: columns.start,
                is_emoji: glyph.is_emoji,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(text: &str) -> RowKey {
        text.chars().map(u32::from).collect()
    }

    #[test]
    fn runs_stop_at_blanks_faces_and_other_scripts() {
        let mut row = key("a => é─b");
        row[5] |= 1 << 21; // bold
        let run = |text: &str| Segment::Run {
            text: text.to_owned(),
            bold: false,
            italic: false,
        };
        assert_eq!(
            segments(&row),
            [
                (0, run("a")),
                (2, run("=>")),
                (
                    5,
                    Segment::Cluster {
                        text: "é".to_owned(),
                        cells: 1,
                        bold: true,
                        italic: false
                    }
                ),
                (6, Segment::Drawn('─')),
                (7, run("b")),
            ]
        );
    }

    #[test]
    fn tells_emoji_from_text() {
        for (text, cells, expected) in [
            ("😀", 2, true),
            ("❤\u{fe0f}", 1, true),
            ("❤", 1, false),
            ("⌚\u{fe0e}", 2, false),
            ("漢", 2, false),
        ] {
            assert_eq!(is_color_emoji(text, cells), expected, "{text}");
        }
    }

    #[test]
    fn wide_characters_and_marks_keep_columns_right() {
        let row = vec![
            u32::from('漢') | 1 << 23,
            u32::from('e'),
            0x301 | 1 << 24,
            u32::from('x'),
        ];
        let found = segments(&row);
        let columns: Vec<_> = found.iter().map(|(column, _)| *column).collect();
        assert_eq!(columns, [0, 2, 3]);
        assert!(matches!(&found[1].1, Segment::Cluster { text, .. } if text == "e\u{301}"));
    }
}
