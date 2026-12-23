//! Maps terminal colors to GPUI colors using the user's palette.

use gpui::{Hsla, Rgba};
use vanitty_config::{Color, TermConfig};
use vanitty_term::alacritty_terminal::term::color::Colors;
use vanitty_term::alacritty_terminal::vte::ansi::{Color as AnsiColor, NamedColor, Rgb};

pub fn hsla(color: &Color) -> Hsla {
    let [r, g, b, a] = color.to_f32();
    Rgba { r, g, b, a }.into()
}

fn rgb(rgb: Rgb) -> Hsla {
    Rgba {
        r: f32::from(rgb.r) / 255.,
        g: f32::from(rgb.g) / 255.,
        b: f32::from(rgb.b) / 255.,
        a: 1.,
    }
    .into()
}

fn to_rgb(color: Hsla) -> Rgb {
    let color = color.to_rgb();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let byte = |v: f32| (v * 255.).round() as u8;
    Rgb {
        r: byte(color.r),
        g: byte(color.g),
        b: byte(color.b),
    }
}

/// The 256-color table plus the special colors, resolved once per settings change.
#[derive(Clone)]
pub struct Palette {
    indexed: [Hsla; 256],
    pub foreground: Hsla,
    pub background: Hsla,
    pub cursor: Hsla,
    pub cursor_accent: Hsla,
    pub selection: Hsla,
    pub border: Hsla,
}

impl Palette {
    pub fn new(config: &TermConfig) -> Self {
        let mut indexed = [Hsla::default(); 256];
        for (slot, color) in indexed.iter_mut().zip(&config.colors.ansi) {
            *slot = hsla(color);
        }
        let level = |v: u8| if v == 0 { 0 } else { v * 40 + 55 };
        for i in 0..216u8 {
            indexed[16 + usize::from(i)] = rgb(Rgb {
                r: level(i / 36),
                g: level(i / 6 % 6),
                b: level(i % 6),
            });
        }
        for i in 0..24u8 {
            let v = 8 + i * 10;
            indexed[232 + usize::from(i)] = rgb(Rgb { r: v, g: v, b: v });
        }
        Self {
            indexed,
            foreground: hsla(&config.foreground_color),
            background: hsla(&config.background_color),
            cursor: hsla(&config.cursor_color),
            cursor_accent: hsla(&config.cursor_accent_color),
            selection: hsla(&config.selection_color),
            border: hsla(&config.border_color),
        }
    }

    /// Resolves a cell color; `overrides` holds colors the program set with OSC 4/10/11.
    pub fn resolve(&self, color: AnsiColor, overrides: &Colors) -> Hsla {
        match color {
            AnsiColor::Spec(spec) => rgb(spec),
            AnsiColor::Indexed(i) => {
                overrides[usize::from(i)].map_or(self.indexed[usize::from(i)], rgb)
            }
            AnsiColor::Named(name) => {
                if let Some(set) = overrides[name] {
                    return rgb(set);
                }
                self.named(name)
            }
        }
    }

    /// What programs are told a color is when they ask, by its index in
    /// [`Colors`].
    pub fn reported(&self, index: usize) -> Rgb {
        const FOREGROUND: usize = NamedColor::Foreground as usize;
        const BACKGROUND: usize = NamedColor::Background as usize;
        const CURSOR: usize = NamedColor::Cursor as usize;
        const FIRST_DIM: usize = NamedColor::DimBlack as usize;
        const LAST_DIM: usize = NamedColor::DimWhite as usize;
        to_rgb(match index {
            0..256 => self.indexed[index],
            BACKGROUND => self.background,
            CURSOR => self.cursor,
            FIRST_DIM..=LAST_DIM => dim(self.indexed[index - FIRST_DIM]),
            FOREGROUND.. => self.foreground,
        })
    }

    fn named(&self, name: NamedColor) -> Hsla {
        match name {
            NamedColor::Foreground | NamedColor::BrightForeground => self.foreground,
            NamedColor::Background => self.background,
            NamedColor::Cursor => self.cursor,
            NamedColor::DimForeground => dim(self.foreground),
            NamedColor::DimBlack
            | NamedColor::DimRed
            | NamedColor::DimGreen
            | NamedColor::DimYellow
            | NamedColor::DimBlue
            | NamedColor::DimMagenta
            | NamedColor::DimCyan
            | NamedColor::DimWhite => {
                dim(self.indexed[name as usize - NamedColor::DimBlack as usize])
            }
            other => self.indexed[(other as usize).min(15)],
        }
    }
}

pub fn dim(color: Hsla) -> Hsla {
    Hsla {
        l: color.l * 0.66,
        ..color
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_the_colors_it_draws() {
        let palette = Palette::new(&TermConfig::default());
        let hex = |index: usize| {
            let Rgb { r, g, b } = palette.reported(index);
            format!("{r:02x}{g:02x}{b:02x}")
        };
        assert_eq!(hex(1), "c51e14");
        assert_eq!(hex(16 + 36 * 5), "ff0000");
        assert_eq!(hex(255), "eeeeee");
        assert_eq!(hex(NamedColor::Foreground as usize), "ffffff");
        assert_eq!(hex(NamedColor::Background as usize), "000000");
        assert_eq!(hex(NamedColor::Cursor as usize), "f81ce5");
    }
}
