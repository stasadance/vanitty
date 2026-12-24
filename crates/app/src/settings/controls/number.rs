use std::rc::Rc;

use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FocusHandle, Hsla, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, SharedString, Styled as _, Subscription, Window, div,
    prelude::FluentBuilder as _, relative,
};
use gpui_kit::base::slider::{SliderEvent, SliderState};
use gpui_kit::base::{
    Button, NumberInput, Slider, SliderIndicator, SliderThumb, SliderTrack, StepAction,
};
use serde_json::Value;
use vanitty_config::{Field, FieldKind, NumberStyle};

use super::text::{TextOptions, text_input};
use crate::settings::binding::Binding;
use crate::settings::theme::{self, BG3, DIM, MUTED, RAIL};
use crate::settings::ui::{IconName, field_frame, icon, mono, row};
use crate::store::Store;
use crate::ui::dp;

/// What a number setting allows, from its [`FieldKind`].
#[derive(Clone, Copy)]
pub struct Range {
    pub min: f64,
    pub max: f64,
    pub step: f64,
}

impl Range {
    /// The nearest step, without float noise such as `1.1500000000000001`.
    pub fn snap(self, value: f64) -> f64 {
        let stepped = (value / self.step).round() * self.step;
        ((stepped * 10_000.).round() / 10_000.).clamp(self.min, self.max)
    }
}

pub fn number(field: &Field, binding: &Binding, window: &mut Window, cx: &mut App) -> AnyElement {
    let FieldKind::Number {
        min,
        max,
        step,
        style,
        unit,
        ..
    } = field.kind
    else {
        return div().into_any_element();
    };
    let range = Range { min, max, step };
    let unit = unit.unwrap_or_default();
    match style {
        NumberStyle::Stepper => stepper(binding, range, unit, field.label, window, cx),
        NumberStyle::Slider => {
            let (read, write) = (binding.clone(), binding.clone());
            let slider = value_slider(
                binding.id("slider"),
                field.label,
                range,
                move |cx| read.value(cx).as_f64().unwrap_or_default(),
                move |value, cx| {
                    write.set(value, cx);
                },
                window,
                cx,
            );
            let value = binding.value(cx).as_f64().unwrap_or_default();
            slider_row(slider, format!("{value}{unit}"))
        }
    }
}

type Read = Rc<dyn Fn(&App) -> f64>;

/// What's drawn on a slider's rail.
#[derive(Clone)]
pub enum Rail {
    /// A thin line, filled up to the thumb.
    Bar,
    /// Every hue, for picking one.
    Hue,
    /// From see-through to a color.
    Alpha(Rc<dyn Fn(&App) -> Hsla>),
}

/// A slider's state, kept in step with the number `read` gives.
pub struct ValueSlider {
    state: Entity<SliderState>,
    focus: FocusHandle,
    rail: Rail,
    label: &'static str,
    _subscriptions: [Subscription; 2],
}

