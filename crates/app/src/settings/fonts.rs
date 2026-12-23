//! Font names for the font settings.

use gpui::{App, AppContext as _, Font, Global, SharedString, font, px};

/// Installed families. The monospace ones take a while to find, so they're
/// worked out in the background when the settings window opens.
#[derive(Default)]
struct Installed {
    all: Vec<SharedString>,
    monospace: Option<Vec<SharedString>>,
}

impl Global for Installed {}

/// Installed font families by name; terminal-friendly ones for `monospace`
/// once they're known.
pub fn installed(monospace: bool, cx: &App) -> &[SharedString] {
    let Some(fonts) = cx.try_global::<Installed>() else {
        return &[];
    };
    match &fonts.monospace {
        Some(names) if monospace => names,
        _ => &fonts.all,
    }
}

/// Lists fonts, once per run.
pub fn load(cx: &mut App) {
    if cx.has_global::<Installed>() {
        return;
    }
    let text = cx.text_system().clone();
    let mut all: Vec<SharedString> = text
        .all_font_names()
        .into_iter()
        .filter(|name| !name.starts_with('.'))
        .map(SharedString::from)
        .collect();
    all.sort_by_key(|name| name.to_lowercase());
    all.dedup();
    cx.set_global(Installed {
        all: all.clone(),
        monospace: None,
    });
    let found = cx.background_spawn(async move {
        let is_monospace = |name: &SharedString| {
            let font: Font = font(name.clone());
            let id = text.resolve_font(&font);
            let width = |c| text.advance(id, px(16.), c).map(|size| size.width);
            matches!((width('i'), width('M')), (Ok(i), Ok(m)) if (i - m).abs() < px(0.01))
        };
        all.retain(is_monospace);
        all
    });
    cx.spawn(async move |cx| {
        let monospace = found.await;
        cx.update(|cx| {
            cx.global_mut::<Installed>().monospace = Some(monospace);
            cx.refresh_windows();
        });
    })
    .detach();
}
