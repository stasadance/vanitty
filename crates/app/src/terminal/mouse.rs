//! The mouse: selecting, reporting to programs that ask, and clicks.

use std::time::Duration;

use gpui::{
    ClipboardItem, Context, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    Pixels, Point, Task, Window, px,
};
use vanitty_config::MacOptionSelectionMode;
use vanitty_term::alacritty_terminal::index::Side;
use vanitty_term::alacritty_terminal::selection::{Selection, SelectionType};
use vanitty_term::alacritty_terminal::term::TermMode;
use vanitty_term::{MouseAction, MouseButton as TermButton, encode_mouse, text};

use super::frame::point_at;
use super::{TerminalEvent, TerminalView};

/// How often dragging outside the terminal scrolls it.
const AUTOSCROLL: Duration = Duration::from_millis(50);

/// What the pressed button is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Press {
    #[default]
    None,
    /// Extending the selection.
    Select,
    /// The program was told, so it's told about the rest too.
    Report(TermButton),
    /// The right button, which copies or pastes when it goes up.
    QuickEdit,
}

#[derive(Default)]
pub struct MouseState {
    press: Press,
    /// Where the left button went down, until the mouse moves off it.
    click: Option<Point<Pixels>>,
    position: Point<Pixels>,
    /// The last cell reported while moving.
    reported: Option<(usize, usize)>,
    autoscroll: Option<Task<()>>,
}

fn term_button(button: MouseButton) -> Option<TermButton> {
    match button {
        MouseButton::Left => Some(TermButton::Left),
        MouseButton::Middle => Some(TermButton::Middle),
        MouseButton::Right => Some(TermButton::Right),
        MouseButton::Navigate(_) => None,
    }
}

impl TerminalView {
    /// Whether the mouse goes to the program. Shift keeps it for selecting,
    /// as does Option on macOS when set to.
    pub(super) fn reports_mouse(&self, modifiers: Modifiers) -> bool {
        let forced = cfg!(target_os = "macos")
            && modifiers.alt
            && self.config.mac_option_selection_mode == MacOptionSelectionMode::Force;
        !modifiers.shift && !forced && self.mode().intersects(TermMode::MOUSE_MODE)
    }

    /// Tells the program about a mouse event, if it asked for this kind.
    pub(super) fn report_mouse(
        &self,
        action: MouseAction,
        position: Point<Pixels>,
        modifiers: Modifiers,
    ) {
        let Some(layout) = self.layout else {
            return;
        };
        let (column, row, _) = layout.cell_at(position);
        let modifiers = super::input::modifiers(modifiers);
        if let Some(report) = encode_mouse(action, column, row, modifiers, self.mode()) {
            self.session.write(report);
        }
    }

