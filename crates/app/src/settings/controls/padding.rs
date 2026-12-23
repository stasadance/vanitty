use gpui::{AnyElement, App, IntoElement as _, ParentElement as _, Styled as _, Window, div, px};
use vanitty_config::Padding;

use super::choice::segmented;
use super::number::{Range, slider_row, value_slider};
use crate::settings::binding::Binding;
use crate::settings::ui::{column, description, row};

/// The sliders' range. Larger values from the file still show and apply.
const RANGE: Range = Range {
    min: 0.,
    max: 60.,
    step: 1.,
};

fn padding_of(binding: &Binding, cx: &App) -> Padding {
    binding.text(cx).parse().unwrap_or_default()
}

type Side = (
    &'static str,
    fn(&Padding) -> f64,
    fn(&mut Padding, f64),
);

const PAIRS: [Side; 2] = [
    ("Vertical", |p| p.top, |p, v| (p.top, p.bottom) = (v, v)),
    ("Horizontal", |p| p.left, |p, v| (p.left, p.right) = (v, v)),
];

const SIDES: [Side; 4] = [
    ("Top", |p| p.top, |p, v| p.top = v),
    ("Right", |p| p.right, |p, v| p.right = v),
    ("Bottom", |p| p.bottom, |p, v| p.bottom = v),
    ("Left", |p| p.left, |p, v| p.left = v),
];

fn is_symmetric(padding: Padding) -> bool {
    let same = |a: f64, b: f64| (a - b).abs() < f64::EPSILON;
    same(padding.top, padding.bottom) && same(padding.left, padding.right)
}

/// Sliders for the vertical and horizontal padding, or for each side.
pub fn padding(binding: &Binding, window: &mut Window, cx: &mut App) -> AnyElement {
    let padding = padding_of(binding, cx);
    let uneven = !is_symmetric(padding);
    let each_side = window.use_keyed_state(binding.id("sides"), cx, |_, _| uneven);
    let sides = uneven || *each_side.read(cx);
    let target = binding.clone();
    let modes = [
        ("Even", None, !sides),
        ("Each side", None, sides),
    ];
    let mode = segmented(&binding.id("mode"), &modes, move |i, cx| {
        each_side.update(cx, |sides, cx| {
            *sides = i == 1;
            cx.notify();
        });
        let padding = padding_of(&target, cx);
        if i == 0 && !is_symmetric(padding) {
            let even = Padding::symmetric(padding.top, padding.left);
            target.set(even.to_string(), cx);
        }
    });
    let shown: &[Side] = if sides { &SIDES } else { &PAIRS };
    let sliders: Vec<_> = shown
        .iter()
        .map(|&(label, get, set)| {
            let (read, write) = (binding.clone(), binding.clone());
            let slider = value_slider(
                binding.id(label),
                label,
                RANGE,
                move |cx| get(&padding_of(&read, cx)),
                move |value, cx| {
                    let mut padding = padding_of(&write, cx);
                    set(&mut padding, value);
                    write.set(padding.to_string(), cx);
                },
                window,
                cx,
            );
            row()
                .gap(px(10.))
                .child(description(label).w(px(66.)))
                .child(slider_row(slider, format!("{}px", get(&padding))))
        })
        .collect();
    row()
        .flex_wrap()
        .items_start()
        .gap(px(16.))
        .child(column().gap(px(4.)).children(sliders))
        .child(div().flex_1())
        .child(mode)
        .into_any_element()
}
