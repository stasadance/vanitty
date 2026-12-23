//! Hue, saturation and value, which a color picker's square and rainbow use.

use vanitty_config::Color;

/// All parts are 0.0-1.0.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hsva {
    pub hue: f32,
    pub saturation: f32,
    pub value: f32,
    pub alpha: f32,
}

impl Hsva {
    /// Takes a color. Greys have no hue and black no saturation, so those
    /// come from `last`, and the picker's knobs don't jump.
    #[allow(clippy::float_cmp)] // max is one of the three
    pub fn from_color(color: &Color, last: Option<Self>) -> Self {
        let [r, g, b, alpha] = color.to_f32();
        let max = r.max(g).max(b);
        let range = max - r.min(g).min(b);
        let sector = if range == 0. {
            last.map_or(0., |l| l.hue * 6.)
        } else if max == r {
            ((g - b) / range).rem_euclid(6.)
        } else if max == g {
            (b - r) / range + 2.
        } else {
            (r - g) / range + 4.
        };
        Self {
            hue: sector / 6.,
            saturation: if max == 0. {
                last.map_or(0., |l| l.saturation)
            } else {
                range / max
            },
            value: max,
            alpha,
        }
    }

    pub fn to_color(self) -> Color {
        let chroma = self.value * self.saturation;
        let sector = self.hue.rem_euclid(1.) * 6.;
        let second = chroma * (1. - (sector % 2. - 1.).abs());
        let (r, g, b) = match sector {
            s if s < 1. => (chroma, second, 0.),
            s if s < 2. => (second, chroma, 0.),
            s if s < 3. => (0., chroma, second),
            s if s < 4. => (0., second, chroma),
            s if s < 5. => (second, 0., chroma),
            _ => (chroma, 0., second),
        };
        let low = self.value - chroma;
        Color::rgba8(
            byte(r + low),
            byte(g + low),
            byte(b + low),
            byte(self.alpha),
        )
    }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // clamped
fn byte(part: f32) -> u8 {
    (part.clamp(0., 1.) * 255.).round() as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        for text in ["#ff0000", "#f81ce5", "#7b5cff", "#1dc121", "#808080", "#000000", "#12345678"]
        {
            let color: Color = text.parse().unwrap();
            assert_eq!(Hsva::from_color(&color, None).to_color(), color, "{text}");
        }
    }

    #[test]
    fn greys_keep_the_last_hue() {
        let violet = Hsva::from_color(&Color::rgb(123, 92, 255), None);
        let black = Hsva::from_color(&Color::rgb(0, 0, 0), Some(violet));
        assert!((black.hue - violet.hue).abs() < f32::EPSILON);
        assert!((black.saturation - violet.saturation).abs() < f32::EPSILON);
    }
}
