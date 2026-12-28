//! Draws the shown tab's panes and the dividers between them.

use std::time::Instant;

use gpui::{
    AnyElement, AppContext as _, Axis, Bounds, Context, Corners, DragMoveEvent, Empty,
    InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Point, SharedString,
    Styled as _, Window, div, prelude::FluentBuilder as _, px, relative,
};
use gpui_kit::component::resizable::resize_handle;
use gpui_kit::component::{ActiveTheme as _, InteractiveElementExt as _, window_corner_radii};

use super::Workspace;
use super::tree::{Direction, Node, PaneId, Path, Split};
use crate::colors::hsla;
use crate::store::Store;
use crate::ui::dp;

/// How strongly panes without focus show, so the active one stands out.
const INACTIVE_OPACITY: f32 = 0.45;

/// The divider after child `index` of the split at `path`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Divider {
    path: Path,
    index: usize,
}

/// How far along `bounds` a point is, from 0 to 1.
fn position_in(bounds: Bounds<Pixels>, point: Point<Pixels>, direction: Direction) -> f64 {
    let offset = point - bounds.origin;
    f64::from(match direction {
        Direction::Vertical => offset.x / bounds.size.width,
        Direction::Horizontal => offset.y / bounds.size.height,
    })
}

#[allow(clippy::cast_possible_truncation)]
fn share(size: f64) -> gpui::DefiniteLength {
    relative(size as f32)
}

impl Workspace {
    pub(super) fn render_panes(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        // Only the window's bottom corners: the title bar has the top ones.
        let corners = Corners {
            top_left: px(0.),
            top_right: px(0.),
            ..window_corner_radii(window, cx)
        };
        div().relative().flex_1().min_h_0().w_full().children(
            self.tabs
                .active()
                .map(|tab| self.render_node(&tab.root, &Path::new(), corners, cx)),
        )
    }

    /// `corners` rounds the node where it meets the window's own corners.
    fn render_node(
        &self,
        node: &Node,
        path: &Path,
        corners: Corners<Pixels>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match node {
            Node::Pane(id) => self.render_pane(id, corners, cx),
            Node::Split(split) => self.render_split(split, path, corners, cx),
        }
    }

    fn render_split(
        &self,
        split: &Split,
        path: &Path,
        corners: Corners<Pixels>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let direction = split.direction;
        let last = split.children.len() - 1;
        let mut children = Vec::with_capacity(split.children.len());
        for (index, (child, size)) in split.children.iter().zip(&split.sizes).enumerate() {
            let mut child_corners = corners;
            if direction == Direction::Vertical {
                if index > 0 {
                    child_corners.bottom_left = px(0.);
                }
                if index < last {
                    child_corners.bottom_right = px(0.);
                }
            } else if index < last {
                child_corners = Corners::default();
            }
            let mut child_path = path.clone();
            child_path.push(index);
            children.push(
                div()
                    .flex_shrink(1.)
                    .flex_basis(share(*size))
                    .min_w_0()
                    .min_h_0()
                    .overflow_hidden()
                    .child(self.render_node(child, &child_path, child_corners, cx)),
            );
        }
        let mut end = 0.;
        let dividers: Vec<_> = split.sizes[..last]
            .iter()
            .enumerate()
            .map(|(index, size)| {
                end += size;
                let divider = Divider {
                    path: path.clone(),
                    index,
                };
                Self::render_divider(divider, direction, end, cx)
            })
            .collect();
        let here = path.clone();
        div()
            .relative()
            .size_full()
            .flex()
            .when(direction == Direction::Horizontal, gpui::Styled::flex_col)
            .on_drag_move(
                cx.listener(move |this, event: &DragMoveEvent<Divider>, window, cx| {
                    let divider = event.drag(cx).clone();
                    if divider.path != here {
                        return;
                    }
                    let position = position_in(event.bounds, event.event.position, direction);
                    this.resize_split(&here, window, cx, |split| {
                        split.drag_divider(divider.index, position);
                    });
                }),
            )
            .children(children)
            .children(dividers)
            .into_any_element()
    }

    /// Dividers lie over the panes, so grabbing one just beside its line works.
    fn render_divider(
        divider: Divider,
        direction: Direction,
        position: f64,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let name = divider
            .path
            .iter()
            .chain([&divider.index])
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join("-");
        let double_clicked = divider.clone();
        let axis = match direction {
            Direction::Vertical => Axis::Horizontal,
            Direction::Horizontal => Axis::Vertical,
        };
        let handle = resize_handle(SharedString::from(format!("divider-{name}")), axis)
            .on_drag(divider, |_, _, _, cx| cx.new(|_| Empty))
            .on_double_click(cx.listener(move |this, _, window, cx| {
                this.resize_split(&double_clicked.path, window, cx, |split| {
                    split.even_divider(double_clicked.index);
                });
            }));
        div()
            .absolute()
            .map(|this| match direction {
                Direction::Vertical => this.top_0().bottom_0().left(share(position)),
                Direction::Horizontal => this.left_0().right_0().top(share(position)),
            })
            .child(handle)
    }

    pub(super) fn resize_split(
        &mut self,
        path: &Path,
        window: &Window,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Split),
    ) {
        if let Some(split) = self.tabs.active_mut().and_then(|t| t.root.split_at(path)) {
            change(split);
            self.resized_at = Instant::now();
            self.mark_dirty(window, cx);
            cx.notify();
        }
    }

    /// The pane's background is drawn here rather than by the terminal, as
    /// only the window knows which corners to round.
    fn render_pane(
        &self,
        id: &PaneId,
        corners: Corners<Pixels>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if let Some(settings) = self.settings_at(id) {
            settings.view.update(cx, |view, _| view.corners = corners);
            return settings.view.clone().into_any_element();
        }
        let Some(pane) = self.panes.get(id) else {
            return Empty.into_any_element();
        };
        let config = Store::term_config(cx, Some(&pane.profile));
        let theme = cx.theme();
        let is_active = self.tabs.active_pane() == Some(id);
        div()
            .relative()
            .size_full()
            .bg(hsla(&config.background_color))
            .rounded_bl(corners.bottom_left)
            .rounded_br(corners.bottom_right)
            .child(
                div()
                    .size_full()
                    .when(!is_active, |this| this.opacity(INACTIVE_OPACITY))
                    .child(pane.view.clone()),
            )
            .children(pane.ended.clone().map(|text| {
                div()
                    .absolute()
                    .bottom(dp(10.))
                    .left(dp(10.))
                    .right(dp(10.))
                    .flex()
                    .child(
                        div()
                            .px(dp(12.))
                            .py(dp(6.))
                            .rounded(dp(6.))
                            .bg(theme.popover)
                            .border_1()
                            .border_color(theme.border)
                            .text_color(theme.popover_foreground)
                            .child(text),
                    )
            }))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use gpui::{point, size};

    use super::*;

    #[test]
    fn measures_along_the_split() {
        let bounds = Bounds::new(point(px(100.), px(50.)), size(px(400.), px(200.)));
        let at = |direction| position_in(bounds, point(px(200.), px(150.)), direction);
        assert!((at(Direction::Vertical) - 0.25).abs() < 1e-6);
        assert!((at(Direction::Horizontal) - 0.5).abs() < 1e-6);
    }
}
