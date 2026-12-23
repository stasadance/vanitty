//! Dropdowns: gpui-kit's searchable select over a setting.

use std::rc::Rc;

use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, IntoElement, ParentElement as _,
    Render, SharedString, Styled as _, Subscription, Window, div, prelude::FluentBuilder as _, px,
};
use gpui_kit::base::IndexPath;
use gpui_kit::component::searchable_list::{SearchableListItem, SearchableVec};
use gpui_kit::component::select::{Select, SelectEvent, SelectState};
use gpui_kit::component::{Sizable as _, Size};
use serde_json::Value;

use crate::settings::binding::Binding;
use crate::settings::profile_badge::profile_badge;
use crate::settings::theme::{BG0, DIM};
use crate::settings::ui::row;
use crate::store::Store;

/// Lists longer than this get a search field.
const SEARCH_FROM: usize = 12;

#[derive(Clone, PartialEq)]
pub struct SelectItem {
    value: Value,
    label: SharedString,
    /// Dim text on the right.
    pub detail: SharedString,
    /// Draw the label in this font.
    pub font: Option<SharedString>,
    /// A profile to show the icon of.
    pub profile: Option<vanitty_config::Profile>,
}

impl SelectItem {
    pub fn new(value: impl Into<Value>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            detail: SharedString::default(),
            font: None,
            profile: None,
        }
    }

    fn content(&self) -> gpui::Div {
        row()
            .gap(px(8.))
            .min_w_0()
            .text_size(px(12.5))
            .font_weight(FontWeight::NORMAL)
            .when_some(self.profile.as_ref(), |d, p| {
                d.child(profile_badge(p, 18.))
            })
            .child(
                div()
                    .truncate()
                    .when_some(self.font.clone(), gpui::Styled::font_family)
                    .child(self.label.clone()),
            )
    }
}

impl SearchableListItem for SelectItem {
    type Value = Value;

    fn title(&self) -> SharedString {
        self.label.clone()
    }

    fn display_title(&self) -> Option<AnyElement> {
        Some(self.content().into_any_element())
    }

    fn render(&self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.content().flex_1().child(
            div()
                .ml_auto()
                .text_size(px(11.))
                .text_color(DIM)
                .child(self.detail.clone()),
        )
    }

    fn value(&self) -> &Value {
        &self.value
    }
}

type Items = SearchableVec<SelectItem>;

type Read = Rc<dyn Fn(&App) -> Value>;
type Write = Rc<dyn Fn(Value, &mut App)>;

struct SettingSelect {
    items: Vec<SelectItem>,
    state: Entity<SelectState<Items>>,
    label: &'static str,
    read: Read,
    _subscriptions: [Subscription; 2],
}

impl SettingSelect {
    fn new(
        label: &'static str,
        items: Vec<SelectItem>,
        read: Read,
        write: Write,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let selected = position(&items, &read(cx));
        let state = cx.new(|cx| {
            SelectState::new(Items::new(items.clone()), selected, window, cx)
                .searchable(items.len() > SEARCH_FROM)
        });
        let events = cx.subscribe(&state, move |_, _, event: &SelectEvent<Items>, cx| {
            let SelectEvent::Confirm(value) = event;
            if let Some(value) = value.clone() {
                write(value, cx);
            }
        });
        let store = cx.observe_global_in::<Store>(window, Self::sync);
        Self {
            items,
            state,
            label,
            read,
            _subscriptions: [events, store],
        }
    }

    fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let selected = position(&self.items, &(self.read)(cx));
        self.state.update(cx, |state, cx| {
            state.set_selected_index(selected, window, cx);
        });
    }

    /// Takes a changed list, such as after a profile was renamed.
    fn set_items(&mut self, items: Vec<SelectItem>, window: &mut Window, cx: &mut Context<Self>) {
        if self.items != items {
            self.items.clone_from(&items);
            self.state.update(cx, |state, cx| {
                state.set_items(Items::new(items), window, cx);
            });
            self.sync(window, cx);
        }
    }
}

fn position(items: &[SelectItem], value: &Value) -> Option<IndexPath> {
    items
        .iter()
        .position(|item| item.value == *value)
        .map(IndexPath::new)
}

impl Render for SettingSelect {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Select::new(&self.state)
            .with_size(Size::Small)
            .accessibility_label(self.label)
            .menu_max_h(px(300.))
            .search_placeholder("Search")
            .bg(BG0)
            .h(px(28.))
            .pl(px(10.))
            .pr(px(8.))
            .rounded(px(7.))
    }
}

/// A dropdown of values for a setting.
pub fn select(
    binding: &Binding,
    label: &'static str,
    items: Vec<SelectItem>,
    width: f32,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let (read, write) = (binding.clone(), binding.clone());
    select_with(
        binding.id("select"),
        label,
        items,
        width,
        move |cx| read.value(cx),
        move |value, cx| {
            write.set(value, cx);
        },
        window,
        cx,
    )
}

/// A dropdown over anything. A value that isn't offered, set by hand in the
/// file, is added so it still shows.
#[allow(clippy::too_many_arguments)]
pub fn select_with(
    id: SharedString,
    label: &'static str,
    mut items: Vec<SelectItem>,
    width: f32,
    read: impl Fn(&App) -> Value + 'static,
    write: impl Fn(Value, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let value = read(cx);
    if position(&items, &value).is_none() {
        let text = value
            .as_str()
            .map_or_else(|| value.to_string(), str::to_owned);
        items.insert(0, SelectItem::new(value, text));
    }
    let initial = items.clone();
    let select = window.use_keyed_state(id, cx, |window, cx| {
        SettingSelect::new(label, initial, Rc::new(read), Rc::new(write), window, cx)
    });
    select.update(cx, |select, cx| select.set_items(items, window, cx));
    div().w(px(width)).child(select).into_any_element()
}

/// Every profile by name, including shells found on this computer.
pub fn profile_name(
    binding: &Binding,
    label: &'static str,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let items = Store::global(cx)
        .resolved
        .profiles
        .iter()
        .map(|p| SelectItem {
            profile: Some(p.clone()),
            ..SelectItem::new(p.name.clone(), p.name.clone())
        })
        .collect();
    select(binding, label, items, 190., window, cx)
}
