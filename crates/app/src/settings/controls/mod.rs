//! One control for each kind of setting.

mod choice;
mod color;
mod font;
mod hsv;
mod list;
mod map;
mod number;
mod padding;
mod select;
mod text;
mod toggle;

use gpui::{AnyElement, App, Window};
use vanitty_config::{Field, FieldKind};

pub use self::choice::segmented;
pub use self::color::{color_popover, color_text};
pub use self::number::{Range, slider_row, value_slider};
pub use self::select::{Badge, SelectItem, SelectOptions, select_with};
pub use self::text::{TextOptions, field_box, text_input};
use super::binding::Binding;

/// Where a control goes in its row.
pub enum Control {
    /// Right of the label.
    Beside(AnyElement),
    /// Under the label, full width.
    Below(AnyElement),
    /// Some of it right of the label and the rest under it.
    Split(AnyElement, AnyElement),
}

/// The control for a setting. `None` for kinds that are a page section of
/// their own: themes, palettes and the profile list.
pub fn control(
    field: &Field,
    binding: &Binding,
    window: &mut Window,
    cx: &mut App,
) -> Option<Control> {
    use Control::{Below, Beside, Split};
    let label = field.label;
    Some(match field.kind {
        FieldKind::Bool { inverted } => Beside(toggle::toggle(binding, label, inverted, cx)),
        FieldKind::Number { .. } => Beside(number::number(field, binding, window, cx)),
        FieldKind::Choice(options) => Beside(choice::choice(binding, label, options, window, cx)),
        FieldKind::Text {
            placeholder,
            nullable,
        } => Beside(text::setting(binding, placeholder, nullable, window, cx)),
        FieldKind::Path {
            directory,
            placeholder,
            nullable,
        } => Beside(text::path(
            binding,
            directory,
            placeholder,
            nullable,
            window,
            cx,
        )),
        FieldKind::Color { .. } => Beside(color::color_button(binding, label, window, cx)),
        FieldKind::Font { monospace } => {
            let (picker, fallbacks) = font::font(binding, label, monospace, window, cx);
            Split(picker, fallbacks)
        }
        FieldKind::FontWeight => Beside(font::weight(binding, label, window, cx)),
        FieldKind::Padding => Below(padding::padding(binding, window, cx)),
        FieldKind::StringList => Below(list::string_list(binding, window, cx)),
        FieldKind::StringMap => Below(map::string_map(binding, window, cx)),
        FieldKind::ProfileName => Beside(select::profile_name(binding, label, window, cx)),
        FieldKind::Palette | FieldKind::Theme | FieldKind::Profiles => return None,
    })
}
