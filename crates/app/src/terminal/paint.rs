//! Puts a frame on the window. Each part goes in a layer of its own: within
//! one, GPUI draws all rectangles before all text, and much faster.

use std::ops::Range;

use gpui::{
    App, Bounds, ContentMask, Font, Hsla, PathBuilder, Pixels, Point, TextAlign, TextRun,
    UnderlineStyle, Window, fill, outline, point, px, size,
};
use jiff::{Timestamp, tz::TimeZone};
use vanitty_term::DIVIDER_ROWS;
use vanitty_term::alacritty_terminal::vte::ansi::CursorShape;

use super::TerminalView;
use super::boxdraw::{Shape, light_width};
use super::element::Drawing;
use super::frame::{Cursor, Decoration, Row, Span};
use super::glyphs::{Glyph, RowShapes};
use super::metrics::Layout;
use crate::colors::Palette;

/// How strongly restored-session dividers show.
const DIVIDER_LABEL: f32 = 0.25;
const DIVIDER_LINE: f32 = 0.15;

pub fn terminal(drawing: &Drawing, view: &TerminalView, window: &mut Window) {
    let Drawing { layout, frame, .. } = drawing;
    let palette = &view.palette;
    window.paint_layer(|window| {
        // The window draws the configured background; this is a program's.
        if frame.background != palette.background {
            window.paint_quad(fill(layout.bounds, frame.background));
        }
        for (index, row) in frame.rows.iter().enumerate() {
            backgrounds(row, index, layout, palette, window);
        }
    });
    let cursor = frame.cursor;
    window.paint_layer(|window| {
        for (index, (row, shapes)) in frame.rows.iter().zip(&drawing.shapes).enumerate() {
            images(row, index, drawing, window);
            decorations(row, index, layout, window);
            let covered = cursor.filter(|cursor| {
                cursor.row == index && view.active && cursor.shape == CursorShape::Block
            });
            match covered {
                None => text(shapes, index, layout, |column| row.colors[column], window),
                Some(cursor) => {
                    // The cell under the cursor is drawn in another color.
                    let last = usize::from(layout.columns);
                    let after = (cursor.column + cursor.cells).min(last);
                    for columns in [0..cursor.column, after..last] {
                        clipped(layout, index, columns, window, |window| {
                            text(shapes, index, layout, |column| row.colors[column], window);
                        });
                    }
                }
            }
        }
        for (row, span) in &drawing.link {
            let color = frame.rows[*row].colors[span.columns.start];
            underline(
                *row,
                &span.columns,
                Decoration::Underline,
                color,
                layout,
                window,
            );
        }
    });
    if let Some(cursor) = cursor {
        window.paint_layer(|window| {
            let shapes = &drawing.shapes[cursor.row];
            paint_cursor(cursor, view.active, shapes, layout, palette, window);
        });
    }
    window.paint_layer(|window| {
        let grabbed = view.scroll.is_dragging();
        if let Some(thumb) = drawing.scrollbar {
            let color = palette.foreground.alpha(if grabbed { 0.5 } else { 0.3 });
            window.paint_quad(fill(thumb, color));
        }
    });
}

/// Draws only what falls in `columns` of row `row`.
fn clipped(
    layout: &Layout,
    row: usize,
    columns: Range<usize>,
    window: &mut Window,
    draw: impl FnOnce(&mut Window),
) {
    if columns.is_empty() {
        return;
    }
    let bounds = layout.span(row, columns.start, columns.len());
    window.with_content_mask(Some(ContentMask { bounds }), draw);
}

