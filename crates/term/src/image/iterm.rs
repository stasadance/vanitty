//! iTerm2's inline images: `OSC 1337 ; File = key=value;… : base64`.

use std::io::Cursor;

use base64::Engine as _;
use base64::alphabet::STANDARD;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use image::{DynamicImage, ImageDecoder as _, ImageReader, Limits, imageops};

use super::{Image, MAX_EDGE, MAX_PIXELS};
use crate::session::Size;

const BASE64: GeneralPurpose = GeneralPurpose::new(
    &STANDARD,
    GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent),
);

/// How big one side should be: `auto`, `N` cells, `Npx` or `N%`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
enum Length {
    #[default]
    Auto,
    Cells(u32),
    Pixels(u32),
    Percent(u32),
}

impl Length {
    fn parse(value: &str) -> Self {
        let number = |v: &str| v.parse().ok().filter(|n| *n > 0);
        if let Some(px) = value.strip_suffix("px") {
            number(px).map(Self::Pixels)
        } else if let Some(percent) = value.strip_suffix('%') {
            number(percent).map(Self::Percent)
        } else {
            number(value).map(Self::Cells)
        }
        .unwrap_or_default()
    }

    fn pixels(self, cell: u16, cells: u16) -> Option<u32> {
        let cell = u32::from(cell);
        let pixels = match self {
            Self::Auto => return None,
            Self::Cells(n) => n.saturating_mul(cell),
            Self::Pixels(n) => n,
            Self::Percent(n) => (cell * u32::from(cells)).saturating_mul(n.min(100)) / 100,
        };
        Some(pixels.clamp(1, MAX_EDGE))
    }
}

#[derive(Debug, PartialEq)]
struct Arguments {
    width: Length,
    height: Length,
    keep_ratio: bool,
    inline: bool,
}

fn arguments(text: &str) -> Arguments {
    let mut arguments = Arguments {
        width: Length::Auto,
        height: Length::Auto,
        keep_ratio: true,
        inline: false,
    };
    for (key, value) in text.split(';').filter_map(|pair| pair.split_once('=')) {
        match key {
            "width" => arguments.width = Length::parse(value),
            "height" => arguments.height = Length::parse(value),
            "preserveAspectRatio" => arguments.keep_ratio = value != "0",
            "inline" => arguments.inline = value == "1",
            _ => {}
        }
    }
    arguments
}

/// Fits `natural` into the asked size, no wider than the terminal.
fn target_size(natural: (u32, u32), args: &Arguments, size: Size) -> (u32, u32) {
    let ratio = |value: u32, to: u32, from: u32| {
        let scaled = u64::from(value) * u64::from(to) / u64::from(from.max(1));
        u32::try_from(scaled).unwrap_or(MAX_EDGE).clamp(1, MAX_EDGE)
    };
    let (w, h) = natural;
    let limit = (u32::from(size.cell_width) * u32::from(size.cols)).clamp(1, MAX_EDGE);
    let width = args.width.pixels(size.cell_width, size.cols);
    let height = args.height.pixels(size.cell_height, size.rows);
    let (width, height) = match (width, height) {
        (Some(width), Some(height)) if args.keep_ratio => {
            let fitted = ratio(width, h, w);
            if fitted <= height {
                (width, fitted)
            } else {
                (ratio(height, w, h), height)
            }
        }
        (Some(width), Some(height)) => (width, height),
        (Some(width), None) => (width, ratio(width, h, w)),
        (None, Some(height)) => (ratio(height, w, h), height),
        (None, None) => (w.max(1), h.max(1)),
    };
    let (width, height) = if width > limit {
        (limit, ratio(limit, height, width))
    } else {
        (width, height)
    };
    if height > MAX_EDGE {
        (ratio(MAX_EDGE, width, height), MAX_EDGE)
    } else {
        (width, height)
    }
}

/// Decodes what follows `File=`. `None` when it isn't an inline image, is
/// too large, or can't be read.
pub fn decode(data: &[u8], size: Size) -> Option<Image> {
    let colon = data.iter().position(|b| *b == b':')?;
    let args = arguments(std::str::from_utf8(&data[..colon]).ok()?);
    if !args.inline {
        return None;
    }
    let mut encoded = data[colon + 1..].to_vec();
    encoded.retain(|b| !b.is_ascii_whitespace());
    let bytes = BASE64.decode(encoded).ok()?;
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = Limits::default();
    limits.max_alloc = Some(MAX_PIXELS as u64 * 8);
    reader.limits(limits);
    let decoder = reader.into_decoder().ok()?;
    let natural = decoder.dimensions();
    // The limit above is for the file's own format, which can take less.
    if natural.0 as usize * natural.1 as usize > MAX_PIXELS {
        return None;
    }
    let picture = DynamicImage::from_decoder(decoder).ok()?;
    let (width, height) = target_size(natural, &args, size);
    let pixels = if (width, height) == natural {
        picture.into_rgba8()
    } else {
        imageops::resize(
            &picture.into_rgba8(),
            width,
            height,
            imageops::FilterType::Triangle,
        )
    };
    let mut bgra = pixels.into_raw();
    super::swap_red_and_blue(&mut bgra);
    Some(Image {
        width,
        height,
        bgra,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: Size = Size {
        cols: 80,
        rows: 24,
        cell_width: 10,
        cell_height: 20,
    };

    fn png(width: u32, height: u32) -> String {
        let mut bytes = Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(width, height, image::Rgba([255, 0, 10, 255]))
            .write_to(&mut bytes, image::ImageFormat::Png)
            .unwrap();
        BASE64.encode(bytes.into_inner())
    }

    #[test]
    fn decodes_inline_pictures_only() {
        let png = png(4, 2);
        let image = decode(format!("name=eA==;inline=1:{png}").as_bytes(), SIZE).unwrap();
        assert_eq!((image.width, image.height), (4, 2));
        assert_eq!(image.bgra[..4], [10, 0, 255, 255]);
        assert_eq!(decode(format!("name=eA==:{png}").as_bytes(), SIZE), None);
        assert_eq!(decode(b"inline=1:bm90IGEgcGljdHVyZQ==", SIZE), None);
        // Small as a file and in its own format, but not as RGBA.
        let mut bytes = Cursor::new(Vec::new());
        image::GrayImage::new(8192, 4096)
            .write_to(&mut bytes, image::ImageFormat::Png)
            .unwrap();
        let huge = BASE64.encode(bytes.into_inner());
        assert_eq!(decode(format!("inline=1:{huge}").as_bytes(), SIZE), None);
    }

    #[test]
    fn sizes() {
        let fit = |text: &str, natural| target_size(natural, &arguments(text), SIZE);
        assert_eq!(fit("", (100, 50)), (100, 50));
        assert_eq!(fit("width=20", (100, 50)), (200, 100));
        assert_eq!(fit("height=50%", (100, 50)), (480, 240));
        assert_eq!(fit("width=20;height=2", (100, 50)), (80, 40));
        assert_eq!(
            fit("width=30px;height=2;preserveAspectRatio=0", (100, 50)),
            (30, 40)
        );
        // Wider than the terminal.
        assert_eq!(fit("", (1600, 400)), (800, 200));
        assert_eq!(fit("", (100, 100_000)), (4, 4096));
    }
}
