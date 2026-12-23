//! Saved layouts, on the window's side: opening the prompt and doing what it
//! asks.

use std::io;

use gpui::{App, AppContext as _, Context, Entity, ParentElement as _, Styled as _, Window, px};
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::notification::NotificationType;
use vanitty_host::layouts::{self, Layout, count_text};

use super::layout_picker::{LayoutMode, LayoutPicker, PickerEvent, SaveContext};
use super::{Workspace, toasts};
use crate::store::Store;

/// Puts `layout` in place of the one with its name, or at the end.
fn put(mut layouts: Vec<Layout>, layout: Layout) -> Vec<Layout> {
    match layouts.iter_mut().find(|l| l.name == layout.name) {
        Some(old) => *old = layout,
        None => layouts.push(layout),
    }
    layouts
}

/// Puts a deleted layout back where it was, unless its name is taken again.
fn put_back(mut layouts: Vec<Layout>, layout: Layout, index: usize) -> Vec<Layout> {
    if layouts.iter().all(|l| l.name != layout.name) {
        layouts.insert(index.min(layouts.len()), layout);
    }
    layouts
}

impl Workspace {
    pub(super) fn pick_layout(
        &mut self,
        mode: LayoutMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let cwd = self.active_terminal().and_then(|t| t.read(cx).cwd());
        let context = SaveContext {
            suggested: cwd
                .as_deref()
                .and_then(|p| p.file_name())
                .map_or_default(|n| n.to_string_lossy().into_owned()),
            counts: count_text(self.tabs.len(), self.panes.len()),
            opens_here: self.is_fresh(),
        };
        let picker = cx.new(|cx| LayoutPicker::new(mode, context, window, cx));
        cx.subscribe_in(&picker, window, Self::on_picker_event)
            .detach();
        self.picker = picker.downgrade();
        let refocus = Self::refocus(cx);
        window.open_dialog(cx, move |dialog, _, _| {
            dialog
                .width(px(520.))
                .py_0()
                .close_button(false)
                .on_close(refocus.clone())
                .content({
                    let picker = picker.clone();
                    move |content, _, _| content.p_0().child(picker.clone())
                })
        });
    }

    fn on_picker_event(
        &mut self,
        _: &Entity<LayoutPicker>,
        event: &PickerEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            PickerEvent::Close => window.close_dialog(cx),
            PickerEvent::Open(layout) => {
                window.close_dialog(cx);
                self.open_layout(layout, window, cx);
            }
            PickerEvent::Save(name) => {
                window.close_dialog(cx);
                self.save_layout(name.clone(), window, cx);
            }
            PickerEvent::Deleted(layout, index) => {
                let (layout, index) = (layout.clone(), *index);
                let text = format!("Deleted layout “{}”.", layout.name);
                let workspace = cx.weak_entity();
                let undo = move |window: &mut Window, cx: &mut App| {
                    let layout = layout.clone();
                    let _ = workspace.update(cx, |this, cx| {
                        this.change_layouts(window, cx, |all| put_back(all, layout, index));
                    });
                };
                toasts::with_action(NotificationType::Info, text, "Undo", undo, window, cx);
            }
            PickerEvent::Failed(text) => toasts::error(text.clone(), window, cx),
        }
    }

    fn save_layout(&mut self, name: String, window: &mut Window, cx: &mut Context<Self>) {
        let default = &Store::global(cx).resolved.default_profile;
        let layout = Layout::from_snapshot(name, &self.snapshot(cx), default);
        let text = format!("Saved layout “{}”.", layout.name);
        if self.change_layouts(window, cx, |all| put(all, layout)) {
            toasts::info(text, window, cx);
        }
    }

    /// Changes the saved layouts, and the open list with them.
    fn change_layouts(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        change: impl FnOnce(Vec<Layout>) -> Vec<Layout>,
    ) -> bool {
        let changed = layouts::update(Store::global(cx).dir.path(), change);
        match changed {
            Ok(layouts) => {
                let _ = self
                    .picker
                    .update(cx, |picker, cx| picker.set_layouts(layouts, cx));
                true
            }
            Err(error) => {
                toasts::error(failure(&error), window, cx);
                false
            }
        }
    }
}

/// Why the layouts couldn't be changed.
pub fn failure(error: &io::Error) -> String {
    format!("Couldn't change your layouts: {error}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(name: &str, tabs: usize) -> Layout {
        let pane = layouts::LayoutNode::Pane(layouts::LayoutPane::default());
        Layout {
            name: name.into(),
            tabs: vec![pane; tabs],
        }
    }

    fn names(layouts: &[Layout]) -> Vec<&str> {
        layouts.iter().map(|l| l.name.as_str()).collect()
    }

    #[test]
    fn saving_replaces_by_name() {
        let all = vec![layout("a", 1), layout("b", 1)];
        let all = put(all, layout("a", 3));
        assert_eq!(names(&all), ["a", "b"]);
        assert_eq!(all[0].tabs.len(), 3);
        assert_eq!(names(&put(all, layout("c", 1))), ["a", "b", "c"]);
    }

    #[test]
    fn undo_puts_a_layout_back() {
        let all = vec![layout("a", 1), layout("c", 1)];
        let all = put_back(all, layout("b", 2), 1);
        assert_eq!(names(&all), ["a", "b", "c"]);
        let all = put_back(all, layout("b", 9), 0);
        assert_eq!(all[1].tabs.len(), 2);
        assert_eq!(names(&put_back(Vec::new(), layout("z", 1), 5)), ["z"]);
    }
}