fn backgrounds(row: &Row, index: usize, layout: &Layout, palette: &Palette, window: &mut Window) {
    let cells = |columns: &Range<usize>| layout.span(index, columns.start, columns.len());
    for Span { columns, value } in &row.backgrounds {
        window.paint_quad(fill(cells(columns), *value));
    }
    if let Some(columns) = &row.selected {
        window.paint_quad(fill(cells(columns), palette.selection));
    }
    for Span { columns, value } in &row.matches {
        let color = palette.cursor.alpha(if *value { 0.55 } else { 0.2 });
        window.paint_quad(fill(cells(columns), color));
        let border = outline(cells(columns), palette.cursor, gpui::BorderStyle::Solid);
        window.paint_quad(border);
    }
}

fn images(row: &Row, index: usize, drawing: &Drawing, window: &mut Window) {
    let Drawing { layout, images, .. } = drawing;
    let cell = layout.metrics.cell;
    for Span { columns, value } in &row.images {
        let Some(image) = images.get(&value.id) else {
            continue;
        };
        let visible = layout.span(index, columns.start, columns.len());
        #[allow(clippy::cast_precision_loss)]
        let corner = visible.origin
            - point(
                cell.width * value.column as f32,
                cell.height * value.row as f32,
            );
        #[allow(clippy::cast_precision_loss)]
        let natural = image
            .size(0)
            .map(|side| px(side.0 as f32 / layout.metrics.scale));
        let whole = Bounds::new(corner, natural);
        let painted = window.paint_image(
            visible,
            whole,
            gpui::Corners::default(),
            image.clone(),
            0,
            false,
        );
        if let Err(error) = painted {
            log::warn!("can't draw an image: {error:#}");
        }
    }
}

/// Draws a row's characters, each in the color of its column.
fn text(
    shapes: &RowShapes,
    index: usize,
    layout: &Layout,
    color: impl Fn(usize) -> Hsla,
    window: &mut Window,
) {
    for (column, drawn) in &shapes.drawn {
        let origin = layout.cell_origin(*column, index);
        for shape in drawn {
            paint_shape(*shape, origin, color(*column), layout, window);
        }
    }
    let baseline = layout.cell_origin(0, index) + point(px(0.), layout.metrics.baseline);
    for Glyph {
        font,
        id,
        size,
        x,
        y,
        column,
        is_emoji,
    } in shapes.glyphs.iter().copied()
    {
        let origin = baseline + point(x, y);
        let painted = if is_emoji {
            window.paint_emoji(origin, font, id, size)
        } else {
            window.paint_glyph(origin, font, id, size, color(column))
        };
        if let Err(error) = painted {
            log::warn!("can't draw a character: {error:#}");
        }
    }
}

fn paint_shape(
    shape: Shape,
    origin: Point<Pixels>,
    color: Hsla,
    layout: &Layout,
    window: &mut Window,
) {
    let scale = layout.metrics.scale;
    let at = |(x, y): (f32, f32)| origin + point(px(x / scale), px(y / scale));
    #[allow(clippy::cast_precision_loss)] // cells are small
    let edge = |x: i32, y: i32| at((x as f32, y as f32));
    let thickness = line_width(layout);
    let mut path = match shape {
        Shape::Rect {
            left,
            top,
            right,
            bottom,
            opacity,
        } => {
            let bounds = Bounds::from_corners(edge(left, top), edge(right, bottom));
            window.paint_quad(fill(bounds, color.opacity(opacity)));
            return;
        }
        Shape::Line(_) | Shape::Arc { .. } => PathBuilder::stroke(thickness),
        Shape::Triangle(_) => PathBuilder::fill(),
    };
    match shape {
        Shape::Line([from, to]) => {
            path.move_to(at(from));
            path.line_to(at(to));
        }
        Shape::Arc {
            from,
            corner,
            to,
            radius,
        } => {
            let toward = |end: (f32, f32)| {
                let step = |a: f32, b: f32| a + (b - a).clamp(-radius, radius);
                (step(corner.0, end.0), step(corner.1, end.1))
            };
            path.move_to(at(from));
            path.line_to(at(toward(from)));
            path.curve_to(at(toward(to)), at(corner));
            path.line_to(at(to));
        }
        Shape::Triangle([a, b, c]) => {
            path.move_to(at(a));
            path.line_to(at(b));
            path.line_to(at(c));
            path.close();
        }
        Shape::Rect { .. } => {}
    }
    match path.build() {
        Ok(path) => window.paint_path(path, color),
        Err(error) => log::warn!("can't draw a line character: {error}"),
    }
}

