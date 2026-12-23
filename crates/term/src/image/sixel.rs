//! Decodes sixel graphics: each character draws six stacked pixels.

use super::{Image, MAX_EDGE, MAX_PIXELS};

/// Color registers, as many as other terminals have.
const REGISTERS: usize = 1024;
/// The VT340's first colors, as RGB percentages.
const DEFAULT_COLORS: [[u32; 3]; 16] = [
    [0, 0, 0],
    [20, 20, 80],
    [80, 13, 13],
    [20, 80, 20],
    [80, 20, 80],
    [20, 80, 80],
    [80, 80, 20],
    [53, 53, 53],
    [26, 26, 26],
    [33, 33, 60],
    [60, 26, 26],
    [33, 60, 33],
    [60, 33, 60],
    [33, 60, 60],
    [60, 60, 33],
    [80, 80, 80],
];

#[derive(Debug, Clone, Copy)]
enum Command {
    /// Picks a color register, after setting it when a color is given.
    Color(usize, Option<[u8; 4]>),
    /// Draws the six pixels in `bits`, `count` times to the right.
    Draw {
        bits: u8,
        count: u32,
    },
    CarriageReturn,
    NextBand,
    Size(u32, u32),
}

/// Reads commands from sixel data, skipping what it doesn't know.
struct Commands<'a> {
    data: &'a [u8],
    at: usize,
}

impl Commands<'_> {
    /// `1;2;3` as numbers; missing ones are 0.
    fn numbers(&mut self) -> ([u32; 5], usize) {
        let mut values = [0u32; 5];
        let mut count = 0;
        while let Some(&byte) = self.data.get(self.at) {
            match byte {
                b'0'..=b'9' => {
                    count = count.max(1);
                    if let Some(value) = values.get_mut(count - 1) {
                        *value = value
                            .saturating_mul(10)
                            .saturating_add(u32::from(byte - b'0'));
                    }
                }
                b';' => count = count.max(1) + 1,
                _ => break,
            }
            self.at += 1;
        }
        (values, count)
    }
}

impl Iterator for Commands<'_> {
    type Item = Command;

    fn next(&mut self) -> Option<Command> {
        loop {
            let byte = *self.data.get(self.at)?;
            self.at += 1;
            return Some(match byte {
                b'?'..=b'~' => Command::Draw {
                    bits: byte - b'?',
                    count: 1,
                },
                b'!' => {
                    let ([count, ..], _) = self.numbers();
                    let Some(bits @ b'?'..=b'~') = self.data.get(self.at).copied() else {
                        continue;
                    };
                    self.at += 1;
                    Command::Draw {
                        bits: bits - b'?',
                        count: count.clamp(1, MAX_EDGE),
                    }
                }
                b'#' => {
                    let ([register, space, a, b, c], count) = self.numbers();
                    let color = match (count, space) {
                        (5.., 1) => Some(from_hls(a, b, c)),
                        (5.., 2) => Some(from_percent([a, b, c])),
                        _ => None,
                    };
                    Command::Color(register as usize % REGISTERS, color)
                }
                b'"' => {
                    let ([_, _, width, height, _], _) = self.numbers();
                    Command::Size(width, height)
                }
                b'$' => Command::CarriageReturn,
                b'-' => Command::NextBand,
                _ => continue,
            });
        }
    }
}

fn from_percent(rgb: [u32; 3]) -> [u8; 4] {
    #[allow(clippy::cast_possible_truncation)]
    let [r, g, b] = rgb.map(|v| (v.min(100) * 255 / 100) as u8);
    [b, g, r, 255]
}

/// Sixel's HLS: percentages for lightness and saturation, blue at 0 degrees.
#[allow(clippy::many_single_char_names)] // the usual names in color math
fn from_hls(hue: u32, lightness: u32, saturation: u32) -> [u8; 4] {
    let l = lightness.min(100) * 10;
    let s = saturation.min(100);
    // Chroma, in thousandths.
    let c = (1000 - (2 * l).abs_diff(1000)) * s / 100;
    let h = (hue + 240) % 360;
    let x = c * (60 - (h % 120).abs_diff(60)) / 60;
    let m = l - c / 2;
    let rgb = match h / 60 {
        0 => [c, x, 0],
        1 => [x, c, 0],
        2 => [0, c, x],
        3 => [0, x, c],
        4 => [x, 0, c],
        _ => [c, 0, x],
    };
    from_percent(rgb.map(|v| (v + m) / 10))
}

