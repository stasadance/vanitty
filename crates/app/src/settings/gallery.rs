//! The theme gallery: small pictures of every theme.

use std::path::PathBuf;

use gpui::{
    AnyElement, App, InteractiveElement as _, IntoElement as _, ParentElement as _,
    PathPromptOptions, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _, px, relative,
};
use vanitty_config::{TermConfig, Theme, ThemeKind, ThemeSet};

use super::binding::Binding;
use super::controls::segmented;
use super::row::{error_line, reset_button};
use super::theme::{self, BG2, BORDER, BORDER3, CLEAR, DIM, NARROW, SELECTED, TEXT};
use super::ui::{IconName, Tone, button, card, column, icon, medium, pressable, row, tag};
use crate::colors::hsla;
use crate::store::Store;

/// Themes shown before "Show all".
const SHORT: usize = 8;

const FILTERS: [(&str, Option<IconName>, Option<ThemeKind>); 3] = [
    ("All", None, None),
    ("Dark", Some(IconName::Moon), Some(ThemeKind::Dark)),
    ("Light", Some(IconName::Sun), Some(ThemeKind::Light)),
];

#[derive(Clone, Copy, Default)]
struct Shown {
    filter: usize,
    all: bool,
}

/// Every theme to pick from. The first has no id: Vanitty's own colors.
fn choices(themes: &ThemeSet, kind: Option<ThemeKind>) -> Vec<Theme> {
    let own = Theme {
        id: String::new(),
        name: "Vanitty".into(),
        kind: Some(ThemeKind::Dark),
        author: None,
        builtin: true,
        looks: vanitty_config::TermOverlay::default(),
    };
    std::iter::once(own)
        .chain(themes.themes.iter().cloned())
        .filter(|t| kind.is_none() || t.kind == kind)
        .collect()
}

/// The first few themes, with the current one among them.
fn shorten(mut themes: Vec<Theme>, current: &str) -> Vec<Theme> {
    if let Some(at) = themes.iter().position(|t| t.id == current)
        && at >= SHORT
    {
        let theme = themes.remove(at);
        themes.insert(SHORT - 1, theme);
    }
    themes.truncate(SHORT);
    themes
}

pub fn gallery(binding: &Binding, window: &mut Window, cx: &mut App) -> AnyElement {
    let state = window.use_keyed_state("theme-gallery", cx, |_, _| Shown::default());
    let shown = *state.read(cx);
    let current = binding.text(cx);
    let themes = choices(&Store::global(cx).themes, FILTERS[shown.filter].2);
    let count = themes.len();
    let themes = if shown.all {
        themes
    } else {
        shorten(themes, &current)
    };
    let filters = FILTERS
        .iter()
        .enumerate()
        .map(|(i, (label, image, _))| (*label, *image, i == shown.filter))
        .collect::<Vec<_>>();
    let (for_filter, for_all) = (state.clone(), state);
    let columns = if window.viewport_size().width < NARROW {
        3
    } else {
        4
    };
    let folder = Store::global(cx).dir.themes_path();
    let toolbar = row()
        .mb(px(12.))
        .gap(px(10.))
        .child(segmented(&"theme-filter".into(), &filters, move |i, cx| {
            for_filter.update(cx, |shown, cx| {
                shown.filter = i;
                cx.notify();
            });
        }))
        .child(
            div()
                .text_size(px(11.5))
                .text_color(DIM)
                .child(format!("{count} themes")),
        )
        .child(div().flex_1())
        .child(reset_button(binding, binding.is_set(cx)))
        .child(button(
            "themes-folder",
            Tone::Ghost,
            Some(IconName::Folder),
            "Themes folder",
            move |_, _, cx| {
                // Without a folder there's nothing to open, but nothing lost.
                let _ = std::fs::create_dir_all(&folder);
                cx.open_with_system(&folder);
            },
        ))
        .child(button(
            "import-theme",
            Tone::Normal,
            Some(IconName::Download),
            "Import…",
            {
                let binding = binding.clone();
                move |_, _, cx| import(&binding, cx)
            },
        ));
    let cards = themes
        .iter()
        .map(|theme| theme_card(theme, theme.id == *current, binding));
    let label = if shown.all {
        "Show fewer".to_owned()
    } else {
        format!("Show all {count} themes")
    };
    card()
        .debug_selector(|| "setting:colorTheme".into())
        .p(px(14.))
        .child(toolbar)
        .children(binding.error(cx).map(|e| error_line(e).mb(px(10.))))
        .child(div().grid().grid_cols(columns).gap(px(10.)).children(cards))
        .when(count > SHORT, |d| {
            d.child(
                button(
                    "all-themes",
                    Tone::Ghost,
                    Some(if shown.all {
                        IconName::ChevronUp
                    } else {
                        IconName::ChevronDown
                    }),
                    label,
                    move |_, _, cx| {
                        for_all.update(cx, |shown, cx| {
                            shown.all = !shown.all;
                            cx.notify();
                        });
                    },
                )
                .mt(px(10.))
                .w_full()
                .justify_center(),
            )
        })
        .into_any_element()
}

