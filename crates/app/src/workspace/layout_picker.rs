//! The prompt that names a layout to save, and the list to open, rename and
//! delete saved ones.

use gpui::{
    App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable, FontWeight,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, ScrollHandle, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, div,
    prelude::FluentBuilder as _, px,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, Sizable as _};
use vanitty_host::layouts::{self, Layout};

use super::layouts::failure;
use crate::keys::canonical_key;
use crate::store::Store;

/// What the prompt is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutMode {
    Save,
    Open,
}

/// What the prompt asks its window to do.
pub enum PickerEvent {
    Close,
    /// Save this window under a name.
    Save(String),
    Open(Layout),
    /// A layout is gone from the file; it was at this place.
    Deleted(Layout, usize),
    Failed(String),
}

/// What the prompt says about its window.
pub struct SaveContext {
    /// The name to start from.
    pub suggested: String,
    /// Such as "2 tabs, 4 panes".
    pub counts: String,
    /// Whether a layout opens in this window rather than a new one.
    pub opens_here: bool,
}

struct Rename {
    from: String,
    input: Entity<InputState>,
}

pub struct LayoutPicker {
    mode: LayoutMode,
    context: SaveContext,
    layouts: Vec<Layout>,
    /// The new layout's name when saving, a filter when opening.
    input: Entity<InputState>,
    /// Which of the listed layouts Enter opens.
    selected: usize,
    rename: Option<Rename>,
    scroll: ScrollHandle,
    _keys: Subscription,
}

impl EventEmitter<PickerEvent> for LayoutPicker {}

impl Focusable for LayoutPicker {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

/// The layouts whose name has `query` in it, in any case.
fn matching<'a>(layouts: &'a [Layout], query: &str) -> Vec<&'a Layout> {
    let query = query.trim().to_lowercase();
    layouts
        .iter()
        .filter(|l| l.name.to_lowercase().contains(&query))
        .collect()
}

