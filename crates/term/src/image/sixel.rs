//! Sixel graphics. `icy_sixel` decodes them; this only turns away images
//! that would take too much memory or time, which it doesn't.

use icy_sixel::{BackgroundMode, DcsSettings, SixelImage};

use super::{Image, MAX_EDGE, MAX_PIXELS};

/// Most pixels painted, counting every time one is painted over.
const MAX_PAINTED: usize = MAX_PIXELS * 4;

/// Decodes the data between `ESC P … q` and the string's end. `None` when
/// nothing is drawn. Pixels no sixel sets are transparent.
pub fn decode(data: &[u8]) -> Option<Image> {
    let (width, height) = measure(data)?;
    let settings = DcsSettings::default().with_background_mode(BackgroundMode::Transparent);
    let image = SixelImage::decode_from_dcs(data, settings).ok()?;
    let row = image.width * 4;
    // The decoder rounds the height up to whole bands of six.
    let height = height.min(image.height);
    if image.width < width || height == 0 {
        return None;
    }
    let mut bgra = image.pixels;
    bgra.truncate(row * height);
    super::swap_red_and_blue(&mut bgra);
    Some(Image {
        width: u32::try_from(image.width).ok()?,
        height: u32::try_from(height).ok()?,
        bgra,
    })
}

/// The image's size: what is drawn, or the declared size when larger.
/// `None` when it is empty or over the limits.
fn measure(data: &[u8]) -> Option<(usize, usize)> {
    let (mut width, mut height) = (0usize, 0usize);
    let (mut x, mut top, mut painted) = (0usize, 0usize, 0usize);
    let mut bytes = data.iter().copied().peekable();
    let mut repeat = 1;
    while let Some(byte) = bytes.next() {
        let mut number = || {
            let mut value = 0usize;
            while let Some(digit) = bytes.next_if(u8::is_ascii_digit) {
                value = value
                    .saturating_mul(10)
                    .saturating_add((digit - b'0').into());
            }
            bytes.next_if_eq(&b';');
            value
        };
        match byte {
            b'!' => repeat = number().max(1),
            b'"' => {
                let [_, _, w, h] = [number(), number(), number(), number()];
                width = width.max(w);
                height = height.max(h);
            }
            b'$' => x = 0,
            b'-' => {
                x = 0;
                top += 6;
            }
            b'?'..=b'~' => {
                x = x.saturating_add(repeat);
                painted = painted.saturating_add(repeat.saturating_mul(6));
                repeat = 1;
                width = width.max(x);
                let bits = byte - b'?';
                height = height.max(top + 8 - bits.leading_zeros() as usize);
            }
            _ => {}
        }
        if width > MAX_EDGE as usize || height.max(top) > MAX_EDGE as usize || painted > MAX_PAINTED
        {
            return None;
        }
    }
    (width > 0 && height > 0).then_some((width, height))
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
        let declared = decode(b"\"1;1;5;8#1;2;100;0;0~").unwrap();
        assert_eq!((declared.width, declared.height), (5, 8));
    }

    #[test]
    fn hostile_images_are_refused() {
        assert!(decode(b"").is_none());
        assert!(decode(b"#1;2;3").is_none());
        assert!(decode(b"\"1;1;999999999;99999999999~").is_none());
        assert!(decode(b"!99999~").is_none());
        assert!(decode(&[&b"-".repeat(1000)[..], b"~"].concat()).is_none());
        let forever = b"!4096~$".repeat(20_000);
        assert!(decode(&forever).is_none());
    }
}
