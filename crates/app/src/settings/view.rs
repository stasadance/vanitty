//! What fills the settings tab: the sidebar, and the page that's open.

use std::time::Duration;

use gpui::{
    AnyElement, AnyWindowHandle, App, AppContext as _, Context, Corners, Entity, EventEmitter,
    FocusHandle, Focusable, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _,
    Pixels, Render, ScrollHandle, Size, StatefulInteractiveElement as _, Styled as _, Subscription,
    Task, Window, canvas, div, prelude::FluentBuilder as _, px,
};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::input::{InputEvent, InputState};
use vanitty_config::{Category, Field, FieldKind, Scope};

use super::binding::{Binding, Edits, view};
use super::keybindings::KeybindingsPage;
use super::layouts::LayoutsPage;
use super::page::{Page, groups};
use super::preview::Preview;
use super::row::{RowStyle, setting_row};
use super::theme::{BORDER, NARROW, TEXT, page};
use super::ui::{card, column, divide, heading, scroll_area};
use super::{fonts, gallery, migration, palette, search_field};
use crate::layouts;
use crate::store::Store;
use crate::ui::dp;

/// How long a setting stays lit after jumping to it.
const FLASH: Duration = Duration::from_millis(1400);

/// How high the settings must be to start with the preview open.
const TALL: Pixels = dp(560.);

/// Asks for the settings to be closed.
pub struct Close;

/// A setting to scroll to and light up.
struct Jump {
    key: &'static str,
    is_reached: bool,
    _end: Task<()>,
}

pub struct SettingsView {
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
    window: AnyWindowHandle,
    /// How big it was last drawn.
    size: Size<Pixels>,
    /// The window's rounded corners that it reaches into.
    pub corners: Corners<Pixels>,
    _subscriptions: [Subscription; 3],
}

impl SettingsView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Edits::clear(cx);
        fonts::load(cx);
        layouts::refresh(cx);
        let search = search_field::new("Search", window, cx);
        let typed = cx.subscribe(&search, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.scroll.set_offset(gpui::Point::default());
                cx.notify();
            }
        });
        let store = cx.observe_global::<Store>(|this, cx| {
            this.drop_missing_profiles(cx);
            cx.notify();
        });
        let edits = cx.observe_global::<Edits>(|_, cx| cx.notify());
        let default = Store::global(cx).settings.default_profile_index();
        let focus = cx.focus_handle();
        Self {
            page: Page::ALL[0],
            scope: Scope::Default,
            profile: default.map_or(Scope::Default, Scope::Profile),
            search,
            keybindings: cx.new(|cx| KeybindingsPage::new(window, cx)),
            layouts: cx.new(LayoutsPage::new),
            preview: cx.new(Preview::new),
            scroll: ScrollHandle::new(),
            jump: None,
            focus,
            window: window.window_handle(),
            size: window.viewport_size(),
            corners: Corners::default(),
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
    pub fn go(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        search_field::clear(&self.search, window, cx);
        self.keybindings.update(cx, KeybindingsPage::stop);
        layouts::refresh(cx);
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
        let Some(handle) = this.upgrade().map(|this| this.read(cx).window) else {
            return;
        };
        // Only fails when the window is gone.
        let _ = handle.update(cx, |_, window, cx| {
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

    /// Esc drops the search, then closes the settings. Ctrl+F searches.
    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let stroke = &event.keystroke;
        let is_plain = !stroke.modifiers.modified();
        match stroke.key.as_str() {
            "escape" if is_plain => {
                cx.stop_propagation();
                if !search_field::clear(&self.search, window, cx) {
                    cx.emit(Close);
                }
            }
            "f" if stroke.modifiers.secondary(cx) => {
                cx.stop_propagation();
                self.focus_search(window, cx);
            }
            "w" if stroke.modifiers.secondary(cx) => {
                cx.stop_propagation();
                cx.emit(Close);
            }
            _ => {}
        }
    }

    /// Whether the next key press is for a shortcut.
    pub fn is_recording(&self, cx: &App) -> bool {
        self.keybindings.read(cx).recording.is_some()
    }

    /// Listens for keys to find commands by.
    #[cfg(test)]
    pub fn find_by_keys(&self, cx: &mut Context<Self>) {
        self.keybindings.update(cx, |page, _| {
            page.recording = Some(super::keybindings::Recording::Find);
        });
    }

    /// Stops listening for a shortcut.
    pub fn stop_recording(&self, cx: &mut Context<Self>) {
        self.keybindings.update(cx, KeybindingsPage::stop);
    }

    /// Whether there is little room, as beside a terminal.
    pub(super) fn is_narrow(&self) -> bool {
        self.size.width < NARROW
    }

    /// Finds out how big the settings are.
    fn measure(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let this = cx.weak_entity();
        let before = self.size;
        canvas(
            move |bounds, window, cx| {
                let size = bounds.size;
                if size != before {
                    window.defer(cx, move |_, cx| {
                        // Only fails when the settings are gone.
                        let _ = this.update(cx, |this, cx| {
                            this.size = size;
                            cx.notify();
                        });
                    });
                }
            },
            |_, (), _, _| {},
        )
        .absolute()
        .size_full()
    }

    pub(super) fn focus_search(&self, window: &mut Window, cx: &mut Context<Self>) {
        let focus = self.search.focus_handle(cx);
        window.focus(&focus, cx);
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
            .gap(dp(10.))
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

impl EventEmitter<Close> for SettingsView {}

impl Focusable for SettingsView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for SettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Without a focused control, as after deleting one, keys come here.
        if window.focused(cx).is_none() {
            window.focus(&self.focus, cx);
        }
        let is_narrow = self.is_narrow();
        let edge = dp(if is_narrow { 16. } else { 24. });
        let is_searching = !self.query(cx).is_empty();
        let info = self.page.info();
        let has_preview = info.preview && !is_searching;
        let has_scope = info.scoped || is_searching;
        if has_preview {
            let (scope, has_room) = (self.scope, self.size.height >= TALL);
            self.preview
                .update(cx, |preview, _| preview.fit(scope, has_room));
        }
        // The narrow sidebar has only a button for it.
        let search = (is_narrow
            && (is_searching || self.search.focus_handle(cx).is_focused(window)))
        .then(|| {
            search_field::search_field(&self.search, "Search", window, cx)
                .mt(dp(12.))
                .h(dp(32.))
        });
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
                    .children(search)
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
                            .pb(dp(28.))
                            .children(content),
                    )
                    .child(gpui_kit::component::scroll::Scrollbar::vertical(
                        &self.scroll,
                    )),
            );
        column()
            .id("settings")
            .relative()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .size_full()
            .bg(page())
            .rounded_bl(self.corners.bottom_left)
            .rounded_br(self.corners.bottom_right)
            .font_family(cx.theme().font_family.clone())
            .text_size(dp(13.))
            .line_height(dp(18.))
            .text_color(TEXT)
            .child(self.measure(cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(
                        self.sidebar(is_narrow, window, cx)
                            .rounded_bl(self.corners.bottom_left)
                            .border_r_1()
                            .border_color(BORDER),
                    )
                    .child(main),
            )
    }
}
