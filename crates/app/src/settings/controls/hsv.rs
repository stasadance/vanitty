//! Hue, saturation and value, which a color picker's square and rainbow use.

use vanitty_config::Color;

/// All parts are 0.0-1.0.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Hsva {
    pub hue: f32,
    pub saturation: f32,
    pub value: f32,
    pub alpha: f32,
}

impl Hsva {
    /// Takes a color. Greys have no hue and black no saturation, so those
    /// come from `last`, and the picker's knobs don't jump.
    pub fn from_color(color: &Color, last: Option<Self>) -> Self {
        let [hue, saturation, value, alpha] = color.to_hsva();
        let last = last.unwrap_or_default();
        Self {
            hue: if saturation == 0. {
                last.hue
            } else {
                hue / 360.
            },
            saturation: if value == 0. {
                last.saturation
            } else {
                saturation
            },
            value,
            alpha,
        }
    }

    pub fn to_color(self) -> Color {
        Color::from_hsva([self.hue * 360., self.saturation, self.value, self.alpha])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        for text in [
            "#ff0000",
            "#f81ce5",
            "#7b5cff",
            "#1dc121",
            "#808080",
            "#000000",
            "#12345678",
        ] {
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
