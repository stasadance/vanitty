//! Color settings: a swatch that opens a picker.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    Anchor, AnyElement, App, AppContext as _, Bounds, Context, Div, DragMoveEvent, Empty, Entity,
    EntityId, FocusHandle, InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton,
    ParentElement as _, Pixels, Point, Render, StatefulInteractiveElement as _, Styled as _,
    Subscription, Window, div, hsla, prelude::FluentBuilder as _, px, relative,
};
use gpui_kit::base::{Button, ElementExt as _, Popover};
use vanitty_config::Color;
use vanitty_config::palette::{ANSI_LABELS, ANSI_NAMES};

use super::hsv::Hsva;
use super::number::{Rail, Range, ValueSlider};
use super::text::{TextInput, TextOptions, field_box, text_input};
use crate::settings::binding::{Binding, view};
use crate::settings::theme::{self, BORDER, BORDER2, DIM, FocusRing as _, POPUP, SOFT, WELL};
use crate::settings::ui::{caption, column, mono, pressable, row, swatch, tooltip};
use crate::store::Store;
use crate::ui::dp;

/// How a color is written: `#RRGGBB`, or `rgba()` when see-through.
pub fn color_text(color: &Color) -> String {
    let text = color.canonical();
    if color.is_opaque() {
        text.to_uppercase()
    } else {
        text
    }
}

pub fn color_button(
    binding: &Binding,
    label: &'static str,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let color = binding.color(cx);
    let trigger = Button::new(binding.id("color"))
        .accessibility_label(format!("{label}: {}", color_text(&color)))
        .flex()
        .items_center()
        .cursor_pointer()
        .focus_ring()
        .gap(dp(8.))
        .h(dp(28.))
        .pl(dp(3.))
        .pr(dp(10.))
        .rounded(dp(7.))
        .bg(WELL)
        .border_1()
        .border_color(BORDER)
        .hover(|s| s.border_color(BORDER2))
        .child(swatch(&color).size(dp(20.)).rounded(dp(5.)))
        .child(mono().text_size(dp(12.)).child(color_text(&color)));
    color_popover(binding, trigger, window, cx)
}

/// Opens the color picker for a setting when `trigger` is pressed. A right
/// click resets the color.
pub fn color_popover(
    binding: &Binding,
    trigger: Button,
    _: &mut Window,
    _: &mut App,
) -> AnyElement {
    let (target, reset) = (binding.clone(), binding.clone());
    div()
        .on_mouse_down(MouseButton::Right, move |_, _, cx| reset.reset(cx))
        .child(
            Popover::new(binding.id("popover"))
                .anchor(Anchor::TopRight)
                .offset(dp(6.))
                .trigger_with(move |open, _, _| {
                    trigger
                        .when(open, |t| t.shadow(theme::ring()))
                        .into_any_element()
                })
                .content(move |_, window, cx| {
                    window.use_keyed_state(target.id("panel"), cx, |window, cx| {
                        ColorPanel::new(target.clone(), window, cx)
                    })
                }),
        )
        .into_any_element()
}

/// The picker: a square for saturation and brightness, sliders for hue and
/// transparency, the color as text, and the palette.
struct ColorPanel {
    binding: Binding,
    hsva: Entity<Hsva>,
    square: Rc<Cell<Bounds<Pixels>>>,
    focus: FocusHandle,
    hue: Entity<ValueSlider>,
    alpha: Entity<ValueSlider>,
    text: Entity<TextInput>,
    _subscriptions: [Subscription; 2],
}

struct DragSquare(EntityId);

const UNIT: Range = Range {
    min: 0.,
    max: 1.,
    step: 0.001,
};

