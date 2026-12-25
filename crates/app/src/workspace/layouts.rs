//! Saved layouts, on the window's side: opening the prompt and doing what it
//! asks.

use gpui::{App, AppContext as _, Context, Entity, ParentElement as _, Styled as _, Window};
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::notification::NotificationType;
use vanitty_host::layouts::{Layout, count_text};

use super::layout_picker::{LayoutMode, LayoutPicker, PickerEvent, SaveContext};
use super::{Workspace, toasts};
use crate::layouts;
use crate::store::Store;
use crate::ui::dp;

impl Workspace {
    pub(super) fn pick_layout(
        &mut self,
        mode: LayoutMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let terminals = self.terminal_tabs();
        if mode == LayoutMode::Save && terminals.is_empty() {
            toasts::info("Open a terminal to save a layout.", window, cx);
            return;
        }
        let cwd = self.active_terminal().and_then(|t| t.read(cx).cwd());
        let context = SaveContext {
            suggested: cwd
                .as_deref()
                .and_then(|p| p.file_name())
                .map_or_default(|n| n.to_string_lossy().into_owned()),
            counts: count_text(terminals.len(), terminals.panes().len()),
            opens_here: self.is_fresh(),
        };
        let picker = cx.new(|cx| LayoutPicker::new(mode, context, window, cx));
        cx.subscribe_in(&picker, window, Self::on_picker_event)
            .detach();
        let refocus = Self::refocus(cx);
        window.open_dialog(cx, move |dialog, _, _| {
            dialog
                .width(dp(520.))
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
                let undo = move |window: &mut Window, cx: &mut App| {
                    if let Err(error) = layouts::restore(layout.clone(), index, cx) {
                        toasts::error(error, window, cx);
                    }
                };
                toasts::with_action(NotificationType::Info, text, "Undo", undo, window, cx);
            }
            PickerEvent::Failed(text) => toasts::error(text.clone(), window, cx),
        }
    }

    fn save_layout(&self, name: String, window: &mut Window, cx: &mut Context<Self>) {
        let default = &Store::global(cx).resolved.default_profile;
        let layout = Layout::from_snapshot(name, &self.snapshot(cx), default);
        let text = format!("Saved layout “{}”.", layout.name);
        match layouts::save(layout, cx) {
            Ok(()) => toasts::info(text, window, cx),
            Err(error) => toasts::error(error, window, cx),
        }
    }
}
