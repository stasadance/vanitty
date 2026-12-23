//! The window's pages, and which settings each one shows.

use vanitty_config::registry::fields_in;
use vanitty_config::{Category, Field};

use super::ui::IconName;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Page {
    /// Settings from the registry.
    Settings(Category),
    Keybindings,
    Layouts,
}

/// What a page is called and what it needs around it.
pub struct PageInfo {
    pub title: &'static str,
    pub subtitle: &'static str,
    pub icon: IconName,
    /// The sidebar heading it starts, if it's the first under one.
    pub heading: Option<&'static str>,
    /// Pins a terminal preview on top.
    pub preview: bool,
    /// Profiles can override what's on it.
    pub scoped: bool,
}

impl Page {
    /// In sidebar order.
    pub const ALL: [Self; 9] = [
        Self::Settings(Category::Appearance),
        Self::Settings(Category::Text),
        Self::Settings(Category::Cursor),
        Self::Settings(Category::Window),
        Self::Settings(Category::Terminal),
        Self::Settings(Category::Profiles),
        Self::Keybindings,
        Self::Settings(Category::Session),
        Self::Layouts,
    ];

    pub fn info(self) -> PageInfo {
        let (title, subtitle, icon, heading) = match self {
            Self::Settings(category) => {
                let (subtitle, icon, heading) = match category {
                    Category::Appearance => {
                        ("Theme, colors and transparency", IconName::Palette, Some("Look"))
                    }
                    Category::Text => ("Fonts, size, weight and spacing", IconName::Type, None),
                    Category::Cursor => ("Shape, blink and colors", IconName::TextCursor, None),
                    Category::Window => ("Padding, corners and window chrome", IconName::AppWindow, None),
                    Category::Terminal => (
                        "Scrollback, selection, links and bell",
                        IconName::Terminal,
                        Some("Behavior"),
                    ),
                    Category::Profiles => ("Shells and per-profile overrides", IconName::Users, None),
                    Category::Session => {
                        ("Restore, history and updates", IconName::History, Some("App"))
                    }
                };
                (category.label(), subtitle, icon, heading)
            }
            Self::Keybindings => (
                "Keybindings",
                "Record, rebind or unbind any command",
                IconName::Keyboard,
                None,
            ),
            Self::Layouts => (
                "Saved layouts",
                "Tabs and splits you saved to open again",
                IconName::PanelsTopLeft,
                None,
            ),
        };
        let look = matches!(
            self,
            Self::Settings(
                Category::Appearance | Category::Text | Category::Cursor | Category::Window
            )
        );
        PageInfo {
            title,
            subtitle,
            icon,
            heading,
            preview: look,
            scoped: look || self == Self::Settings(Category::Terminal),
        }
    }
}

/// A page's settings under their headings. Legacy ones only when `is_set`.
pub fn groups(
    category: Category,
    is_set: impl Fn(&Field) -> bool,
) -> Vec<(&'static str, Vec<&'static Field>)> {
    let mut groups: Vec<(&'static str, Vec<&'static Field>)> = Vec::new();
    for field in fields_in(category).filter(|f| !f.legacy || is_set(f)) {
        match groups.last_mut() {
            Some((title, fields)) if *title == field.group => fields.push(field),
            _ => groups.push((field.group, vec![field])),
        }
    }
    groups
}

/// The settings that match a search, legacy ones included, by page.
pub fn search(query: &str) -> Vec<(Category, Vec<&'static Field>)> {
    Category::ALL
        .into_iter()
        .map(|category| {
            let hits = fields_in(category).filter(|f| f.matches(query)).collect();
            (category, hits)
        })
        .filter(|(_, hits): &(_, Vec<_>)| !hits.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use vanitty_config::FIELDS;

    use super::*;

    #[test]
    fn every_setting_is_on_a_page_and_found_by_name() {
        for field in FIELDS {
            assert!(Page::ALL.contains(&Page::Settings(field.category)));
            let shown = |set| {
                groups(field.category, |_| set)
                    .iter()
                    .any(|(_, fields)| fields.contains(&field))
            };
            assert!(shown(true), "{} isn't on its page", field.key);
            assert_eq!(shown(false), !field.legacy, "{}", field.key);
            let found = search(field.label)
                .iter()
                .any(|(_, hits)| hits.contains(&field));
            assert!(found, "searching {:?} misses {}", field.label, field.key);
        }
    }
}