impl ColorPanel {
    fn new(binding: Binding, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let first = Hsva::from_color(&binding.color(cx), None);
        let hsva = cx.new(|_| first);
        // Registered before the sliders', so they read the new parts.
        let store = cx.observe_global::<Store>(|this, cx| {
            let color = this.binding.color(cx);
            this.hsva.update(cx, |hsva, cx| {
                if hsva.to_color() != color {
                    *hsva = Hsva::from_color(&color, Some(*hsva));
                    cx.notify();
                }
            });
        });
        let redraw = cx.observe(&hsva, |_, _, cx| cx.notify());
        let mut slider = |label, rail, get: fn(&Hsva) -> f32, set: fn(&mut Hsva, f32)| {
            let (read, write, binding) = (hsva.clone(), hsva.clone(), binding.clone());
            cx.new(|cx| {
                ValueSlider::new(
                    label,
                    rail,
                    UNIT,
                    Rc::new(move |cx| f64::from(get(read.read(cx)))),
                    move |value, cx| {
                        #[allow(clippy::cast_possible_truncation)] // 0-1
                        let changed = change(&write, |hsva| set(hsva, value as f32), cx);
                        store_color(&binding, changed, cx);
                    },
                    window,
                    cx,
                )
            })
        };
        let hue = slider("Hue", Rail::Hue, |c| c.hue, |c, v| c.hue = v);
        let opaque = hsva.clone();
        let alpha = slider(
            "Opacity",
            Rail::Alpha(Rc::new(move |cx| {
                crate::colors::hsla(&opaque.read(cx).to_color()).alpha(1.)
            })),
            |c| c.alpha,
            |c, v| c.alpha = v,
        );
        let (read, write) = (binding.clone(), binding.clone());
        let text = text_input(
            binding.id("hex"),
            TextOptions {
                label: "Color".into(),
                live: false,
                ..TextOptions::default()
            },
            move |cx| color_text(&read.color(cx)).into(),
            move |text, cx| {
                if let Ok(color) = text.parse::<Color>() {
                    return write.set(color.canonical(), cx);
                }
                write.fail("Enter a color such as #7B5CFF or rgba(0,0,0,0.8).", cx);
                false
            },
            window,
            cx,
        );
        Self {
            binding,
            hsva,
            square: Rc::default(),
            focus: cx.focus_handle().tab_stop(true),
            hue,
            alpha,
            text,
            _subscriptions: [store, redraw],
        }
    }

    fn pick(&self, saturation: f32, value: f32, cx: &mut App) {
        let changed = change(
            &self.hsva,
            |hsva| {
                hsva.saturation = saturation.clamp(0., 1.);
                hsva.value = value.clamp(0., 1.);
            },
            cx,
        );
        store_color(&self.binding, changed, cx);
    }

    fn pick_at(&self, position: Point<Pixels>, cx: &mut App) {
        let bounds = self.square.get();
        if bounds.size.width > px(0.) && bounds.size.height > px(0.) {
            self.pick(
                (position.x - bounds.left()) / bounds.size.width,
                1. - (position.y - bounds.top()) / bounds.size.height,
                cx,
            );
        }
    }

