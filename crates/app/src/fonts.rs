use std::borrow::Cow;

use gpui::App;

/// The terminal font that ships with Vanitty (OFL, see assets/fonts).
pub const BUNDLED_MONO: &str = "FiraCode Nerd Font Mono";

pub fn load(cx: &App) {
    let fonts = vec![
        Cow::Borrowed(
            include_bytes!("../assets/fonts/FiraCodeNerdFontMono-Regular.ttf").as_slice(),
        ),
        Cow::Borrowed(include_bytes!("../assets/fonts/FiraCodeNerdFontMono-Bold.ttf").as_slice()),
    ];
    if let Err(error) = cx.text_system().add_fonts(fonts) {
        log::error!("failed to load bundled fonts: {error:#}");
    }
}

/// The names in a CSS-style font list.
pub fn families(list: &str) -> impl Iterator<Item = &str> {
    list.split(',')
        .map(|name| name.trim().trim_matches(['"', '\'']))
        .filter(|name| !name.is_empty())
}

/// Picks the first family from a CSS-style font list, so existing settings keep working.
pub fn first_family(list: &str) -> String {
    families(list).next().unwrap_or(BUNDLED_MONO).to_owned()
}
