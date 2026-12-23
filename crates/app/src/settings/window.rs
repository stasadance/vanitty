//! The window itself: title bar, sidebar, and the page that's open.

use std::time::Duration;

use gpui::{
    AnyElement, AnyWindowHandle, App, AppContext as _, Bounds, Context, Entity, FocusHandle,
    Focusable as _, Global, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _,
    Render, ScrollHandle, StatefulInteractiveElement as _, Styled as _, Subscription, Task, Window,
    WindowBounds, WindowDecorations, WindowOptions, div, prelude::FluentBuilder as _, px, size,
};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, Root, TitleBar};
use serde_json::Value;
use vanitty_config::{Category, Field, FieldKind, Scope, Settings};

use super::binding::{Binding, Edits, view};
use super::controls::{Badge, SelectItem, SelectOptions, select_with};
use super::keybindings::KeybindingsPage;
use super::layouts::LayoutsPage;
use super::page::{Page, groups};
use super::preview::Preview;
use super::profile_badge::profile_badge;
use super::row::{RowStyle, setting_row};
use super::theme::{self, BG0, BG1, BORDER, LIT_BAR, Look, MUTED, NARROW, TEXT};
use super::ui::{Tone, button, card, column, divide, heading, medium, row, scroll_area};
use super::{fonts, gallery, migration, palette, search_field};
use crate::store::Store;

/// How long a setting stays lit after jumping to it.
const FLASH: Duration = Duration::from_millis(1400);

/// The open settings window, or that one is on its way.
struct Opened(Option<AnyWindowHandle>);

impl Global for Opened {}

/// Opens the settings window, or brings it forward.
pub fn open(cx: &mut App) {
    // A window can't be reached while it handles the key that got us here.
    cx.defer(open_now);
}

fn open_now(cx: &mut App) {
    match cx.try_global::<Opened>().map(|opened| opened.0) {
        Some(None) => return,
        Some(Some(handle)) => {
            let shown = handle.update(cx, |_, window, _| window.activate_window());
            if shown.is_ok() {
                return;
            }
        }
        None => {}
    }
    cx.set_global(Opened(None));
    // On Linux the window's shadow is part of its size.
    let edges = px(if cfg!(target_os = "linux") { 40. } else { 0. });
    let bounds = Bounds::centered(None, size(px(960.) + edges, px(660.) + edges), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(640.) + edges, px(480.) + edges)),
        window_decorations: Some(WindowDecorations::Client),
        titlebar: Some(gpui::TitlebarOptions {
            title: Some("Vanitty Settings".into()),
            ..TitleBar::title_bar_options()
        }),
        app_id: Some("dev.vanitty.terminal".into()),
        ..TitleBar::window_options()
    };
    let window = cx.open_window(options, |window, cx| {
        cx.set_global(Opened(Some(window.window_handle())));
        SettingsWindow::build(window, cx)
    });
    cx.spawn(async move |cx| {
        if let Err(error) = window.await {
            log::error!("couldn't open the settings window: {error:#}");
            cx.update(|cx| cx.remove_global::<Opened>());
        }
    })
    .detach();
}

/// The outside of the window: gpui-kit's frame, drawn in this window's look.
pub(super) struct Dressed(Entity<Root>);

impl Render for Dressed {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Look::wear(cx);
        self.0.clone()
    }
}

/// A setting to scroll to and light up.
struct Jump {
    key: &'static str,
    is_reached: bool,
    _end: Task<()>,
}

pub struct SettingsWindow {
    pub(super) page: Page,
    /// Whose settings the pages show.
    pub(super) scope: Scope,
    /// What the Profiles page edits.
    pub(super) profile: Scope,
    pub(super) search: Entity<InputState>,
    pub(super) keybindings: Entity<KeybindingsPage>,
    pub(super) layouts: Entity<LayoutsPage>,
    preview: Entity<Preview>,
    pub(super) scroll: ScrollHandle,
    jump: Option<Jump>,
    focus: FocusHandle,
    _subscriptions: [Subscription; 3],
}