impl LayoutPicker {
    pub fn new(
        mode: LayoutMode,
        context: SaveContext,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| match mode {
            LayoutMode::Save => InputState::new(window, cx)
                .placeholder("Layout name")
                .default_value(context.suggested.clone()),
            LayoutMode::Open => InputState::new(window, cx).placeholder("Search layouts"),
        });
        if mode == LayoutMode::Save {
            // Selected, so typing replaces the suggestion.
            input.update(cx, |input, cx| {
                let end = context.suggested.len();
                input.set_selected_range(0..end, cx);
            });
        }
        cx.subscribe(&input, |this, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                this.selected = 0;
                cx.notify();
            }
        })
        .detach();
        // The text field would take Enter and the arrows first.
        let this = cx.weak_entity();
        let keys = cx.intercept_keystrokes(move |event, window, cx| {
            let key = canonical_key(&event.keystroke);
            let is_done = this.update(cx, |this, cx| {
                this.is_focused(window, cx) && this.key(&key, window, cx)
            });
            if is_done.unwrap_or(false) {
                cx.stop_propagation();
            }
        });
        Self {
            _keys: keys,
            mode,
            context,
            layouts: layouts::load(Store::global(cx).dir.path()),
            input,
            selected: 0,
            rename: None,
            scroll: ScrollHandle::new(),
        }
    }

    pub fn set_layouts(&mut self, layouts: Vec<Layout>, cx: &mut Context<Self>) {
        self.layouts = layouts;
        let count = self.listed(cx).len();
        self.selected = self.selected.min(count.saturating_sub(1));
        cx.notify();
    }

    fn listed(&self, cx: &App) -> Vec<&Layout> {
        matching(&self.layouts, &self.input.read(cx).value())
    }

    fn is_focused(&self, window: &Window, cx: &App) -> bool {
        let rename = self.rename.as_ref().map(|r| r.input.focus_handle(cx));
        rename
            .unwrap_or_else(|| self.focus_handle(cx))
            .is_focused(window)
    }

    /// Handles a key before the text field does. True when it used it.
    fn key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.rename.is_some() {
            match key {
                "enter" => self.finish_rename(window, cx),
                "esc" => self.end_rename(window, cx),
                _ => return false,
            }
            return true;
        }
        match (key, self.mode) {
            ("esc", _) => cx.emit(PickerEvent::Close),
            ("enter", LayoutMode::Save) => {
                let name = self.input.read(cx).value().trim().to_owned();
                if !name.is_empty() {
                    cx.emit(PickerEvent::Save(name));
                }
            }
            ("enter", LayoutMode::Open) => self.open_selected(cx),
            ("up", LayoutMode::Open) => self.select(self.selected.saturating_sub(1), cx),
            ("down", LayoutMode::Open) => self.select(self.selected + 1, cx),
            ("delete", LayoutMode::Open) => {
                // Only once there's nothing after the cursor left to delete.
                let input = self.input.read(cx);
                if input.selected_range() != (input.value().len()..input.value().len()) {
                    return false;
                }
                self.delete_selected(cx);
            }
            _ => return false,
        }
        true
    }

    fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        self.selected = index.min(self.listed(cx).len().saturating_sub(1));
        self.scroll.scroll_to_item(self.selected);
        cx.notify();
    }

    fn selected_layout(&self, cx: &App) -> Option<Layout> {
        self.listed(cx).get(self.selected).copied().cloned()
    }

    fn open_selected(&self, cx: &mut Context<Self>) {
        if let Some(layout) = self.selected_layout(cx) {
            cx.emit(PickerEvent::Open(layout));
        }
    }

    fn change(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Vec<Layout>)) -> bool {
        let changed = layouts::update(Store::global(cx).dir.path(), |mut all| {
            change(&mut all);
            all
        });
        match changed {
            Ok(layouts) => {
                self.set_layouts(layouts, cx);
                true
            }
            Err(error) => {
                cx.emit(PickerEvent::Failed(failure(&error)));
                false
            }
        }
    }

    fn delete_selected(&mut self, cx: &mut Context<Self>) {
        let Some(layout) = self.selected_layout(cx) else {
            return;
        };
        let place = self.layouts.iter().position(|l| l.name == layout.name);
        if self.change(cx, |all| all.retain(|l| l.name != layout.name)) {
            cx.emit(PickerEvent::Deleted(layout, place.unwrap_or_default()));
        }
    }

    fn start_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(layout) = self.selected_layout(cx) else {
            return;
        };
        let from = layout.name;
        let input = cx.new(|cx| InputState::new(window, cx).default_value(from.clone()));
        input.update(cx, |input, cx| {
            input.set_selected_range(0..from.len(), cx);
        });
        cx.subscribe_in(&input, window, |this, _, event, window, cx| {
            if matches!(event, InputEvent::Blur) {
                this.finish_rename(window, cx);
            }
        })
        .detach();
        input.focus_handle(cx).focus(window, cx);
        self.rename = Some(Rename { from, input });
        cx.notify();
    }

    fn end_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.rename = None;
        self.focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    fn finish_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(rename) = self.rename.take() else {
            return;
        };
        self.end_rename(window, cx);
        let name = rename.input.read(cx).value().trim().to_owned();
        if name.is_empty() || name == rename.from {
            return;
        }
        if self.layouts.iter().any(|l| l.name == name) {
            let text = format!("There's already a layout named “{name}”.");
            cx.emit(PickerEvent::Failed(text));
            return;
        }
        self.change(cx, |all| {
            if let Some(layout) = all.iter_mut().find(|l| l.name == rename.from) {
                layout.name = name;
            }
        });
    }

    fn render_row(
        &self,
        index: usize,
        layout: &Layout,
        home: &str,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let is_selected = index == self.selected;
        let rename = self.rename.as_ref().filter(|r| r.from == layout.name);
        let button = |label: &'static str, icon: IconName| {
            Button::new(label)
                .accessibility_label(label)
                .tab_stop(false)
                .ghost()
                .xsmall()
                .icon(icon)
        };
        div()
            .id(("layout", index))
            .px(px(12.))
            .py(px(6.))
            .cursor_pointer()
            .when(is_selected, |this| this.bg(theme.list_active))
            .on_mouse_move(cx.listener(move |this, _, _, cx| {
                if this.selected != index && this.rename.is_none() {
                    this.selected = index;
                    cx.notify();
                }
            }))
            .when(rename.is_none(), |this| {
                this.on_click(cx.listener(move |this, _, _, cx| {
                    this.selected = index;
                    this.open_selected(cx);
                }))
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .min_h(px(22.))
                    .child(match rename {
                        Some(rename) => div()
                            .flex_1()
                            .child(Input::new(&rename.input).appearance(false).p_0()),
                        None => div().min_w_0().truncate().child(layout.name.clone()),
                    })
                    .when(is_selected && rename.is_none(), |this| {
                        let rename = button("Rename", IconName::Pencil).on_click(cx.listener(
                            move |this, _, window, cx| {
                                cx.stop_propagation();
                                this.selected = index;
                                this.start_rename(window, cx);
                            },
                        ));
                        let delete = button("Delete", IconName::Trash).on_click(cx.listener(
                            move |this, _, window, cx| {
                                cx.stop_propagation();
                                this.selected = index;
                                this.delete_selected(cx);
                                this.focus_handle(cx).focus(window, cx);
                            },
                        ));
                        this.child(div().flex().gap(px(2.)).child(rename).child(delete))
                    }),
            )
            .child(
                div()
                    .truncate()
                    .text_size(px(11.))
                    .text_color(theme.muted_foreground)
                    .child(layout.describe(home)),
            )
    }

    fn hint(&self, cx: &App) -> (SharedString, bool) {
        if self.mode == LayoutMode::Save {
            let name = self.input.read(cx).value();
            let name = name.trim();
            if self.layouts.iter().any(|l| l.name == name) {
                let text = format!("Enter replaces the saved layout “{name}”.");
                return (text.into(), true);
            }
            let text = format!(
                "Saves {}, with each pane's folder. Opening it starts fresh shells.",
                self.context.counts
            );
            return (text.into(), false);
        }
        let text = if self.layouts.is_empty() {
            "No saved layouts yet. Save Layout in the Shell menu saves this window's tabs and splits."
        } else if self.listed(cx).is_empty() {
            "No layouts match."
        } else if self.context.opens_here {
            "Enter opens here · Delete removes"
        } else {
            "Enter opens in a new window · Delete removes"
        };
        (text.into(), false)
    }
}

