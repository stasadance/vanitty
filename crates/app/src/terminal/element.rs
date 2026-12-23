//! The element that lays the grid out, draws it and passes on the mouse.

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    App, Bounds, Context, CursorStyle, DispatchPhase, Element, ElementId, ElementInputHandler,
    Entity, GlobalElementId, Hitbox, HitboxBehavior, InspectorElementId, LayoutId, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, RenderImage, ScrollEvent, Style, Window, px, relative,
};
use vanitty_term::Size;
use vanitty_term::image::ImageId;

use super::frame::{self, Frame, Span};
use super::glyphs::RowShapes;
use super::metrics::{Layout, Metrics};
use super::{TerminalView, paint};

/// Everything one frame draws, worked out before painting.
pub struct Drawing {
    pub layout: Layout,
    pub frame: Frame,
    pub shapes: Vec<Rc<RowShapes>>,
    pub images: HashMap<ImageId, Arc<RenderImage>>,
    /// The cells of the link under the mouse, by row.
    pub link: Vec<(usize, Span<()>)>,
    pub scrollbar: Option<Bounds<Pixels>>,
}

pub struct TerminalElement {
    view: Entity<TerminalView>,
}

impl TerminalElement {
    pub fn new(view: Entity<TerminalView>) -> Self {
        Self { view }
    }

    fn listen(&self, hitbox: &Hitbox, window: &mut Window) {
        macro_rules! on {
            (|$this:ident, $event:ident: &$ty:ty, $over:ident, $window:ident, $cx:ident| $body:expr) => {{
                let (view, hitbox) = (self.view.clone(), hitbox.clone());
                window.on_mouse_event(move |$event: &$ty, phase, $window, cx| {
                    if phase == DispatchPhase::Bubble {
                        let $over = hitbox.is_hovered($window);
                        view.update(cx, |$this, $cx| $body);
                    }
                });
            }};
        }
        on!(|this, event: &MouseDownEvent, over, window, cx| if over {
            this.mouse_down(event, window, cx);
        });
        on!(|this, event: &MouseUpEvent, over, window, cx| {
            this.mouse_up(event, over, cx);
        });
        on!(|this, event: &MouseMoveEvent, over, window, cx| {
            if this.mouse_dragged(event, cx) {
                return;
            }
            if over && event.pressed_button.is_none() {
                this.mouse_moved(event.position, event.modifiers, cx);
            } else {
                this.mouse_left(cx);
            }
        });
        on!(|this, event: &ScrollEvent, over, window, cx| if over {
            this.wheel(event, cx);
        });
    }
}

impl Element for TerminalElement {
    type RequestLayoutState = ();
    type PrepaintState = (Hitbox, Option<Drawing>);

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = relative(1.).into();
        (window.request_layout(style, None, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
        let drawing = self
            .view
            .update(cx, |view, cx| view.prepare(bounds, window, cx));
        (hitbox, drawing)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        (hitbox, drawing): &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus = self.view.read(cx).focus.clone();
        let input = ElementInputHandler::new(bounds, self.view.clone());
        window.handle_input(&focus, input, cx);
        self.listen(hitbox, window);
        let view = self.view.read(cx);
        window.set_cursor_style(view.pointer(window.modifiers(), cx), hitbox);
        if let Some(drawing) = drawing {
            let bounds = drawing.layout.bounds;
            window.with_content_mask(Some(gpui::ContentMask { bounds }), |window| {
                paint::terminal(drawing, view, window);
            });
            let composing = view.composing.clone();
            if let Some((text, cursor)) = composing.zip(drawing.frame.cursor) {
                let (palette, font) = (view.palette.clone(), view.fonts.regular().clone());
                paint::composing(&text, cursor, &drawing.layout, &palette, font, window, cx);
            }
        }
    }
}

impl TerminalView {
    /// Fits the terminal to `bounds`, starts it the first time, and copies
    /// out what to draw. `None` while there is no room for it.
    fn prepare(
        &mut self,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Drawing> {
        if bounds.size.width <= px(0.) || bounds.size.height <= px(0.) {
            return None;
        }
        let metrics = Metrics::new(&self.config, self.zoom, &self.fonts, window);
        let layout = Layout::new(bounds, self.config.padding, metrics);
        self.layout = Some(layout);
        let (cell_width, cell_height) = metrics.device_cell();
        let size = Size {
            cols: layout.columns,
            rows: layout.rows,
            cell_width,
            cell_height,
        };
        if size != self.session.size() {
            self.session.resize(size);
            // The text moved, so the link isn't where it was.
            self.leave_link(cx);
        }
        if self.run.is_waiting() {
            self.start(cx);
        }

        let search = self.search.as_ref().and_then(|search| search.compiled());
        let mut frame = Frame::new(&self.session.term().lock(), &self.palette, search);
        self.blink.wanted = self.active && frame.cursor.is_some_and(|cursor| cursor.blinking);
        if self.blink.wanted && self.blink.off {
            frame.cursor = None;
        }

        self.rows.begin(metrics);
        let shapes = frame
            .rows
            .iter()
            .map(|row| self.rows.get(&row.key, &self.fonts, &metrics, window))
            .collect();
        let ids = frame.rows.iter().flat_map(|row| &row.images);
        let ids = ids.map(|span| span.value.id);
        let images = self.images.visible(ids, &self.session, window);
        let link = self.hovered_link().map_or_else(Vec::new, |(start, end)| {
            let top = frame::point_at(frame.offset, 0, 0).line;
            let (rows, columns) = (layout.rows.into(), layout.columns.into());
            frame::rows_between(start, end, top, rows, columns)
                .map(|(row, columns)| (row, Span { columns, value: () }))
                .collect()
        });
        Some(Drawing {
            scrollbar: self.scrollbar(&layout, frame.history, frame.offset),
            layout,
            frame,
            shapes,
            images,
            link,
        })
    }

    /// The mouse pointer over the terminal.
    fn pointer(&self, modifiers: gpui::Modifiers, cx: &App) -> CursorStyle {
        if self.has_open_link(modifiers, cx) {
            CursorStyle::PointingHand
        } else if self.scroll.is_hovered() || self.reports_mouse(modifiers) {
            CursorStyle::Arrow
        } else {
            CursorStyle::IBeam
        }
    }
}