impl SettingsWindow {
    /// Sets up what the window shares with the app, then the window.
    pub(super) fn build(window: &mut Window, cx: &mut App) -> Entity<Dressed> {
        Edits::clear(cx);
        Look::install(cx);
        fonts::load(cx);
        let settings = cx.new(|cx| Self::new(window, cx));
        let root = cx.new(|cx| Root::new(settings, window, cx));
        cx.new(|_| Dressed(root))
    }

    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = search_field::new("Search settings", window, cx);
        let typed = cx.subscribe(&search, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.scroll.set_offset(gpui::Point::default());
                cx.notify();
            }
        });
        let store = cx.observe_global::<Store>(|this, cx| {
            Look::install(cx);
            this.drop_missing_profiles(cx);
            cx.notify();
        });
        let edits = cx.observe_global::<Edits>(|_, cx| cx.notify());
        let default = Store::global(cx).settings.default_profile_index();
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Self {
            page: Page::ALL[0],
            scope: Scope::Default,
            profile: default.map_or(Scope::Default, Scope::Profile),
            search,
            keybindings: cx.new(|cx| KeybindingsPage::new(window, cx)),
            layouts: cx.new(|cx| LayoutsPage::new(window, cx)),
            preview: cx.new(Preview::new),
            scroll: ScrollHandle::new(),
            jump: None,
            focus,
            _subscriptions: [typed, store, edits],
        }
    }

    /// Scopes point into the profile list, which an import can shorten.
    fn drop_missing_profiles(&mut self, cx: &App) {
        let count = Store::global(cx).settings.profiles.len();
        for scope in [&mut self.scope, &mut self.profile] {
            if matches!(scope, Scope::Profile(i) if *i >= count) {
                *scope = Scope::Default;
            }
        }
    }

    pub(super) fn query(&self, cx: &App) -> String {
        self.search.read(cx).value().trim().to_owned()
    }

    /// Shows a page, dropping the search.
    pub(super) fn go(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        search_field::clear(&self.search, window, cx);
        self.keybindings.update(cx, KeybindingsPage::stop);
        self.layouts.update(cx, LayoutsPage::reload);
        self.page = page;
        self.jump = None;
        self.scroll.set_offset(gpui::Point::default());
        cx.notify();
    }

    pub(super) fn set_scope(&mut self, scope: Scope, cx: &mut Context<Self>) {
        self.scope = scope;
        cx.notify();
    }

    /// Shows a setting on its page, lit up for a moment.
    pub(super) fn go_to(
        &mut self,
        field: &'static Field,
        scope: Scope,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.go(Page::Settings(field.category), window, cx);
        self.scope = scope;
        let end = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(FLASH).await;
            // The window may be closed by now.
            let _ = this.update(cx, |this, cx| {
                this.jump = None;
                cx.notify();
            });
        });
        self.jump = Some(Jump {
            key: field.key,
            is_reached: false,
            _end: end,
        });
    }

    /// [`Self::go_to`] for callbacks that only have the app.
    pub(super) fn go_to_from_app(
        this: &gpui::WeakEntity<Self>,
        field: &'static Field,
        scope: Scope,
        cx: &mut App,
    ) {
        let Some(Opened(Some(handle))) = cx.try_global::<Opened>() else {
            return;
        };
        // Only fails when the window is gone.
        let _ = handle.clone().update(cx, |_, window, cx| {
            this.update(cx, |this, cx| this.go_to(field, scope, window, cx))
        });
    }

    /// Shows the import card, at the end of its page.
    pub(super) fn go_to_migration(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.go(Page::Settings(Category::Session), window, cx);
        self.scroll.scroll_to_bottom();
    }

    /// Wraps a setting so jumping to it scrolls it into the middle.
    fn landing(&self, key: &'static str, child: AnyElement, cx: &Context<Self>) -> AnyElement {
        let is_target = self
            .jump
            .as_ref()
            .is_some_and(|jump| jump.key == key && !jump.is_reached);
        if !is_target {
            return child;
        }
        let this = cx.entity().downgrade();
        let scroll = self.scroll.clone();
        div()
            .child(child)
            .on_children_prepainted(move |bounds, window, cx| {
                let Some(bounds) = bounds.first() else {
                    return;
                };
                let mut offset = scroll.offset();
                offset.y += scroll.bounds().center().y - bounds.center().y;
                offset.y = offset.y.clamp(-scroll.max_offset().y, px(0.));
                scroll.set_offset(offset);
                let this = this.clone();
                window.defer(cx, move |_, cx| {
                    // Only fails when the window is gone.
                    let _ = this.update(cx, |this, cx| {
                        if let Some(jump) = &mut this.jump {
                            jump.is_reached = true;
                        }
                        cx.notify();
                    });
                });
            })
            .into_any_element()
    }

    /// Esc drops the search, then closes the window. Ctrl+F searches.
    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let stroke = &event.keystroke;
        let is_plain = !stroke.modifiers.modified();
        match stroke.key.as_str() {
            "escape" if is_plain => {
                cx.stop_propagation();
                if !search_field::clear(&self.search, window, cx) {
                    window.remove_window();
                }
            }
            "f" if stroke.modifiers.secondary(cx) => {
                cx.stop_propagation();
                self.focus_search(window, cx);
            }
            "w" if stroke.modifiers.secondary(cx) => window.remove_window(),
            _ => {}
        }
    }

    pub(super) fn focus_search(&self, window: &mut Window, cx: &mut Context<Self>) {
        let focus = self.search.focus_handle(cx);
        window.focus(&focus, cx);
    }

    /// Picks whose settings to edit.
    pub(super) fn scope_switch(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        const PREFIX: &str = "Scope";
        let settings = &Store::global(cx).settings;
        let base = SelectItem {
            badge: Some(Badge::Base),
            detail: "all profiles".into(),
            prefix: PREFIX,
            ..SelectItem::new(Value::Null, "Default")
        };
        let profiles = settings.profiles.iter().enumerate().map(|(i, profile)| {
            let count = Settings::overrides_of(profile).count();
            SelectItem {
                badge: Some(Badge::Profile(profile.clone())),
                prefix: PREFIX,
                detail: match count {
                    0 => "".into(),
                    1 => "1 override".into(),
                    n => format!("{n} overrides").into(),
                },
                ..SelectItem::new(i, profile.name.clone())
            }
        });
        let items = std::iter::once(base).chain(profiles).collect();
        let this = cx.entity().downgrade();
        let scope = self.scope;
        select_with(
            "scope".into(),
            SelectOptions {
                label: "Edit settings for",
                width: 190.,
                menu_width: Some(250.),
                lit: scope != Scope::Default,
                ..SelectOptions::default()
            },
            items,
            move |_| scope_value(scope),
            move |value, cx| {
                let scope = scope_of(&value);
                // Only fails when the window is gone.
                let _ = this.update(cx, |this, cx| this.set_scope(scope, cx));
            },
            window,
            cx,
        )
    }

    fn header(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let query = self.query(cx);
        let info = self.page.info();
        let (title, subtitle, is_scoped) = if query.is_empty() {
            (info.title, info.subtitle.to_owned(), info.scoped)
        } else {
            let count: usize = self
                .hits(&query, cx)
                .iter()
                .map(super::search::Hits::count)
                .sum();
            let results = if count == 1 { "result" } else { "results" };
            ("Search", format!("{count} {results} for “{query}”"), true)
        };
        row()
            .flex_none()
            .gap(px(12.))
            .pt(px(16.))
            .pb(px(12.))
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_size(px(18.))
                            .line_height(px(22.))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .child(
                        div()
                            .mt(px(2.))
                            .text_size(px(12.))
                            .text_color(MUTED)
                            .truncate()
                            .child(subtitle),
                    ),
            )
            .when(is_scoped, |d| d.child(self.scope_switch(window, cx)))
            .into_any_element()
    }

    /// Says that changes only go to a profile.
    fn scope_bar(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Scope::Profile(index) = self.scope else {
            return None;
        };
        let profile = Store::global(cx).settings.profiles.get(index)?;
        Some(
            row()
                .flex_none()
                .mb(px(10.))
                .gap(px(10.))
                .py(px(8.))
                .pl(px(12.))
                .pr(px(10.))
                .rounded(px(9.))
                .border_1()
                .border_color(LIT_BAR)
                .bg(theme::brand_tint(90., 0.12, 0.08))
                .text_size(px(12.))
                .child(profile_badge(profile, 18.))
                .child(
                    row()
                        .flex_1()
                        .min_w_0()
                        .flex_wrap()
                        .text_color(theme::SOFT)
                        .child("Changes apply only to\u{a0}")
                        .child(medium(profile.name.clone()).text_color(TEXT))
                        .child(". Untouched settings inherit from Default."),
                )
                .child(
                    button(
                        "leave-scope",
                        Tone::Ghost,
                        None,
                        "Back to Default",
                        cx.listener(|this, _, _, cx| this.set_scope(Scope::Default, cx)),
                    )
                    .h(px(24.)),
                )
                .into_any_element(),
        )
    }

    /// The settings of a category under their headings.
    fn category_page(
        &mut self,
        category: Category,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let scope = if Page::Settings(category).info().scoped {
            self.scope
        } else {
            Scope::Default
        };
        let shown = view(scope, cx);
        let has_preview = Page::Settings(category).info().preview;
        groups(category, |field| shown.is_set(field.key))
            .into_iter()
            .enumerate()
            .map(|(i, (title, fields))| {
                let is_under_header = i == 0 && !has_preview;
                column()
                    .child(heading(title).when(is_under_header, gpui::Styled::mt_0))
                    .child(self.group(&fields, scope, window, cx))
                    .into_any_element()
            })
            .collect()
    }

    /// The card of a heading: rows, or an editor for settings that need more.
    fn group(
        &mut self,
        fields: &[&'static Field],
        scope: Scope,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if fields.iter().any(|f| f.kind == FieldKind::Profiles) {
            // It shows the rest of its group itself.
            return self.profile_editor(window, cx);
        }
        let has_palette = fields.iter().any(|f| f.kind == FieldKind::Palette);
        let mut editors = Vec::new();
        let mut rows = Vec::new();
        for &field in fields {
            let binding = Binding::new(scope, field.key);
            match field.kind {
                FieldKind::Theme => {
                    let gallery = gallery::gallery(&binding, window, cx);
                    editors.push(self.landing(field.key, gallery, cx));
                }
                FieldKind::Palette => {
                    let editor = palette::color_editor(&binding, window, cx);
                    editors.push(self.landing(field.key, editor, cx));
                }
                // The palette editor has every color.
                FieldKind::Color { .. } if has_palette => {}
                _ => {
                    let style = RowStyle {
                        flash: self.jump.as_ref().is_some_and(|j| j.key == field.key),
                        ..RowStyle::default()
                    };
                    if let Some(row) = setting_row(field, scope, style, window, cx) {
                        rows.push(self.landing(field.key, row, cx));
                    }
                }
            }
        }
        column()
            .gap(px(10.))
            .children(editors)
            .when(!rows.is_empty(), |d| d.child(card().children(divide(rows))))
            .into_any_element()
    }

    fn content(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let query = self.query(cx);
        if !query.is_empty() {
            return self.results(&query, window, cx);
        }
        match self.page {
            Page::Settings(category) => {
                let mut parts = self.category_page(category, window, cx);
                if category == Category::Session {
                    parts.push(migration::migration(window, cx));
                }
                parts
            }
            Page::Keybindings => vec![self.keybindings.clone().into_any_element()],
            Page::Layouts => vec![self.layouts.clone().into_any_element()],
        }
    }
}

