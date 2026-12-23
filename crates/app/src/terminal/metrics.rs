//! The size of a cell, and how text sits in it.

use gpui::{Bounds, Pixels, Point, Size, Window, point, px, size};
use vanitty_config::{Padding, TermConfig};

use crate::fonts::TermFonts;
use crate::ui::dp;

/// Whole device pixels, so neighbouring cells meet without gaps.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Metrics {
    pub cell: Size<Pixels>,
    pub font_size: Pixels,
    /// From a cell's top to the text's baseline.
    pub baseline: Pixels,
    /// How far into a cell its character starts, from `letterSpacing`.
    pub inset: Pixels,
    /// Device pixels per logical pixel.
    pub scale: f32,
}

/// Rounds up to a whole device pixel.
fn ceil(value: Pixels, scale: f32) -> Pixels {
    // The slack keeps 8.000001 from becoming 9.
    px((f32::from(value) * scale - 0.01).ceil() / scale)
}

/// Rounds to the nearest device pixel.
pub fn snap(value: Pixels, scale: f32) -> Pixels {
    px((f32::from(value) * scale).round() / scale)
}

#[allow(clippy::cast_possible_truncation)] // settings are small numbers
fn to_px(value: f64) -> Pixels {
    dp(value as f32)
}

impl Metrics {
    pub fn new(config: &TermConfig, zoom: f32, fonts: &TermFonts, window: &Window) -> Self {
        let scale = window.scale_factor();
        let font_size = (to_px(config.font_size) + dp(zoom)).max(dp(4.));
        let text = window.text_system();
        let font = text.resolve_font(fonts.regular());
        let advance = text
            .advance(font, font_size, 'm')
            .map_or(font_size * 0.6, |advance| advance.width);
        let spacing = snap(to_px(config.letter_spacing), scale);
        let ascent = text.ascent(font, font_size);
        let descent = text.descent(font, font_size).abs();
        let natural = ceil(ascent + descent, scale);
        #[allow(clippy::cast_possible_truncation)]
        let line_height = config.line_height.max(0.5) as f32;
        let height = ceil(natural * line_height, scale);
        let pixel = px(1. / scale);
        Self {
            cell: size(
                (ceil(advance, scale) + spacing).max(pixel),
                height.max(pixel),
            ),
            font_size,
            baseline: snap((height - natural) / 2. + ascent, scale),
            inset: snap(spacing / 2., scale),
            scale,
        }
    }

    /// The cell size in device pixels, which programs are told.
    pub fn device_cell(&self) -> (u16, u16) {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let device = |v: Pixels| (f32::from(v) * self.scale).round().clamp(1., 1000.) as u16;
        (device(self.cell.width), device(self.cell.height))
    }
}

/// Where the grid sits in the view.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    /// The whole view, padding included.
    pub bounds: Bounds<Pixels>,
    /// The top left cell's corner.
    pub origin: Point<Pixels>,
    pub columns: u16,
    pub rows: u16,
    pub metrics: Metrics,
}

impl Layout {
    pub fn new(bounds: Bounds<Pixels>, padding: Padding, metrics: Metrics) -> Self {
        let origin = bounds.origin + point(to_px(padding.left), to_px(padding.top));
        let space = bounds.size
            - size(
                to_px(padding.left + padding.right),
                to_px(padding.top + padding.bottom),
            );
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let count = |space: Pixels, cell: Pixels, least: f32| {
            (space / cell + 0.001).floor().clamp(least, 5000.) as u16
        };
        Self {
            bounds,
            origin: origin.map(|v| snap(v, metrics.scale)),
            columns: count(space.width, metrics.cell.width, 2.),
            rows: count(space.height, metrics.cell.height, 1.),
            metrics,
        }
    }

    /// The top left corner of the cell at `column` and `row`.
    pub fn cell_origin(&self, column: usize, row: usize) -> Point<Pixels> {
        #[allow(clippy::cast_precision_loss)]
        let offset = point(
            self.metrics.cell.width * column as f32,
            self.metrics.cell.height * row as f32,
        );
        self.origin + offset
    }

    /// `cells` cells wide and one high, from `column`.
    pub fn span(&self, row: usize, column: usize, cells: usize) -> Bounds<Pixels> {
        #[allow(clippy::cast_precision_loss)]
        let width = self.metrics.cell.width * cells as f32;
        Bounds::new(
            self.cell_origin(column, row),
            size(width, self.metrics.cell.height),
        )
    }

    /// The column and row under `position`, moved to the closest cell when
    /// outside, and whether it's on the cell's right half.
    pub fn cell_at(&self, position: Point<Pixels>) -> (usize, usize, bool) {
        let offset = position - self.origin;
        let column = offset.x / self.metrics.cell.width;
        let row = offset.y / self.metrics.cell.height;
        let last = f32::from(self.columns) - 1.;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let clamped = (
            column.floor().clamp(0., last) as usize,
            row.floor().clamp(0., f32::from(self.rows) - 1.) as usize,
        );
        let right = column > last + 1. || (column >= 0. && column.fract() >= 0.5);
        (clamped.0, clamped.1, right)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::UI_SCALE;

    fn layout(width: f32, height: f32) -> Layout {
        let metrics = Metrics {
            cell: size(px(8.), px(16.)),
            font_size: px(13.),
            baseline: px(12.),
            inset: px(0.),
            scale: 1.,
        };
        let bounds = Bounds::new(point(px(100.), px(50.)), size(px(width), px(height)));
        Layout::new(bounds, Padding::symmetric(12., 14.), metrics)
    }

    /// Where the grid starts.
    fn corner() -> Point<Pixels> {
        point(px(100.) + dp(14.), px(50.) + dp(12.)).map(|v| snap(v, 1.))
    }

    #[test]
    fn padding_leaves_whole_cells() {
        let l = layout(28. * UI_SCALE + 80.5, 24. * UI_SCALE + 47.);
        assert_eq!((l.columns, l.rows), (10, 2));
        assert_eq!(l.origin, corner());
        let tiny = layout(1., 1.);
        assert_eq!((tiny.columns, tiny.rows), (2, 1));
    }

    #[test]
    fn finds_the_cell_under_the_mouse() {
        let l = layout(28. * UI_SCALE + 80., 24. * UI_SCALE + 76.);
        let at = |x: f32, y: f32| l.cell_at(corner() + point(px(x), px(y)));
        assert_eq!(at(0., 0.), (0, 0, false));
        assert_eq!(at(8. * 3. + 5., 17.), (3, 1, true));
        // Outside the grid counts as its edge.
        assert_eq!(at(-100., -50.), (0, 0, false));
        assert_eq!(at(1000., 1000.), (9, 3, true));
    }
}
