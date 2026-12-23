//! The sidebar: search, pages, and the way in for people coming from Hyper.

use gpui::{
    AnyElement, Context, Div, InteractiveElement as _, IntoElement as _, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window, div, prelude::FluentBuilder as _,
};
use vanitty_config::registry::fields_in;
use vanitty_config::{FieldKind, Platform, Scope, find_hyper_config, key_caps};

use super::binding::view;
use super::keybindings;
use super::page::Page;
use super::search_field::search_field;
use super::theme::{self, BG1, BG2, BG3, BORDER, DIM, LILAC, MUTED, SOFT, TEXT};
use super::ui::{
    IconName, caption, column, dot, dp, icon, medium, pressable, row, scroll_area, tooltip,
};
use super::view::SettingsView;
use crate::store::PLATFORM;

impl SettingsView {
    pub(super) fn sidebar(
        &self,
        is_narrow: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let query = self.query(cx);
        let hits = (!query.is_empty()).then(|| self.hits(&query, cx));
        let mut items: Vec<AnyElement> = Vec::new();
        for page in Page::ALL {
            let heading = page.info().heading;
            if let Some(heading) = heading {
                items.push(if is_narrow {
                    div().h(dp(10.)).into_any_element()
                } else {
                    caption(heading)
                        .px(dp(10.))
                        .pt(dp(12.))
                        .pb(dp(6.))
                        .into_any_element()
                });
            }
            let count = hits.as_ref().map(|hits| {
                hits.iter()
                    .find(|h| h.page == page)
                    .map_or(0, super::search::Hits::count)
            });
            items.push(self.item(page, count, is_narrow, cx));
        }
        column()
            .flex_none()
            .w(dp(if is_narrow { 58. } else { 190. }))
            .bg(BG1)
            .child(self.search_box(is_narrow, window, cx))
            .child(
                scroll_area("pages")
                    .flex_1()
                    .px(dp(8.))
                    .pt(dp(4.))
                    .pb(dp(8.))
                    .children(items),
            )
            .child(Self::footer(is_narrow, window, cx))
    }

    fn search_box(&self, is_narrow: bool, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        if is_narrow {
            // Typing needs room, so the button leads to results on the page.
            return pressable(
                "search-button",
                "Search settings",
                cx.listener(|this, _, window, cx| this.focus_search(window, cx)),
            )
            .justify_center()
            .mt(dp(12.))
            .mx(dp(8.))
            .mb(dp(8.))
            .h(dp(32.))
            .rounded(dp(8.))
            .overflow_hidden()
            .hover(|s| s.bg(BG2))
            .child(icon(IconName::Search, 14.).text_color(MUTED))
            .into_any_element();
        }
        let hint = if PLATFORM == Platform::Macos {
            key_caps(PLATFORM, "meta+f").concat()
        } else {
            key_caps(PLATFORM, "ctrl+f").join(" ")
        };
        search_field(&self.search, "Search", window, cx)
            .mt(dp(12.))
            .mx(dp(12.))
            .mb(dp(8.))
            .h(dp(32.))
            .rounded(dp(8.))
            .child(
                div()
                    .flex_none()
                    .px(dp(4.))
                    .rounded(dp(4.))
                    .border_1()
                    .border_color(BORDER)
                    .text_size(dp(10.))
                    .line_height(dp(14.))
                    .text_color(DIM)
                    .child(hint),
            )
            .into_any_element()
    }

    /// Whether anything on a page differs from the defaults.
    fn is_changed(&self, page: Page, cx: &gpui::App) -> bool {
        match page {
            Page::Settings(category) => {
                let scope = if page.info().scoped {
                    self.scope
                } else {
                    Scope::Default
                };
                let view = view(scope, cx);
                fields_in(category)
                    .filter(|f| f.kind != FieldKind::Profiles)
                    .any(|field| view.is_set(field.key))
            }
            Page::Keybindings => keybindings::is_modified(cx),
            Page::Layouts => false,
        }
    }