/// How thick underlines and light box lines are.
#[allow(clippy::cast_precision_loss)] // cells are small
fn line_width(layout: &Layout) -> Pixels {
    let (width, _) = layout.metrics.device_cell();
    px(light_width(width.into()) as f32 / layout.metrics.scale)
}

fn decorations(row: &Row, index: usize, layout: &Layout, window: &mut Window) {
    for Span { columns, value } in &row.decorations {
        underline(index, columns, value.0, value.1, layout, window);
    }
    if let Some(time) = row.divider {
        divider(time, index, row.colors.first().copied(), layout, window);
    }
}

fn underline(
    row: usize,
    columns: &Range<usize>,
    kind: Decoration,
    color: Hsla,
    layout: &Layout,
    window: &mut Window,
) {
    let cells = layout.span(row, columns.start, columns.len());
    let line = line_width(layout);
    let baseline = cells.top() + layout.metrics.baseline;
    // Just under the letters, but always inside the cell.
    let below = |height: Pixels| (baseline + line * 2.).min(cells.bottom() - height);
    let mut bar = |from: Pixels, y: Pixels, width: Pixels| {
        let bounds = Bounds::new(point(from, y), size(width, line));
        window.paint_quad(fill(bounds, color));
    };
    let mut broken = |dash: Pixels, gap: Pixels| {
        let y = below(line);
        let mut x = cells.left();
        while x < cells.right() {
            bar(x, y, dash.min(cells.right() - x));
            x += dash + gap;
        }
    };
    match kind {
        Decoration::Underline => bar(cells.left(), below(line), cells.size.width),
        Decoration::DoubleUnderline => {
            let top = below(line * 3.);
            bar(cells.left(), top, cells.size.width);
            bar(cells.left(), top + line * 2., cells.size.width);
        }
        Decoration::Strikeout => {
            let middle = baseline - layout.metrics.font_size * 0.3;
            bar(cells.left(), middle, cells.size.width);
        }
        Decoration::Dotted => broken(line, line),
        Decoration::Dashed => broken(line * 4., line * 2.),
        Decoration::Undercurl => {
            let style = UnderlineStyle {
                thickness: line,
                color: Some(color),
                wavy: true,
            };
            let y = below(line * 3.);
            window.paint_underline(point(cells.left(), y), cells.size.width, &style);
        }
    }
}

/// `Mar 4, 09:15`, in the user's time zone.
fn divider_label(ms: u64) -> Option<String> {
    let time = Timestamp::from_millisecond(i64::try_from(ms).ok()?).ok()?;
    let local = time.to_zoned_datetime(TimeZone::system());
    Some(local.strftime("%b %-d, %H:%M").to_string())
}

