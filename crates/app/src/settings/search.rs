//! Search over every setting, command and saved layout.

use gpui::{
    AnyElement, App, Context, IntoElement as _, ParentElement as _, Styled as _, Window, div, px,
};
use vanitty_config::registry::matches_words;
use vanitty_config::{FIELDS, Field, FieldKind, ThemeSet};

use super::layouts::LayoutsPage;
use super::page::Page;
use super::row::{RowStyle, setting_row};
use super::ui::{
    IconName, Tone, button, card, column, description, divide, empty, heading, medium, row,
};
use super::window::SettingsWindow;
use crate::store::Store;

/// Most commands shown among the results; the page has the rest.
const MAX_COMMANDS: usize = 12;

/// What a search found on one page.
pub struct Hits {
    pub page: Page,
    pub fields: Vec<&'static Field>,
    /// Commands or layouts.
    others: usize,
}

impl Hits {
    pub fn count(&self) -> usize {
        self.fields.len() + self.others
    }
}

/// The settings that match, legacy ones included. Theme names count for the
/// theme setting.
fn matching_fields(query: &str, themes: &ThemeSet) -> Vec<&'static Field> {
    let is_theme = |field: &Field| {
        field.kind == FieldKind::Theme
            && themes
                .themes
                .iter()
                .any(|t| matches_words(query, &[&t.name]))
    };
    FIELDS
        .iter()
        .filter(|f| f.matches(query) || is_theme(f))
        .collect()
}

impl SettingsWindow {
    /// The pages with results, in sidebar order.
    pub(super) fn hits(&self, query: &str, cx: &App) -> Vec<Hits> {
        let fields = matching_fields(query, &Store::global(cx).themes);
        Page::ALL
            .into_iter()
            .map(|page| Hits {
                page,
                fields: fields
                    .iter()
                    .copied()
                    .filter(|f| page == Page::Settings(f.category))
                    .collect(),
                others: match page {
                    Page::Settings(_) => 0,
                    Page::Keybindings => self.keybindings.read(cx).matching(query, cx).len(),
                    Page::Layouts => LayoutsPage::count(query, cx),
                },
            })
            .filter(|hits| hits.count() > 0)
            .collect()
    }

    pub(super) fn results(
        &mut self,
        query: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let found = self.hits(query, cx);
        if found.is_empty() {
            return vec![
                card()
                    .child(empty(
                        "Nothing matches. Try “font”, “cursor”, “bell” or a shortcut like “ctrl+t”.",
                    ))
                    .into_any_element(),
            ];
        }
        found
            .into_iter()
            .map(|hits| {
                let page = hits.page;
                let mut rows: Vec<AnyElement> = hits
                    .fields
                    .iter()
                    .map(|field| {
                        setting_row(field, self.scope, RowStyle::default(), window, cx)
                            .unwrap_or_else(|| Self::link(page, field.label, field.description, cx))
                    })
                    .collect();
                match page {
                    Page::Settings(_) => {}
                    Page::Keybindings => rows.extend(
                        self.keybindings
                            .update(cx, |page, cx| page.result_rows(query, MAX_COMMANDS, cx)),
                    ),
                    Page::Layouts => {
                        rows.push(Self::link(
                            page,
                            page.info().title,
                            page.info().subtitle,
                            cx,
                        ));
                    }
                }
                let query = query.to_owned();
                let open = cx.listener(move |this, _, window, cx| {
                    this.go(page, window, cx);
                    if page == Page::Keybindings {
                        let query = query.clone();
                        this.keybindings
                            .update(cx, |keys, cx| keys.set_search(&query, window, cx));
                    }
                });
                column()
                    .child(
                        heading(page.info().title).child(div().flex_1()).child(
                            button(
                                format!("open:{}", page.info().title),
                                Tone::Ghost,
                                Some(IconName::ChevronRight),
                                "Go to page",
                                open,
                            )
                            .h(px(22.)),
                        ),
                    )
                    .child(card().children(divide(rows)))
                    .into_any_element()
            })
            .collect()
    }

    /// A result that needs its page: a gallery, or a list.
    fn link(
        page: Page,
        title: &'static str,
        about: &'static str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        row()
            .gap(px(12.))
            .py(px(12.))
            .pl(px(16.))
            .pr(px(10.))
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .child(medium(title))
                    .child(description(about).mt(px(2.))),
            )
            .child(button(
                format!("link:{title}"),
                Tone::Normal,
                Some(IconName::ChevronRight),
                "Open",
                cx.listener(move |this, _, window, cx| this.go(page, window, cx)),
            ))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_every_setting_by_name_key_and_choice() {
        let themes = ThemeSet::builtin();
        for field in FIELDS {
            for query in [field.label, field.key] {
                assert!(
                    matching_fields(query, &themes).contains(&field),
                    "searching {query:?} misses {}",
                    field.key
                );
            }
        }
        let has = |query, key| matching_fields(query, &themes).iter().any(|f| f.key == key);
        assert!(has("underline", "cursorShape"));
        assert!(has("dracula", "colorTheme"));
        assert!(!has("dracula", "fontSize"));
    }
}