    pub(super) fn mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus, cx);
        cx.stop_propagation();
        self.mouse.position = event.position;
        if event.button == MouseButton::Left && self.press_scrollbar(event.position, cx) {
            return;
        }
        let on_link = event.button == MouseButton::Left
            && event.modifiers.secondary(cx)
            && self.has_open_link(event.modifiers, cx);
        if !on_link && self.reports_mouse(event.modifiers) {
            if let Some(button) = term_button(event.button) {
                self.mouse.press = Press::Report(button);
                self.report_mouse(MouseAction::Press(button), event.position, event.modifiers);
            }
            return;
        }
        match event.button {
            MouseButton::Left => {
                self.mouse.click = Some(event.position);
                self.start_selection(event, cx);
            }
            MouseButton::Middle => self.paste_primary(cx),
            MouseButton::Right if self.config.quick_edit => {
                self.mouse.press = Press::QuickEdit;
            }
            MouseButton::Right => cx.emit(TerminalEvent::ContextMenu(event.position)),
            MouseButton::Navigate(_) => {}
        }
    }

    pub(super) fn mouse_up(&mut self, event: &MouseUpEvent, is_over: bool, cx: &mut Context<Self>) {
        if event.button == MouseButton::Left && self.release_scrollbar() {
            cx.notify();
            return;
        }
        match std::mem::take(&mut self.mouse.press) {
            Press::Report(button) => {
                self.mouse.reported = None;
                let release = MouseAction::Release(button);
                self.report_mouse(release, event.position, event.modifiers);
            }
            Press::Select => {
                self.mouse.autoscroll = None;
                self.selection_changed(cx);
                if self.mouse.click.take().is_some() && event.click_count == 1 {
                    self.open_link(event.modifiers, cx);
                }
            }
            Press::QuickEdit if is_over => self.quick_edit(cx),
            Press::QuickEdit | Press::None => {}
        }
    }

    /// Copies the selection and lets go of it, or pastes without one.
    fn quick_edit(&mut self, cx: &mut Context<Self>) {
        if self.copy(cx) {
            self.session.term().lock().selection = None;
            cx.notify();
        } else {
            self.paste_clipboard(cx);
        }
    }

    /// Goes on with what a pressed button started; false when none did.
    pub(super) fn mouse_dragged(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) -> bool {
        self.mouse.position = event.position;
        if self.scroll.is_dragging() {
            self.drag_scrollbar(event.position, cx);
            return true;
        }
        match self.mouse.press {
            Press::Report(button) => {
                self.report_move(Some(button), event.position, event.modifiers);
            }
            Press::Select => {
                if let Some(start) = self.mouse.click {
                    let moved = event.position - start;
                    if moved.x.abs() < px(3.) && moved.y.abs() < px(3.) {
                        return true;
                    }
                    self.mouse.click = None;
                }
                self.extend_selection(cx);
                self.autoscroll(cx);
            }
            Press::QuickEdit => {}
            Press::None => return false,
        }
        true
    }

    /// The mouse moved over the terminal, or what is under it did.
    pub(super) fn mouse_moved(
        &mut self,
        position: Point<Pixels>,
        modifiers: Modifiers,
        cx: &mut Context<Self>,
    ) {
        self.mouse.position = position;
        if self.mouse.press != Press::None || self.scroll.is_dragging() {
            return;
        }
        if self.hover_scrollbar(position, cx) {
            self.leave_link(cx);
            return;
        }
        if self.reports_mouse(modifiers) {
            self.report_move(None, position, modifiers);
        }
        self.hover_link(position, cx);
    }

    pub(super) fn mouse_left(&mut self, cx: &mut Context<Self>) {
        self.mouse.reported = None;
        self.leave_link(cx);
        self.hover_scrollbar(Point::new(px(-1.), px(-1.)), cx);
    }

    /// Reports movement once per cell.
    fn report_move(
        &mut self,
        button: Option<TermButton>,
        position: Point<Pixels>,
        modifiers: Modifiers,
    ) {
        let Some(layout) = self.layout else {
            return;
        };
        let (column, row, _) = layout.cell_at(position);
        if self.mouse.reported.replace((column, row)) != Some((column, row)) {
            self.report_mouse(MouseAction::Move(button), position, modifiers);
        }
    }

    fn start_selection(&mut self, event: &MouseDownEvent, cx: &mut Context<Self>) {
        let Some(layout) = self.layout else {
            return;
        };
        self.mouse.press = Press::Select;
        let (column, row, right) = layout.cell_at(event.position);
        let mut term = self.session.term().lock();
        let point = point_at(term.grid().display_offset(), column, row);
        let side = if right { Side::Right } else { Side::Left };
        let extends = event.modifiers.shift && event.click_count == 1;
        if let Some(selection) = term.selection.as_mut().filter(|_| extends) {
            selection.update(point, side);
        } else {
            let kind = match event.click_count {
                0 | 1 if event.modifiers.alt => SelectionType::Block,
                0 | 1 => SelectionType::Simple,
                2 => SelectionType::Semantic,
                _ => SelectionType::Lines,
            };
            term.selection = Some(Selection::new(kind, point, side));
        }
        cx.notify();
    }

    fn extend_selection(&mut self, cx: &mut Context<Self>) {
        let Some(layout) = self.layout else {
            return;
        };
        let (column, row, right) = layout.cell_at(self.mouse.position);
        let mut term = self.session.term().lock();
        let point = point_at(term.grid().display_offset(), column, row);
        let side = if right { Side::Right } else { Side::Left };
        if let Some(selection) = &mut term.selection {
            selection.update(point, side);
        }
        cx.notify();
    }

    /// Rows to scroll per step while dragging, by how far outside the grid
    /// the mouse is.
    fn overshoot(&self) -> i32 {
        let Some(layout) = self.layout else {
            return 0;
        };
        let top = layout.origin.y;
        let bottom = layout.cell_origin(0, layout.rows.into()).y;
        let y = self.mouse.position.y;
        let past = if y < top {
            top - y
        } else if y > bottom {
            bottom - y
        } else {
            return 0;
        };
        let rows = past / layout.metrics.cell.height;
        #[allow(clippy::cast_possible_truncation)]
        let rows = (rows.abs().ceil().min(10.) * rows.signum()) as i32;
        rows
    }

    fn autoscroll(&mut self, cx: &mut Context<Self>) {
        if self.overshoot() == 0 {
            self.mouse.autoscroll = None;
            return;
        }
        if self.mouse.autoscroll.is_some() {
            return;
        }
        self.mouse.autoscroll = Some(cx.spawn(async move |this, cx| {
            loop {
                let scrolled = this.update(cx, |this, cx| {
                    this.scroll_by(this.overshoot(), cx);
                    this.extend_selection(cx);
                });
                if scrolled.is_err() {
                    break;
                }
                cx.background_executor().timer(AUTOSCROLL).await;
            }
        }));
    }

    /// Shares a finished selection.
    pub(super) fn selection_changed(&mut self, cx: &mut Context<Self>) {
        let Some(text) = self.selected_text() else {
            // An empty one would still count as a selection to extend.
            self.session.term().lock().selection = None;
            return;
        };
        if self.config.copy_on_select {
            cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
        }
        #[cfg(any(target_os = "linux", target_os = "freebsd"))]
        cx.write_to_primary(ClipboardItem::new_string(text));
        cx.notify();
    }

    pub(super) fn selected_text(&self) -> Option<String> {
        text::selection_text(&self.session.term().lock())
    }

    /// Copies the selection; false when there is none.
    pub(super) fn copy(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(text) = self.selected_text() else {
            return false;
        };
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        true
    }

    pub(super) fn paste_clipboard(&mut self, cx: &mut Context<Self>) {
        let text = cx.read_from_clipboard().and_then(|item| item.text());
        self.paste_text(&text.unwrap_or_default(), cx);
    }

    fn paste_primary(&mut self, cx: &mut Context<Self>) {
        #[cfg(any(target_os = "linux", target_os = "freebsd"))]
        {
            let text = cx.read_from_primary().and_then(|item| item.text());
            self.paste_text(&text.unwrap_or_default(), cx);
        }
        #[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
        let _ = cx;
    }
}