/// Decodes the data between `ESC P … q` and the string's end. `None` when
/// nothing is drawn. Pixels no sixel sets are transparent.
pub fn decode(data: &[u8]) -> Option<Image> {
    let (width, height) = measure(data)?;
    let row = width as usize;
    let mut pixels = vec![[0u8; 4]; row * height as usize];
    let mut registers: Vec<[u8; 4]> = DEFAULT_COLORS.map(from_percent).to_vec();
    registers.resize(REGISTERS, [0, 0, 0, 255]);
    let mut color = registers[0];
    let (mut x, mut top) = (0usize, 0usize);
    // Overdrawing the same pixels forever would hang the terminal.
    let mut budget = MAX_PIXELS * 4;
    for command in (Commands { data, at: 0 }) {
        match command {
            Command::Color(register, new) => {
                if let Some(new) = new {
                    registers[register] = new;
                }
                color = registers[register];
            }
            Command::Draw { bits, count } => {
                let end = (x + count as usize).min(row);
                for bit in (0..6).filter(|bit| bits >> bit & 1 == 1) {
                    let line = (top + bit) * row;
                    if let Some(run) = pixels.get_mut(line + x.min(end)..line + end) {
                        run.fill(color);
                    }
                }
                x = end;
                budget = budget.checked_sub(count as usize)?;
            }
            Command::CarriageReturn => x = 0,
            Command::NextBand => {
                x = 0;
                top += 6;
            }
            Command::Size(..) => {}
        }
    }
    Some(Image {
        width,
        height,
        bgra: pixels.into_flattened(),
    })
}

/// The image's size: what is drawn, or the declared size when larger.
fn measure(data: &[u8]) -> Option<(u32, u32)> {
    let (mut width, mut height) = (0u32, 0u32);
    let (mut x, mut top) = (0u32, 0u32);
    for command in (Commands { data, at: 0 }) {
        match command {
            Command::Draw { bits, count } => {
                x = x.saturating_add(count);
                width = width.max(x);
                height = height.max(top + (8 - bits.leading_zeros()));
            }
            Command::CarriageReturn => x = 0,
            Command::NextBand => {
                x = 0;
                top = top.saturating_add(6).min(MAX_EDGE);
            }
            Command::Size(w, h) => {
                width = width.max(w);
                height = height.max(h);
            }
            Command::Color(..) => {}
        }
    }
    let size = (width.min(MAX_EDGE), height.min(MAX_EDGE));
    (size.0 > 0 && size.1 > 0).then_some(size)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: [u8; 4] = [0, 0, 255, 255];
    const CLEAR: [u8; 4] = [0; 4];

    fn pixel(image: &Image, x: u32, y: u32) -> [u8; 4] {
        let at = ((y * image.width + x) * 4) as usize;
        image.bgra[at..at + 4].try_into().unwrap()
    }

    #[test]
    fn draws_colors_repeats_and_bands() {
        // Two full-height red pixels, one empty, then a pixel in the next band.
        let image = decode(b"#1;2;100;0;0!2~?-@").unwrap();
        assert_eq!((image.width, image.height), (3, 7));
        assert_eq!(pixel(&image, 1, 5), RED);
        assert_eq!(pixel(&image, 2, 0), CLEAR);
        assert_eq!(pixel(&image, 0, 6), RED);
        assert_eq!(pixel(&image, 1, 6), CLEAR);
    }

    #[test]
    fn hls_starts_at_blue() {
        assert_eq!(from_hls(0, 50, 100), [255, 0, 0, 255]);
        assert_eq!(from_hls(120, 50, 100), RED);
        assert_eq!(from_hls(240, 50, 100), [0, 255, 0, 255]);
        assert_eq!(from_hls(77, 100, 100), [255; 4]);
    }

    #[test]
    fn hostile_sizes_are_capped() {
        let image = decode(b"\"1;1;999999999;99999999999~").unwrap();
        assert_eq!((image.width, image.height), (MAX_EDGE, MAX_EDGE));
        assert!(decode(b"").is_none());
        assert!(decode(b"#1;2;3").is_none());
        let forever = b"!4096~$".repeat(20_000);
        assert!(decode(&forever).is_none());
    }
}
