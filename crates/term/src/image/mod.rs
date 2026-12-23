//! Pictures programs draw in the terminal: sixel and iTerm2's inline images.
//!
//! An image's pixels sit in an [`ImageStore`]; the grid only holds
//! placeholder cells that point at it. So images scroll, get overwritten and
//! are cleared like text, with no bookkeeping of where they are.

mod iterm;
mod scan;
mod sixel;

use std::collections::VecDeque;
use std::sync::Arc;

use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::Dimensions as _;
use alacritty_terminal::index::Column;
use alacritty_terminal::term::Term;
use alacritty_terminal::term::cell::{Cell, Hyperlink};
use alacritty_terminal::vte::ansi::Handler as _;

use crate::session::Size;

pub(crate) use scan::{Piece, Scanner};

/// Most pixels one image may have after decoding.
const MAX_PIXELS: usize = 4096 * 4096;
/// The longest side kept, a size every GPU can hold.
const MAX_EDGE: u32 = 4096;
/// Most memory one terminal's images may use; the oldest go first.
const MAX_STORED_BYTES: usize = 128 * 1024 * 1024;

/// First of the private-use characters that mark image cells. The offset
/// from it is the cell's column within the image.
const PLACEHOLDER: char = '\u{100000}';
const URI_PREFIX: &str = "vanitty-image:";

pub type ImageId = u32;

/// Decoded pixels, 4 bytes each in BGRA order with straight alpha.
#[derive(Clone, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

impl std::fmt::Debug for Image {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Image({}x{})", self.width, self.height)
    }
}

/// Turns RGBA pixels into BGRA ones.
fn swap_red_and_blue(pixels: &mut [u8]) {
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
}

/// The part of an image one cell shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageCell {
    pub id: ImageId,
    pub row: u32,
    pub column: u32,
}

/// The images of one terminal, oldest first.
#[derive(Debug, Default)]
pub struct ImageStore {
    images: VecDeque<(ImageId, Arc<Image>)>,
    bytes: usize,
    last_id: ImageId,
}

impl ImageStore {
    pub fn get(&self, id: ImageId) -> Option<Arc<Image>> {
        self.images
            .iter()
            .find(|(i, _)| *i == id)
            .map(|(_, image)| Arc::clone(image))
    }

    fn insert(&mut self, image: Image) -> ImageId {
        self.last_id = self.last_id.wrapping_add(1);
        self.bytes += image.bgra.len();
        self.images.push_back((self.last_id, Arc::new(image)));
        while self.bytes > MAX_STORED_BYTES {
            let Some((_, old)) = self.images.pop_front() else {
                break;
            };
            self.bytes -= old.bgra.len();
        }
        self.last_id
    }

    pub fn clear(&mut self) {
        self.images.clear();
        self.bytes = 0;
    }
}

/// Whether a character only marks an image cell and isn't text.
pub fn is_placeholder(c: char) -> bool {
    c >= PLACEHOLDER
}

/// Which part of which image `cell` shows, if any.
pub fn image_cell(cell: &Cell) -> Option<ImageCell> {
    if !is_placeholder(cell.c) {
        return None;
    }
    let link = cell.hyperlink()?;
    let (id, row) = link.uri().strip_prefix(URI_PREFIX)?.split_once('/')?;
    Some(ImageCell {
        id: id.parse().ok()?,
        row: row.parse().ok()?,
        column: u32::from(cell.c) - u32::from(PLACEHOLDER),
    })
}

/// Puts an image at the cursor and leaves the cursor under its left edge, on
/// its last row. What doesn't fit the width is cut off.
pub(crate) fn place<T: EventListener>(
    term: &mut Term<T>,
    store: &mut ImageStore,
    image: Image,
    size: Size,
) {
    let cells = |pixels: u32, cell: u16| pixels.div_ceil(u32::from(cell.max(1)));
    let start = term.grid().cursor.point.column.0;
    let columns = (cells(image.width, size.cell_width) as usize).min(term.columns() - start);
    let rows = cells(image.height, size.cell_height);
    if rows == 0 || columns == 0 {
        return;
    }
    let id = store.insert(image);
    let background = term.grid().cursor.template.bg;
    for row in 0..rows {
        let mut cell = Cell::from(background);
        let uri = format!("{URI_PREFIX}{id}/{row}");
        cell.set_hyperlink(Some(Hyperlink::new(Some(""), uri)));
        let line = term.grid().cursor.point.line;
        for (offset, c) in (PLACEHOLDER..).take(columns).enumerate() {
            cell.c = c;
            term.grid_mut()[line][Column(start + offset)] = cell.clone();
        }
        if row + 1 < rows {
            term.linefeed();
        }
    }
    term.goto_col(start);
}

#[cfg(test)]
mod tests {
    use alacritty_terminal::event::VoidListener;
    use alacritty_terminal::index::{Line, Point};
    use alacritty_terminal::term::Config;

    use super::*;

    const SIZE: Size = Size {
        cols: 10,
        rows: 4,
        cell_width: 8,
        cell_height: 16,
    };

    fn image(width: u32, height: u32) -> Image {
        Image {
            width,
            height,
            bgra: vec![0; (width * height * 4) as usize],
        }
    }

    #[test]
    fn cells_point_at_their_part_of_the_image() {
        let mut term = Term::new(Config::default(), &SIZE, VoidListener);
        let mut store = ImageStore::default();
        term.goto_col(2);
        place(&mut term, &mut store, image(20, 40), SIZE);
        let at = |line, column| image_cell(&term.grid()[Point::new(Line(line), Column(column))]);
        let cell = |row, column| Some(ImageCell { id: 1, row, column });
        assert_eq!(at(0, 1), None);
        assert_eq!(at(0, 2), cell(0, 0));
        assert_eq!(at(2, 4), cell(2, 2));
        assert_eq!(at(2, 5), None);
        assert_eq!(term.grid().cursor.point, Point::new(Line(2), Column(2)));
    }

    #[test]
    fn wide_and_tall_images_are_cut_and_scroll() {
        let mut term = Term::new(Config::default(), &SIZE, VoidListener);
        let mut store = ImageStore::default();
        place(&mut term, &mut store, image(800, 96), SIZE);
        let bottom = image_cell(&term.grid()[Point::new(Line(3), Column(9))]);
        assert_eq!(
            bottom,
            Some(ImageCell {
                id: 1,
                row: 5,
                column: 9
            })
        );
        assert_eq!(term.history_size(), 2);
    }

    #[test]
    fn the_oldest_images_make_room() {
        let mut store = ImageStore::default();
        let first = store.insert(image(4096, 4096));
        let second = store.insert(image(4096, 4096));
        assert!(store.get(first).is_some());
        let third = store.insert(image(16, 16));
        assert!(store.get(first).is_none());
        assert!(store.get(second).is_some() && store.get(third).is_some());
    }
}
