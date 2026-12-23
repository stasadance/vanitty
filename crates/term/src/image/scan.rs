//! Splits what a program prints into text and pictures.

use std::borrow::Cow;

use super::{Image, iterm, sixel};
use crate::session::Size;

/// Longest encoded image taken; the rest of a longer one is dropped.
const MAX_ENCODED: usize = 32 * 1024 * 1024;
/// Longest parameter list before a sixel's `q`.
const MAX_PARAMETERS: usize = 32;
const ITERM: &[u8] = b"]1337;File=";

pub(crate) enum Piece<'a> {
    Text(Cow<'a, [u8]>),
    Image(Image),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Format {
    Sixel,
    Iterm,
}

/// What an escape sequence's first bytes (after ESC) turn out to be.
enum Start {
    Image(Format, usize),
    Other,
    /// Too short to tell.
    Unknown,
}

fn sequence_start(bytes: &[u8]) -> Start {
    match bytes.first() {
        None => Start::Unknown,
        Some(b'P') => {
            let parameters = bytes[1..]
                .iter()
                .take_while(|b| b.is_ascii_digit() || **b == b';')
                .count();
            match bytes.get(1 + parameters) {
                Some(b'q') => Start::Image(Format::Sixel, parameters + 2),
                None if parameters < MAX_PARAMETERS => Start::Unknown,
                _ => Start::Other,
            }
        }
        Some(b']') if bytes.starts_with(ITERM) => Start::Image(Format::Iterm, ITERM.len()),
        Some(b']') if ITERM.starts_with(bytes) => Start::Unknown,
        _ => Start::Other,
    }
}

/// An image being received.
struct Pending {
    format: Format,
    data: Vec<u8>,
    overflowed: bool,
    /// The last byte seen was ESC, which may start the end marker.
    escaped: bool,
}

/// Finds images in a program's output, which arrives in arbitrary chunks.
#[derive(Default)]
pub(crate) struct Scanner {
    pending: Option<Pending>,
    /// The start of a sequence cut off at the end of the last chunk.
    held: Vec<u8>,
}

const ESC: u8 = 0x1b;
const BEL: u8 = 0x07;
const CAN: u8 = 0x18;
const SUB: u8 = 0x1a;

impl Scanner {
    /// Splits the next chunk. Text comes through byte for byte.
    pub fn scan<'a>(&mut self, chunk: &'a [u8], size: Size) -> Vec<Piece<'a>> {
        let mut pieces = Vec::new();
        if self.held.is_empty() {
            self.scan_from(chunk, size, &mut |bytes| Cow::Borrowed(bytes), &mut pieces);
        } else {
            let mut joined = std::mem::take(&mut self.held);
            joined.extend_from_slice(chunk);
            self.scan_from(&joined, size, &mut |b| Cow::Owned(b.to_vec()), &mut pieces);
        }
        pieces
    }

    fn scan_from<'a, 'b>(
        &mut self,
        bytes: &'b [u8],
        size: Size,
        text: &mut dyn FnMut(&'b [u8]) -> Cow<'a, [u8]>,
        pieces: &mut Vec<Piece<'a>>,
    ) {
        let mut rest = bytes;
        loop {
            if self.pending.is_some() {
                let (image, after) = self.receive(rest, size);
                pieces.extend(image.map(Piece::Image));
                rest = after;
                if !self.held.is_empty() {
                    // The ESC that broke off an image starts what follows.
                    let mut joined = std::mem::take(&mut self.held);
                    joined.extend_from_slice(rest);
                    let mut text = |b: &[u8]| Cow::Owned(b.to_vec());
                    return self.scan_from(&joined, size, &mut text, pieces);
                }
            }
            if rest.is_empty() {
                return;
            }
            let (end, next) = self.next_image(rest);
            if end > 0 {
                pieces.push(Piece::Text(text(&rest[..end])));
            }
            rest = &rest[next..];
        }
    }

    /// Where text ends and what follows it starts, having noted an image or
    /// an unfinished sequence there.
    fn next_image(&mut self, bytes: &[u8]) -> (usize, usize) {
        let mut from = 0;
        while let Some(found) = bytes[from..].iter().position(|b| *b == ESC) {
            let escape = from + found;
            match sequence_start(&bytes[escape + 1..]) {
                Start::Image(format, length) => {
                    self.pending = Some(Pending {
                        format,
                        data: Vec::new(),
                        overflowed: false,
                        escaped: false,
                    });
                    return (escape, escape + 1 + length);
                }
                Start::Unknown => {
                    self.held = bytes[escape..].to_vec();
                    return (escape, bytes.len());
                }
                Start::Other => from = escape + 1,
            }
        }
        (bytes.len(), bytes.len())
    }

    /// Takes image data up to its end marker; returns the finished image and
    /// the bytes after it.
    fn receive<'b>(&mut self, bytes: &'b [u8], size: Size) -> (Option<Image>, &'b [u8]) {
        let Some(pending) = &mut self.pending else {
            return (None, bytes);
        };
        if pending.escaped {
            let Some(&next) = bytes.first() else {
                return (None, bytes);
            };
            if next == b'\\' {
                return (self.finish(size), &bytes[1..]);
            }
            // Another sequence interrupts the image.
            self.pending = None;
            self.held = vec![ESC];
            return (None, bytes);
        }
        // A bell means nothing inside a sixel.
        let takes_bell = pending.format == Format::Iterm;
        let end = bytes
            .iter()
            .position(|b| matches!(*b, ESC | CAN | SUB) || (takes_bell && *b == BEL));
        let data = &bytes[..end.unwrap_or(bytes.len())];
        if pending.overflowed || pending.data.len() + data.len() > MAX_ENCODED {
            pending.overflowed = true;
            pending.data = Vec::new();
        } else {
            pending.data.extend_from_slice(data);
        }
        let Some(end) = end else {
            return (None, &[]);
        };
        let after = &bytes[end + 1..];
        match bytes[end] {
            ESC => {
                pending.escaped = true;
                self.receive(after, size)
            }
            BEL => (self.finish(size), after),
            _ => {
                self.pending = None;
                (None, after)
            }
        }
    }

    fn finish(&mut self, size: Size) -> Option<Image> {
        let pending = self.pending.take()?;
        if pending.overflowed {
            return None;
        }
        match pending.format {
            Format::Sixel => sixel::decode(&pending.data),
            Format::Iterm => iterm::decode(&pending.data, size),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: Size = Size {
        cols: 80,
        rows: 24,
        cell_width: 8,
        cell_height: 16,
    };

    /// Text runs joined, with `<WxH>` for each image.
    fn scan(chunks: &[&[u8]]) -> String {
        let mut scanner = Scanner::default();
        let mut out = Vec::new();
        for chunk in chunks {
            for piece in scanner.scan(chunk, SIZE) {
                match piece {
                    Piece::Text(text) => out.extend_from_slice(&text),
                    Piece::Image(image) => {
                        out.extend(format!("<{}x{}>", image.width, image.height).into_bytes());
                    }
                }
            }
        }
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn finds_images_between_text() {
        assert_eq!(scan(&[b"a\x1bP0;1;0q!3~\x1b\\b"]), "a<3x6>b");
        assert_eq!(
            scan(&[b"a\x1b[31mb\x1b]0;t\x07c"]),
            "a\x1b[31mb\x1b]0;t\x07c"
        );
        // Terminfo queries are strings too, but not pictures.
        assert_eq!(scan(&[b"\x1bP+q544e\x1b\\"]), "\x1bP+q544e\x1b\\");
        assert_eq!(scan(&[b"\x1bP$qm\x1b\\x"]), "\x1bP$qm\x1b\\x");
    }

    #[test]
    fn works_split_anywhere() {
        let bytes: &[u8] = b"ab\x1bPq#1~~\x1b\\cd\x1b]1337;SetMark\x07e\x1bPq?\x1b[0mf";
        let whole = scan(&[bytes]);
        assert_eq!(whole, "ab<2x6>cd\x1b]1337;SetMark\x07e\x1b[0mf");
        for at in 0..bytes.len() {
            assert_eq!(scan(&[&bytes[..at], &bytes[at..]]), whole, "split at {at}");
        }
        let single: Vec<&[u8]> = bytes.chunks(1).collect();
        assert_eq!(scan(&single), whole);
    }

    #[test]
    fn cancelled_and_oversized_images_vanish() {
        assert_eq!(scan(&[b"a\x1bPq~~\x18b"]), "ab");
        let flood = vec![b'~'; MAX_ENCODED / 2 + 1];
        assert_eq!(scan(&[b"a\x1bPq", &flood, &flood, b"\x1b\\b"]), "ab");
    }
}