    fn square(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let hsva = *self.hsva.read(cx);
        let id = cx.entity_id();
        let square = self.square.clone();
        let layer = |fill| div().absolute().size_full().rounded(dp(7.)).bg(fill);
        let focused = self.focus.is_focused(window) && window.last_input_was_keyboard();
        div()
            .id("square")
            .track_focus(&self.focus)
            .relative()
            .h(dp(140.))
            .rounded(dp(7.))
            .cursor_crosshair()
            .bg(hsla(hsva.hue, 1., 0.5, 1.))
            .on_prepaint(move |bounds, _, _| square.set(bounds))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &gpui::MouseDownEvent, _, cx| {
                    this.pick_at(event.position, cx);
                }),
            )
            .on_drag(DragSquare(id), |_, _, _, cx| {
                cx.stop_propagation();
                cx.new(|_| Empty)
            })
            .on_drag_move(
                cx.listener(move |this, event: &DragMoveEvent<DragSquare>, _, cx| {
                    if event.drag(cx).0 == id {
                        this.pick_at(event.event.position, cx);
                    }
                }),
            )
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                let step = if event.keystroke.modifiers.shift {
                    0.1
                } else {
                    0.01
                };
                let (x, y) = match event.keystroke.key.as_str() {
                    "left" => (-step, 0.),
                    "right" => (step, 0.),
                    "up" => (0., step),
                    "down" => (0., -step),
                    _ => return,
                };
                cx.stop_propagation();
                let now = *this.hsva.read(cx);
                this.pick(now.saturation + x, now.value + y, cx);
            }))
            .child(layer(theme::blend(
                90.,
                hsla(0., 0., 1., 1.),
                hsla(0., 0., 1., 0.),
            )))
            .child(layer(theme::blend(
                0.,
                hsla(0., 0., 0., 1.),
                hsla(0., 0., 0., 0.),
            )))
            .child(
                div()
                    .absolute()
                    .left(relative(hsva.saturation))
                    .top(relative(1. - hsva.value))
                    .size(dp(14.))
                    .ml(dp(-7.))
                    .mt(dp(-7.))
                    .rounded(dp(7.))
                    .border_2()
                    .border_color(gpui::white())
                    .bg(crate::colors::hsla(&hsva.to_color()).alpha(1.))
                    .shadow(if focused {
                        theme::ring()
                    } else {
                        theme::small_shadow()
                    }),
            )
    }

    /// The scope's ANSI colors, for reusing one.
    fn palette(&self, cx: &App) -> Div {
        let colors = view(self.binding.scope, cx).term().colors.ansi.clone();
        let mut swatches = colors
            .into_iter()
            .enumerate()
            .map(|(i, color)| {
                let target = self.binding.clone();
                let text = color.canonical();
                pressable(ANSI_NAMES[i], ANSI_LABELS[i], move |_, _, cx| {
                    target.set(text.clone(), cx);
                })
                .flex_1()
                .rounded(dp(5.))
                .hover(|s| s.shadow(theme::outline(SOFT, 2.)))
                .tooltip(tooltip(ANSI_LABELS[i]))
                .child(swatch(&color).w_full().h(dp(20.)).rounded(dp(5.)))
                .into_any_element()
            })
            .collect::<Vec<_>>();
        let bright = swatches.split_off(8);
        column()
            .mt(dp(8.))
            .gap(dp(5.))
            .child(row().gap(dp(5.)).children(swatches))
            .child(row().gap(dp(5.)).children(bright))
    }
}

/// Changes the picked color, returning the new one if it's different.
fn change(hsva: &Entity<Hsva>, edit: impl FnOnce(&mut Hsva), cx: &mut App) -> Option<Color> {
    hsva.update(cx, |hsva, cx| {
        let before = hsva.to_color();
        edit(hsva);
        cx.notify();
        let after = hsva.to_color();
        (after != before).then_some(after)
    })
}

fn store_color(binding: &Binding, changed: Option<Color>, cx: &mut App) {
    if let Some(color) = changed {
        binding.set(color.canonical(), cx);
    }
}

impl Render for ColorPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let color = self.hsva.read(cx).to_color();
        let error = self.binding.error(cx);
        column()
            .w(dp(244.))
            .p(dp(12.))
            .bg(POPUP)
            .border_1()
            .border_color(BORDER2)
            .rounded(dp(10.))
            .shadow(theme::popup_shadow())
            .child(self.square(window, cx))
            .child(div().mt(dp(8.)).child(self.hue.clone()))
            .child(div().mt(dp(2.)).child(self.alpha.clone()))
            .child(
                row()
                    .mt(dp(8.))
                    .gap(dp(8.))
                    .child(swatch(&color).size(dp(28.)).rounded(dp(7.)))
                    .child(field_box(&self.text, error.is_some(), None, window, cx)),
            )
            .children(error.map(|e| {
                div()
                    .mt(dp(6.))
                    .text_size(dp(11.5))
                    .text_color(theme::DANGER)
                    .child(e)
            }))
            .child(caption("Palette").mt(dp(12.)).text_color(DIM))
            .child(self.palette(cx))
    }
}