    /// A page's button. `count` is how many settings a search found on it.
    fn item(
        &self,
        page: Page,
        count: Option<usize>,
        is_narrow: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let info = page.info();
        let is_open = count.is_none() && self.page == page;
        let changed = count.is_none() && self.is_changed(page, cx);
        let bar = div()
            .absolute()
            .left_0()
            .top(dp(7.))
            .bottom(dp(7.))
            .w(dp(3.))
            .rounded(dp(2.))
            .bg(theme::brand());
        let number = |n: usize| {
            div()
                .px(dp(7.))
                .rounded(dp(9.))
                .bg(BG3)
                .text_size(dp(10.5))
                .line_height(dp(16.))
                .text_color(MUTED)
                .child(n.to_string())
        };
        pressable(
            info.title,
            info.title,
            cx.listener(move |this, _, window, cx| this.go(page, window, cx)),
        )
        .debug_selector(move || format!("page:{}", info.title))
        .selected(is_open)
        .relative()
        .flex_none()
        .w_full()
        .h(dp(32.))
        .px(dp(10.))
        .gap(dp(10.))
        .rounded(dp(7.))
        .text_color(if is_open { TEXT } else { SOFT })
        .map(|b| {
            if is_open {
                b.bg(theme::brand_tint(90., 0.14, 0.10)).child(bar)
            } else {
                b.hover(|s| s.bg(BG2).text_color(TEXT))
            }
        })
        .when(count == Some(0), |b| b.opacity(0.35))
        .child(icon(info.icon, 16.).text_color(if is_open { LILAC } else { MUTED }))
        .map(|b| {
            if is_narrow {
                return b
                    .justify_center()
                    .px_0()
                    .tooltip(tooltip(info.title))
                    .when(changed, |b| {
                        b.child(dot().absolute().top(dp(6.)).right(dp(8.)))
                    });
            }
            b.child(medium(info.title).flex_1().truncate())
                .when(changed, |b| b.child(dot()))
                .children(count.filter(|n| *n > 0).map(number))
        })
        .into_any_element()
    }

    fn footer(is_narrow: bool, window: &mut Window, cx: &mut Context<Self>) -> Div {
        // Looked up once: it reads the disk.
        let has_hyper =
            window.use_keyed_state("has-hyper", cx, |_, _| find_hyper_config().is_some());
        let import = has_hyper.read(cx).then(|| {
            pressable(
                "coming-from-hyper",
                "Import from Hyper",
                cx.listener(|this, _, window, cx| this.go_to_migration(window, cx)),
            )
            .w_full()
            .justify_start()
            .gap(dp(10.))
            .py(dp(8.))
            .px(dp(10.))
            .rounded(dp(8.))
            .border_1()
            .border_color(theme::IMPORT_BORDER)
            .hover(|s| s.border_color(theme::IMPORT_HOVER))
            .bg(theme::brand_tint(135., 0.10, 0.10))
            .when(is_narrow, |b| b.justify_center().px_0())
            .child(icon(IconName::Download, 16.).text_color(LILAC))
            .when(!is_narrow, |b| {
                b.child(
                    column()
                        .child(
                            div()
                                .text_size(dp(12.))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .child("Coming from Hyper?"),
                        )
                        .child(
                            div()
                                .text_size(dp(11.))
                                .line_height(dp(15.))
                                .text_color(MUTED)
                                .child("Import its settings once"),
                        ),
                )
            })
        });
        column()
            .flex_none()
            .gap(dp(10.))
            .pt(dp(10.))
            .px(dp(if is_narrow { 8. } else { 12. }))
            .pb(dp(12.))
            .border_t_1()
            .border_color(BORDER)
            .children(import)
            .when(!is_narrow, |d| {
                d.child(
                    row()
                        .justify_between()
                        .gap(dp(8.))
                        .px(dp(2.))
                        .text_size(dp(11.))
                        .text_color(DIM)
                        .child(concat!("Vanitty ", env!("CARGO_PKG_VERSION")))
                        .child("Autosaves"),
                )
            })
    }
}
