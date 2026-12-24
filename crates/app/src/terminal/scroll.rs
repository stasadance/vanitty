//! The mouse wheel and the scrollbar.

use std::time::Duration;

use gpui::{Bounds, Context, Pixels, Point, ScrollEvent, Task, point, px, size};
use vanitty_term::alacritty_terminal::grid::{Dimensions as _, Scroll};
use vanitty_term::alacritty_terminal::term::TermMode;
use vanitty_term::{Key, Modifiers, MouseAction, MouseButton, encode_key};

use super::TerminalView;
use super::metrics::Layout;
use crate::ui::dp;

/// How long the scrollbar stays after scrolling.
const LINGER: Duration = Duration::from_millis(1200);
const WIDTH: Pixels = dp(10.);
const SHORTEST: Pixels = dp(24.);

/// Movement smaller than a row, kept until it adds up to one.
#[derive(Debug, Default)]
struct Rest(Point<f32>);

impl Rest {
    /// Adds movement in cells and takes out the whole ones.
    fn take(&mut self, moved: Point<f32>) -> (i32, i32) {
        let add = |rest: &mut f32, moved: f32| {
            // Turning around starts over.
            if *rest * moved < 0. {
                *rest = 0.;
            }
            *rest += moved;
            let whole = rest.trunc();
            *rest -= whole;
            #[allow(clippy::cast_possible_truncation)]
            let whole = whole.clamp(-500., 500.) as i32;
            whole
        };
        (add(&mut self.0.x, moved.x), add(&mut self.0.y, moved.y))
    }
}

#[derive(Default)]
pub struct ScrollState {
    rest: Rest,
    hovered: bool,
    /// Where on the thumb it was grabbed.
    dragged_at: Option<Pixels>,
    /// Hides the scrollbar when done.
    lingering: Option<Task<()>>,
}

impl ScrollState {
    pub fn is_hovered(&self) -> bool {
        self.hovered
    }

    pub fn is_dragging(&self) -> bool {
        self.dragged_at.is_some()
    }
}

/// The scrollbar's thumb. `None` when there is nothing to scroll.
fn thumb(
    bounds: Bounds<Pixels>,
    rows: usize,
    history: usize,
    offset: usize,
) -> Option<Bounds<Pixels>> {
    if history == 0 {
        return None;
    }
    #[allow(clippy::cast_precision_loss)]
    let (rows, history, offset) = (rows as f32, history as f32, offset as f32);
    let track = bounds.size.height;
    let height = (track * (rows / (rows + history))).max(SHORTEST).min(track);
    let top = (track - height) * (1. - offset / history);
    Some(Bounds::new(
        point(bounds.right() - WIDTH, bounds.top() + top),
        size(WIDTH, height),
    ))
}

/// The offset that puts the thumb's top at `top`, from the track's top.
fn offset_for(top: Pixels, track: Pixels, thumb: Pixels, history: usize) -> usize {
    let free = track - thumb;
    if free <= px(0.) {
        return 0;
    }
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    let offset = ((1. - (top / free).clamp(0., 1.)) * history as f32).round() as usize;
    offset
}

impl TerminalView {
    pub(super) fn wheel(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        let Some(layout) = self.layout else {
            return;
        };
        let cell = layout.metrics.cell;
        let delta = event.delta.pixel_delta(cell.height);
        let moved = point(delta.x / cell.width, delta.y / cell.height);
        let (columns, lines) = self.scroll.rest.take(moved);
        cx.stop_propagation();
        if columns == 0 && lines == 0 {
            return;
        }
        let mode = self.mode();
        let shift = event.modifiers.shift;
        if mode.intersects(TermMode::MOUSE_MODE) && !shift {
            for (count, forward, back) in [
                (lines, MouseButton::WheelUp, MouseButton::WheelDown),
                (columns, MouseButton::WheelLeft, MouseButton::WheelRight),
            ] {
                let button = if count > 0 { forward } else { back };
                for _ in 0..count.abs() {
                    let press = MouseAction::Press(button);
                    self.report_mouse(press, event.position, event.modifiers);
                }
            }
        } else if mode.contains(TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL) && !shift {
            let key = if lines > 0 { Key::Up } else { Key::Down };
            let app_cursor = mode.contains(TermMode::APP_CURSOR);
            if let Some(press) = encode_key(&key, Modifiers::default(), app_cursor) {
                let count = usize::try_from(lines.unsigned_abs()).unwrap_or(0);
                self.session.write(press.repeat(count));
            }
        } else if lines != 0 {
            self.scroll_by(lines, cx);
            self.mouse_moved(event.position, event.modifiers, cx);
        }
    }