/// A [`ValueSlider`] that hands every step of a drag to `write`, kept as
/// long as it's on screen.
pub fn value_slider(
    id: SharedString,
    label: &'static str,
    range: Range,
    read: impl Fn(&App) -> f64 + 'static,
    write: impl Fn(f64, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> Entity<ValueSlider> {
    window.use_keyed_state(id, cx, |window, cx| {
        ValueSlider::new(label, Rail::Bar, range, Rc::new(read), write, window, cx)
    })
}

impl ValueSlider {
    #[allow(clippy::cast_possible_truncation)] // slider positions
    pub fn new(
        label: &'static str,
        rail: Rail,
        range: Range,
        read: Read,
        write: impl Fn(f64, &mut App) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let first = read(cx) as f32;
        let state = cx.new(|_| {
            SliderState::new()
                .min(range.min as f32)
                .max(range.max as f32)
                .step(range.step as f32)
                .default_value(first)
        });
        let events = cx.subscribe(&state, move |_, _, event: &SliderEvent, cx| {
            if let SliderEvent::Change(value) = event {
                write(range.snap(f64::from(value.end())), cx);
            }
            cx.notify();
        });
        let store = cx.observe_global_in::<Store>(window, move |this, window, cx| {
            let value = read(cx) as f32;
            this.state.update(cx, |state, cx| {
                if (state.value().end() - value).abs() > f32::EPSILON {
                    state.set_value(value, window, cx);
                }
            });
            cx.notify();
        });
        Self {
            state,
            focus: cx.focus_handle().tab_stop(true),
            rail,
            label,
            _subscriptions: [events, store],
        }
    }

    fn thumb(&self, part: f32, cx: &App) -> SliderThumb {
        let thumb = SliderThumb::new(&self.state)
            .absolute()
            .left(relative(part))
            .size(dp(16.))
            .ml(dp(-8.))
            .rounded(dp(8.))
            .shadow(theme::small_shadow());
        match &self.rail {
            Rail::Bar => thumb.top(dp(-6.)).bg(gpui::white()),
            Rail::Hue => thumb.bg(gpui::hsla(part, 1., 0.5, 1.)),
            Rail::Alpha(color) => thumb.bg(color(cx).opacity(part)),
        }
        .when(!matches!(self.rail, Rail::Bar), |t| {
            t.top(dp(-2.)).border_2().border_color(gpui::white())
        })
    }

    fn rail(&self, part: f32, cx: &App) -> SliderIndicator {
        let rail = SliderIndicator::new(&self.state).relative().w_full();
        match &self.rail {
            Rail::Bar => rail.h(dp(4.)).rounded(dp(2.)).bg(RAIL).child(
                div()
                    .h_full()
                    .w(relative(part))
                    .rounded(dp(2.))
                    .bg(theme::brand()),
            ),
            // Gradients have two stops, so the rainbow is six of them.
            Rail::Hue => rail.h(dp(12.)).flex().children((0..6u8).map(|i| {
                let hue = |i: u8| gpui::hsla(f32::from(i) / 6., 1., 0.5, 1.);
                div()
                    .flex_1()
                    .h_full()
                    .when(i == 0, |d| d.rounded_l(dp(6.)))
                    .when(i == 5, |d| d.rounded_r(dp(6.)))
                    .bg(theme::blend(90., hue(i), hue(i + 1)))
            })),
            Rail::Alpha(color) => {
                let color = color(cx);
                rail.h(dp(12.))
                    .child(
                        div()
                            .absolute()
                            .size_full()
                            .rounded(dp(6.))
                            .bg(gpui::checkerboard(gpui::hsla(0., 0., 0.4, 1.), 4.)),
                    )
                    .child(
                        div()
                            .absolute()
                            .size_full()
                            .rounded(dp(6.))
                            .bg(theme::blend(90., color.opacity(0.), color.opacity(1.))),
                    )
            }
        }
    }
}

impl Render for ValueSlider {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let part = self.state.read(cx).percentage().end;
        Slider::new(&self.state)
            .accessibility_label(self.label)
            .track_focus(&self.focus)
            .w_full()
            .child(
                SliderTrack::new(&self.state)
                    .flex()
                    .items_center()
                    .h(dp(20.))
                    .w_full()
                    .rounded(dp(10.))
                    .cursor_pointer()
                    .child(self.rail(part, cx).child(self.thumb(part, cx).when(
                        self.focus.is_focused(window) && window.last_input_was_keyboard(),
                        |t| t.shadow(theme::ring()),
                    ))),
            )
    }
}

/// A slider with its value written next to it.
pub fn slider_row(slider: Entity<ValueSlider>, value: String) -> AnyElement {
    row()
        .gap(dp(10.))
        .child(div().w(dp(150.)).child(slider))
        .child(
            mono()
                .min_w(dp(52.))
                .text_right()
                .text_size(dp(12.))
                .child(value),
        )
        .into_any_element()
}

/// A number field between minus and plus buttons. Up and down step it too.
fn stepper(
    binding: &Binding,
    range: Range,
    unit: &'static str,
    label: &'static str,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let (read, write) = (binding.clone(), binding.clone());
    let input = text_input(
        binding.id("number"),
        TextOptions {
            right: true,
            label: label.into(),
            ..TextOptions::default()
        },
        move |cx| number_text(&read.value(cx)).into(),
        move |text, cx| {
            let digits = text.replace([',', '_', ' '], "");
            if let Ok(number) = digits.trim_end_matches(unit).parse::<f64>() {
                write.set(number_value(number), cx)
            } else {
                write.fail("Enter a number.", cx);
                false
            }
        },
        window,
        cx,
    );
    let state = input.read(cx).state().clone();
    let focused = input.read(cx).is_focused(window, cx);
    let target = binding.clone();
    let side = |button: Button, name: IconName| {
        button
            .flex()
            .items_center()
            .justify_center()
            .w(dp(26.))
            .h_full()
            .cursor_pointer()
            .hover(|s| s.bg(BG3))
            .child(icon(name, 13.).text_color(MUTED))
    };
    field_frame(focused, binding.error(cx).is_some())
        .overflow_hidden()
        .child(
            NumberInput::new(&state)
                .accessibility_label(label)
                .flex()
                .items_center()
                .h_full()
                .on_step(move |action, _, cx| {
                    let steps = match action {
                        StepAction::Increment => 1.,
                        StepAction::Decrement => -1.,
                    };
                    let value = target.value(cx).as_f64().unwrap_or_default();
                    let moved = (value + steps * range.step).clamp(range.min, range.max);
                    target.set(number_value(moved), cx);
                })
                .decrement_button(move |button| side(button, IconName::Minus))
                .increment_button(move |button| side(button, IconName::Plus))
                .input(
                    row().child(div().w(dp(54.)).child(input)).child(
                        div()
                            .pl(dp(4.))
                            .pr(dp(6.))
                            .text_size(dp(11.))
                            .text_color(DIM)
                            .child(unit),
                    ),
                ),
        )
        .into_any_element()
}

/// Whole numbers without a decimal point, as integer settings need them.
#[allow(clippy::cast_possible_truncation)] // checked to be whole and small
fn number_value(number: f64) -> Value {
    if number.fract() == 0. && number.abs() < 1e15 {
        Value::from(number as i64)
    } else {
        Value::from(number)
    }
}

fn number_text(value: &Value) -> String {
    value
        .as_f64()
        .map_or_else(String::new, |n| number_value(n).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapping() {
        let range = Range {
            min: 0.5,
            max: 3.,
            step: 0.05,
        };
        assert_eq!(range.snap(1.149_999_976).to_string(), "1.15");
        assert_eq!(range.snap(9.).to_string(), "3");
        assert_eq!(number_value(12.).to_string(), "12");
        assert_eq!(number_value(12.5).to_string(), "12.5");
        assert_eq!(number_text(&Value::from(1000.0)), "1000");
    }
}