fn scope_value(scope: Scope) -> Value {
    match scope {
        Scope::Default => Value::Null,
        Scope::Profile(index) => Value::from(index),
    }
}

fn scope_of(value: &Value) -> Scope {
    value
        .as_u64()
        .and_then(|index| usize::try_from(index).ok())
        .map_or(Scope::Default, Scope::Profile)
}

/// The logo: a prompt on a black screen in a gradient frame.
fn logo() -> gpui::Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(18.))
        .rounded(px(5.))
        .bg(theme::brand())
        .child(
            super::ui::mono()
                .w(px(13.))
                .h(px(11.))
                .pl(px(1.5))
                .rounded(px(2.5))
                .bg(gpui::black())
                .text_size(px(6.5))
                .line_height(px(11.))
                .font_weight(gpui::FontWeight::BOLD)
                .child(">_"),
        )
}

fn title_bar() -> TitleBar {
    TitleBar::new().h(px(40.)).bg(BG1).child(
        // Over the whole bar, so it's in the middle of the window.
        row()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .justify_center()
            .gap(px(8.))
            .text_size(px(13.))
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .child(logo())
            .child("Vanitty")
            .child(medium("Settings").text_color(MUTED)),
    )
}

impl Render for SettingsWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Without a focused control, as after deleting one, keys come here.
        if window.focused(cx).is_none() {
            window.focus(&self.focus, cx);
        }
        let is_narrow = window.viewport_size().width < NARROW;
        let edge = px(if is_narrow { 16. } else { 24. });
        let is_searching = !self.query(cx).is_empty();
        let info = self.page.info();
        let has_preview = info.preview && !is_searching;
        let has_scope = info.scoped || is_searching;
        if has_preview {
            let scope = self.scope;
            self.preview
                .update(cx, |preview, _| preview.set_scope(scope));
        }
        let header = self.header(window, cx);
        let content = self.content(window, cx);
        let main = column()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .child(
                column()
                    .flex_none()
                    .px(edge)
                    .child(header)
                    .when(has_scope, |d| d.children(self.scope_bar(cx)))
                    .when(has_preview, |d| d.child(self.preview.clone())),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(
                        scroll_area("page")
                            .size_full()
                            .track_scroll(&self.scroll)
                            .px(edge)
                            .pb(px(28.))
                            .children(content),
                    )
                    .child(gpui_kit::component::scroll::Scrollbar::vertical(
                        &self.scroll,
                    )),
            );
        column()
            .id("settings")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .size_full()
            .bg(BG0)
            .font_family(cx.theme().font_family.clone())
            .text_size(px(13.))
            .line_height(px(18.))
            .text_color(TEXT)
            .child(title_bar())
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(
                        self.sidebar(is_narrow, window, cx)
                            .border_r_1()
                            .border_color(BORDER),
                    )
                    .child(main),
            )
    }
}
