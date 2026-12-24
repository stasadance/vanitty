//! Dropdowns: gpui-kit's searchable select over a setting.

use std::rc::Rc;

use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, IntoElement, ParentElement as _,
    Render, SharedString, Styled as _, Subscription, Window, div, prelude::FluentBuilder as _,
};
use gpui_kit::base::IndexPath;
use gpui_kit::component::searchable_list::{SearchableListItem, SearchableVec};
use gpui_kit::component::select::{Select, SelectEvent, SelectState};
use gpui_kit::component::{Sizable as _, Size};
use serde_json::Value;
use vanitty_config::Profile;

use crate::settings::binding::Binding;
use crate::settings::profile_badge::{default_badge, profile_badge};
use crate::settings::theme::{DIM, LILAC, LIT, MUTED, WELL, outline};
use crate::settings::ui::row;
use crate::store::Store;
use crate::ui::dp;

/// Lists longer than this get a search field.
const SEARCH_FROM: usize = 12;

#[derive(Clone, PartialEq)]
pub enum Badge {
    /// The settings every profile starts from.
    Base,
    Profile(Box<Profile>),
}

#[derive(Clone, PartialEq)]
pub struct SelectItem {
    pub value: Value,
    pub label: SharedString,
    /// Dim text on the right.
    pub detail: SharedString,
    /// Dim text before the current item, not in the list.
    pub prefix: &'static str,
    /// Draw the label in this font.
    pub font: Option<SharedString>,
    /// Drawn before the label.
    pub badge: Option<Badge>,
}

impl SelectItem {
    pub fn new(value: impl Into<Value>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            detail: SharedString::default(),
            prefix: "",
            font: None,
            badge: None,
        }
    }

    fn content(&self) -> gpui::Div {
        row()
            .gap(dp(8.))
            .min_w_0()
            .text_size(dp(12.5))
            .font_weight(FontWeight::NORMAL)
            .children(self.badge.as_ref().map(|badge| match badge {
                Badge::Base => default_badge(18.),
                Badge::Profile(p) => profile_badge(p, 18.),
            }))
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
        let prefix = (!self.prefix.is_empty())
            .then(|| div().flex_none().text_color(MUTED).child(self.prefix));
        Some(
            row()
                .gap(dp(8.))
                .text_size(dp(12.5))
                .children(prefix)
                .child(self.content())
                .into_any_element(),
        )
    }

    fn render(&self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.content().w_full().child(
            div()
                .ml_auto()
                .text_size(dp(11.))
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

/// How a dropdown looks and what screen readers call it.
#[derive(Clone, Default)]
pub struct SelectOptions {
    pub label: &'static str,
    pub width: f32,
    /// The list's width, when it's not the dropdown's.
    pub menu_width: Option<f32>,
    /// Shown while there's no current item. Without it, a value that isn't
    /// offered, set by hand in the file, is added so it still shows.
    pub placeholder: Option<&'static str>,
    /// Stand out, for a scope other than the usual one.
    pub lit: bool,
}

struct SettingSelect {
    items: Vec<SelectItem>,
    /// The item the dropdown shows. The state's own index also follows the
    /// arrow keys in the open list.
    shown: Option<IndexPath>,
    state: Entity<SelectState<Items>>,
    options: SelectOptions,
    read: Read,
    write: Write,
    _subscriptions: [Subscription; 2],
}

impl SettingSelect {
    fn new(
        options: SelectOptions,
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
        let events = cx.subscribe(&state, |this, _, event: &SelectEvent<Items>, cx| {
            let SelectEvent::Confirm(value) = event;
            if let Some(value) = value.clone() {
                this.shown = position(&this.items, &value);
                (this.write.clone())(value, cx);
            }
            // Shows the stored value again if this one was refused.
            cx.notify();
        });
        let store = cx.observe_global_in::<Store>(window, Self::sync);
        Self {
            items,
            shown: selected,
            state,
            options,
            read,
            write,
            _subscriptions: [events, store],
        }
    }

    fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let selected = position(&self.items, &(self.read)(cx));
        if selected != self.shown {
            self.shown = selected;
            self.state.update(cx, |state, cx| {
                state.set_selected_index(selected, window, cx);
            });
        }
    }

    /// Takes a changed list, such as after a profile was renamed.
    fn set_items(&mut self, items: Vec<SelectItem>, window: &mut Window, cx: &mut Context<Self>) {
        if self.items != items {
            self.items.clone_from(&items);
            self.state.update(cx, |state, cx| {
                state.set_items(Items::new(items), window, cx);
            });
            self.shown = None;
        }
        self.sync(window, cx);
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
        let options = &self.options;
        Select::new(&self.state)
            .with_size(Size::Small)
            .accessibility_label(options.label)
            .menu_max_h(dp(300.))
            .when_some(options.menu_width, |s, width| s.menu_width(dp(width)))
            .when_some(options.placeholder, Select::placeholder)
            .search_placeholder("Search")
            .bg(WELL)
            .h(dp(28.))
            .text_size(dp(12.5))
            .pl(dp(10.))
            .pr(dp(8.))
            .rounded(dp(7.))
            .when(options.lit, |s| {
                s.bg(LIT[0])
                    .border_color(LIT[1])
                    .shadow(outline(LILAC.alpha(0.12), 3.))
            })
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
        SelectOptions {
            label,
            width,
            ..SelectOptions::default()
        },
        items,
        move |cx| read.value(cx),
        move |value, cx| {
            write.set(value, cx);
        },
        window,
        cx,
    )
}

/// A dropdown over anything.
pub fn select_with(
    id: SharedString,
    options: SelectOptions,
    mut items: Vec<SelectItem>,
    read: impl Fn(&App) -> Value + 'static,
    write: impl Fn(Value, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let value = read(cx);
    if options.placeholder.is_none() && position(&items, &value).is_none() {
        let text = value
            .as_str()
            .map_or_else(|| value.to_string(), str::to_owned);
        items.insert(0, SelectItem::new(value, text));
    }
    let width = dp(options.width);
    let (read, write): (Read, Write) = (Rc::new(read), Rc::new(write));
    let initial = (options.clone(), items.clone(), read.clone(), write.clone());
    let select = window.use_keyed_state(id, cx, |window, cx| {
        let (options, items, read, write) = initial;
        SettingSelect::new(options, items, read, write, window, cx)
    });
    select.update(cx, |select, cx| {
        select.options = options;
        select.read = read;
        select.write = write;
        select.set_items(items, window, cx);
    });
    div().flex_none().w(width).child(select).into_any_element()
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
            badge: Some(Badge::Profile(Box::new(p.clone()))),
            ..SelectItem::new(p.name.clone(), p.name.clone())
        })
        .collect();
    select(binding, label, items, 190., window, cx)
}