impl Render for LayoutPicker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let home = std::env::home_dir().unwrap_or_default();
        let home = home.to_string_lossy();
        let rows: Vec<_> = if self.mode == LayoutMode::Open {
            self.listed(cx)
                .into_iter()
                .enumerate()
                .map(|(index, layout)| self.render_row(index, layout, &home, cx))
                .collect()
        } else {
            Vec::new()
        };
        let (hint, is_warning) = self.hint(cx);
        let theme = cx.theme();
        div()
            .flex()
            .flex_col()
            .min_h_0()
            .child(
                div()
                    .flex_shrink_0()
                    .px(px(4.))
                    .py(px(4.))
                    .border_b_1()
                    .border_color(theme.border)
                    .child(Input::new(&self.input).appearance(false)),
            )
            .when(!rows.is_empty(), |this| {
                this.child(
                    div()
                        .id("layouts")
                        .max_h(px(320.))
                        .overflow_y_scroll()
                        .track_scroll(&self.scroll)
                        .py(px(4.))
                        .children(rows),
                )
            })
            .child(
                div()
                    .flex_shrink_0()
                    .px(px(12.))
                    .py(px(8.))
                    .text_size(px(11.))
                    .text_color(theme.muted_foreground)
                    .when(is_warning, |this| this.font_weight(FontWeight::SEMIBOLD))
                    .child(hint),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_by_name() {
        let layouts = ["Dev", "website", "API dev"].map(|name| Layout {
            name: name.into(),
            tabs: Vec::new(),
        });
        let found = |query| {
            let found = matching(&layouts, query);
            found.iter().map(|l| l.name.clone()).collect::<Vec<_>>()
        };
        assert_eq!(found(" dev "), ["Dev", "API dev"]);
        assert_eq!(found("").len(), 3);
        assert_eq!(found("zzz").len(), 0);
    }
}