/// The dated line between a restored screen and the new shell.
fn divider(time: u64, row: usize, color: Option<Hsla>, layout: &Layout, window: &mut Window) {
    let (Some(label), Some(color)) = (divider_label(time), color) else {
        return;
    };
    let font_size = layout.metrics.font_size * 0.75;
    let run = TextRun {
        len: label.len(),
        font: window.text_style().font(),
        color: color.opacity(DIVIDER_LABEL),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let text = window.text_system().clone();
    let shaped = text.shape_line(label.into(), font_size, &[run], None);
    let top = layout.cell_origin(0, row);
    let width = layout.metrics.cell.width * f32::from(layout.columns);
    #[allow(clippy::cast_precision_loss)]
    let middle = top.y + layout.metrics.cell.height * (DIVIDER_ROWS as f32 / 2.);
    let gap = layout.metrics.cell.width * 1.5;
    let side = ((width - shaped.width) / 2. - gap).max(px(0.));
    let line = px(1. / layout.metrics.scale);
    for x in [top.x, top.x + width - side] {
        let bounds = Bounds::new(point(x, middle), size(side, line));
        window.paint_quad(fill(bounds, color.opacity(DIVIDER_LINE)));
    }
    let ascent = shaped.ascent;
    let baseline = middle + ascent / 2. - line;
    let origin = point(top.x + side + gap, baseline);
    for run in &shaped.runs {
        for glyph in run.glyphs.iter() {
            let at = origin + glyph.position;
            let color = color.opacity(DIVIDER_LABEL);
            let _ = window.paint_glyph(at, run.font_id, glyph.id, font_size, color);
        }
    }
}

fn paint_cursor(
    cursor: Cursor,
    is_active: bool,
    shapes: &RowShapes,
    layout: &Layout,
    palette: &Palette,
    window: &mut Window,
) {
    let cell = layout.span(cursor.row, cursor.column, cursor.cells);
    let line = line_width(layout);
    let bar = |origin: Point<Pixels>, size| fill(Bounds::new(origin, size), cursor.color);
    match cursor.shape {
        _ if !is_active => {
            window.paint_quad(outline(cell, cursor.color, gpui::BorderStyle::Solid));
        }
        CursorShape::Block => {
            window.paint_quad(fill(cell, cursor.color));
            let columns = cursor.column..cursor.column + cursor.cells;
            clipped(layout, cursor.row, columns, window, |window| {
                text(
                    shapes,
                    cursor.row,
                    layout,
                    |_| palette.cursor_accent,
                    window,
                );
            });
        }
        CursorShape::Beam => {
            let width = (line * 2.).min(cell.size.width);
            window.paint_quad(bar(cell.origin, size(width, cell.size.height)));
        }
        CursorShape::Underline => {
            let height = line * 2.;
            let origin = point(cell.left(), cell.bottom() - height);
            window.paint_quad(bar(origin, size(cell.size.width, height)));
        }
        CursorShape::HollowBlock => {
            window.paint_quad(outline(cell, cursor.color, gpui::BorderStyle::Solid));
        }
        CursorShape::Hidden => {}
    }
}

/// Draws text an input method hasn't finished over the grid at the cursor.
pub fn composing(
    text: String,
    cursor: Cursor,
    layout: &Layout,
    palette: &Palette,
    font: Font,
    window: &mut Window,
    cx: &mut App,
) {
    let metrics = layout.metrics;
    let run = TextRun {
        len: text.len(),
        font,
        color: palette.foreground,
        background_color: None,
        underline: Some(UnderlineStyle {
            thickness: line_width(layout),
            color: Some(palette.foreground),
            wavy: false,
        }),
        strikethrough: None,
    };
    let line = text.replace('\n', " ");
    let shaped = window
        .text_system()
        .shape_line(line.into(), metrics.font_size, &[run], None);
    let cell = layout.span(cursor.row, cursor.column, 1);
    // Kept on screen when it is longer than what is left of the row.
    let right = layout.cell_origin(layout.columns.into(), 0).x;
    let x = cell.left().min(right - shaped.width).max(layout.origin.x);
    let bounds = Bounds::new(
        point(x, cell.top()),
        size(shaped.width, metrics.cell.height),
    );
    window.paint_layer(|window| {
        window.paint_quad(fill(bounds, palette.background.alpha(1.)));
        let painted = shaped.paint(
            bounds.origin,
            metrics.cell.height,
            TextAlign::Left,
            None,
            window,
            cx,
        );
        if let Err(error) = painted {
            log::warn!("can't draw composed text: {error:#}");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_dividers() {
        let label = divider_label(1_700_000_000_000).unwrap();
        assert!(label.starts_with("Nov 1"), "{label}");
        assert_eq!(divider_label(u64::MAX), None);
    }
}