fn theme_card(theme: &Theme, current: bool, binding: &Binding) -> AnyElement {
    let target = binding.clone();
    let id = theme.id.clone();
    let light = theme.kind == Some(ThemeKind::Light);
    let state = if current {
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(16.))
            .rounded(px(8.))
            .bg(theme::brand())
            .child(icon(IconName::Check, 10.).text_color(TEXT))
    } else {
        div()
            .flex_none()
            .text_size(px(9.5))
            .text_color(DIM)
            .child(if light { "LIGHT" } else { "DARK" })
    };
    pressable(
        SharedString::from(format!("theme:{id}")),
        theme.name.clone(),
        move |_, _, cx| {
            target.set(id.clone(), cx);
        },
    )
    .selected(current)
    .flex_col()
    .items_stretch()
    .relative()
    .min_w_0()
    .p(px(6.))
    .rounded(px(9.))
    .bg(BG2)
    .border_1()
    .border_color(if current { CLEAR } else { BORDER })
    .when(current, |b| b.shadow(theme::outline(SELECTED, 2.)))
    .when(!current, |b| b.hover(|s| s.border_color(BORDER3)))
    .child(picture(theme))
    .when(!theme.builtin, |b| {
        b.child(
            tag("USER", [theme::OK, BG2, BORDER])
                .absolute()
                .top(px(10.))
                .right(px(10.)),
        )
    })
    .child(
        row()
            .gap(px(6.))
            .pt(px(7.))
            .px(px(3.))
            .pb(px(2.))
            .text_size(px(12.))
            .child(medium(theme.name.clone()).flex_1().truncate())
            .child(state),
    )
    .into_any_element()
}

/// Bars in the theme's colors, like a few lines of a terminal.
fn picture(theme: &Theme) -> gpui::Div {
    let mut look = TermConfig::default();
    look.apply(&theme.looks);
    let ansi: Vec<_> = look.colors.ansi.iter().map(hsla).collect();
    let bar = |color, width: f32| {
        div()
            .h(px(5.))
            .w(relative(width))
            .rounded(px(3.))
            .bg(color)
    };
    let line = || row().gap(px(4.));
    column()
        .h(px(62.))
        .p(px(8.))
        .gap(px(5.))
        .rounded(px(6.))
        .bg(hsla(&look.background_color).alpha(1.))
        .child(
            line()
                .child(bar(ansi[4], 0.3))
                .child(bar(ansi[5], 0.22))
                .child(bar(ansi[3], 0.14)),
        )
        .child(
            line()
                .child(bar(ansi[2], 0.1))
                .child(bar(hsla(&look.foreground_color), 0.46)),
        )
        .child(
            line()
                .child(bar(ansi[2], 0.1))
                .child(bar(ansi[6], 0.26))
                .child(bar(hsla(&look.cursor_color), 0.05)),
        )
        .child(
            row().mt_auto().gap(px(2.)).children(
                ansi[1..7]
                    .iter()
                    .map(|c| div().flex_1().h(px(5.)).rounded(px(2.)).bg(*c)),
            ),
        )
}

/// Copies a theme file into the themes folder and picks it.
fn import(binding: &Binding, cx: &mut App) {
    let picked = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: Some("Import theme".into()),
    });
    let binding = binding.clone();
    let folder = Store::global(cx).dir.themes_path();
    cx.spawn(async move |cx| {
        if let Ok(Ok(Some(paths))) = picked.await
            && let Some(path) = paths.into_iter().next()
        {
            let copied = copy_theme(&path, &folder);
            cx.update(|cx| match copied {
                Ok(id) => {
                    Store::reload_themes(cx);
                    binding.set(id, cx);
                }
                Err(error) => binding.fail(error, cx),
            });
        }
    })
    .detach();
}

/// Checks that a file is a theme and copies it. Returns the theme's id.
fn copy_theme(path: &PathBuf, folder: &PathBuf) -> Result<String, String> {
    let id = path
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or("This file has no usable name.")?;
    let text = std::fs::read_to_string(path).map_err(|e| format!("Couldn't read the file: {e}"))?;
    Theme::parse(id, &text, false).map_err(|_| "This isn't a theme: it must be a JSON object.")?;
    std::fs::create_dir_all(folder)
        .and_then(|()| std::fs::write(folder.join(format!("{id}.json")), text))
        .map_err(|e| format!("Couldn't copy the theme: {e}"))?;
    Ok(id.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_current_theme_is_always_shown() {
        let all = choices(&ThemeSet::builtin(), None);
        assert!(all.len() > SHORT);
        assert_eq!(all[0].id, "");
        let last = all.last().unwrap().id.clone();
        let short = shorten(all.clone(), &last);
        assert_eq!(short.len(), SHORT);
        assert_eq!(short[SHORT - 1].id, last);
        assert_eq!(shorten(all, "")[0].id, "");
    }

    #[test]
    fn filters_by_kind() {
        let light = choices(&ThemeSet::builtin(), Some(ThemeKind::Light));
        assert!(light.iter().any(|t| t.id == "catppuccin-latte"));
        assert!(light.iter().all(|t| t.kind == Some(ThemeKind::Light)));
    }

    #[test]
    fn imports_only_themes() {
        let dir = std::env::temp_dir().join(format!("vanitty-import-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (good, bad) = (dir.join("mine.json"), dir.join("bad.json"));
        std::fs::write(&good, r##"{"backgroundColor": "#111111"}"##).unwrap();
        std::fs::write(&bad, "[]").unwrap();
        let folder = dir.join("themes");
        assert_eq!(copy_theme(&good, &folder).unwrap(), "mine");
        assert!(copy_theme(&bad, &folder).is_err());
        assert!(folder.join("mine.json").exists() && !folder.join("bad.json").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