    pub(super) fn scroll_by(&mut self, lines: i32, cx: &mut Context<Self>) {
        self.session.scroll(Scroll::Delta(lines));
        self.show_scrollbar(cx);
        cx.notify();
    }

    fn show_scrollbar(&mut self, cx: &Context<Self>) {
        self.scroll.lingering = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(LINGER).await;
            let _ = this.update(cx, |this, cx| {
                this.scroll.lingering = None;
                cx.notify();
            });
        }));
    }

    /// The scrollbar's thumb, while it is shown.
    pub(super) fn scrollbar(
        &self,
        layout: &Layout,
        history: usize,
        offset: usize,
    ) -> Option<Bounds<Pixels>> {
        let state = &self.scroll;
        let shown = state.hovered || state.is_dragging() || state.lingering.is_some();
        shown
            .then(|| thumb(layout.bounds, layout.rows.into(), history, offset))
            .flatten()
    }

    fn current_thumb(&self) -> Option<(Bounds<Pixels>, Bounds<Pixels>, usize)> {
        let layout = self.layout?;
        let term = self.session.term().lock();
        let history = term.history_size();
        let offset = term.grid().display_offset();
        let thumb = thumb(layout.bounds, layout.rows.into(), history, offset)?;
        Some((thumb, layout.bounds, history))
    }

    /// Notes whether the mouse is over the scrollbar.
    pub(super) fn hover_scrollbar(
        &mut self,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) -> bool {
        let hovered = self.layout.is_some_and(|l| {
            l.bounds.contains(&position) && position.x >= l.bounds.right() - WIDTH
        }) && self.current_thumb().is_some();
        if hovered != self.scroll.hovered {
            self.scroll.hovered = hovered;
            cx.notify();
        }
        hovered
    }

    /// Starts dragging the scrollbar if it was pressed; a press beside the
    /// thumb moves it there first.
    pub(super) fn press_scrollbar(
        &mut self,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.hover_scrollbar(position, cx) {
            return false;
        }
        let Some((thumb, _, _)) = self.current_thumb() else {
            return false;
        };
        let grabbed = if thumb.contains(&position) {
            position.y - thumb.top()
        } else {
            thumb.size.height / 2.
        };
        self.scroll.dragged_at = Some(grabbed);
        self.drag_scrollbar(position, cx);
        true
    }

    pub(super) fn drag_scrollbar(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(grabbed) = self.scroll.dragged_at else {
            return;
        };
        let Some((thumb, track, history)) = self.current_thumb() else {
            return;
        };
        let top = position.y - grabbed - track.top();
        let target = offset_for(top, track.size.height, thumb.size.height, history);
        let current = self.session.term().lock().grid().display_offset();
        let to = i32::try_from(target).unwrap_or(i32::MAX);
        let from = i32::try_from(current).unwrap_or(i32::MAX);
        self.scroll_by(to - from, cx);
    }

    pub(super) fn release_scrollbar(&mut self) -> bool {
        self.scroll.dragged_at.take().is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_movements_add_up() {
        let mut rest = Rest::default();
        let mut take = |y: f32| rest.take(point(0., y)).1;
        assert_eq!([take(0.4), take(0.4), take(0.4)], [0, 0, 1]);
        assert_eq!(take(2.9), 3);
        // Going the other way forgets what was left.
        assert_eq!([take(-0.9), take(-0.2)], [0, -1]);
    }

    #[test]
    fn the_thumb_follows_the_offset_and_back() {
        let bounds = Bounds::new(point(px(0.), px(10.)), size(px(200.), px(400.)));
        assert_eq!(thumb(bounds, 20, 0, 0), None);
        let bottom = thumb(bounds, 20, 60, 0).unwrap();
        assert_eq!((bottom.top(), bottom.size.height), (px(310.), px(100.)));
        let top = thumb(bounds, 20, 60, 60).unwrap();
        assert_eq!(top.top(), px(10.));
        for offset in [0, 17, 60] {
            let thumb = thumb(bounds, 20, 60, offset).unwrap();
            let back = offset_for(thumb.top() - bounds.top(), px(400.), px(100.), 60);
            assert_eq!(back, offset);
        }
        assert_eq!(offset_for(px(-50.), px(400.), px(100.), 60), 60);
    }
}
