//! Remembers the size and place of the last used window between runs.

use gpui::{App, Bounds, Pixels, Size, Window, WindowBounds, point, px, size};
use serde::{Deserialize, Serialize};
use vanitty_config::ConfigDir;

const FILE: &str = "window.json";
pub const MIN_SIZE: Size<Pixels> = size(px(320.), px(200.));
const DEFAULT_SIZE: Size<Pixels> = size(px(900.), px(600.));
/// How far a new window opens from the one before it.
const CASCADE: Pixels = px(28.);

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WindowState {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    #[serde(default)]
    maximized: bool,
}

impl WindowState {
    pub fn of(window: &Window) -> Self {
        // Without the shadow Linux windows draw around themselves, which
        // opening a window adds again.
        let state = window.inner_window_bounds();
        let bounds = state.get_bounds();
        Self {
            x: bounds.origin.x.into(),
            y: bounds.origin.y.into(),
            width: bounds.size.width.into(),
            height: bounds.size.height.into(),
            maximized: matches!(state, WindowBounds::Maximized(_)),
        }
    }

    fn load(dir: &ConfigDir) -> Option<Self> {
        let text = dir.read(FILE).ok()??;
        let state: Self = serde_json::from_str(&text).ok()?;
        let is_real = [state.x, state.y, state.width, state.height]
            .iter()
            .all(|v| v.is_finite());
        is_real.then_some(state)
    }

    pub fn save(self, dir: &ConfigDir) {
        let saved = serde_json::to_string(&self)
            .map_err(anyhow::Error::from)
            .and_then(|text| dir.write(FILE, &text));
        if let Err(error) = saved {
            log::warn!("couldn't save the window's place: {error:#}");
        }
    }

    fn bounds(self) -> Bounds<Pixels> {
        Bounds::new(point(px(self.x), px(self.y)), self.size())
    }

    fn size(self) -> Size<Pixels> {
        size(px(self.width), px(self.height)).max(&MIN_SIZE)
    }
}

/// Whether enough of `bounds` is on one of the `screens` to grab the window by.
fn is_reachable(bounds: Bounds<Pixels>, screens: &[Bounds<Pixels>]) -> bool {
    screens.iter().any(|screen| {
        let seen = screen.intersect(&bounds).size;
        seen.width >= px(80.) && seen.height >= px(40.)
    })
}

/// Where to open a window: the first goes back to where the last one was;
/// later ones take only its size and open a little off the current one.
pub fn opening_bounds(dir: &ConfigDir, cx: &mut App) -> WindowBounds {
    let current = cx.active_window().and_then(|window| {
        window
            .update(cx, |_, window, _| window.inner_window_bounds().get_bounds())
            .ok()
    });
    let saved = WindowState::load(dir);
    let size = saved.map_or(DEFAULT_SIZE, WindowState::size);
    let screens: Vec<_> = cx.displays().iter().map(|d| d.bounds()).collect();
    if let Some(current) = current {
        let offset = Bounds::new(current.origin + point(CASCADE, CASCADE), size);
        if is_reachable(offset, &screens) {
            return WindowBounds::Windowed(offset);
        }
    } else if let Some(state) = saved
        && is_reachable(state.bounds(), &screens)
    {
        return if state.maximized {
            WindowBounds::Maximized(state.bounds())
        } else {
            WindowBounds::Windowed(state.bounds())
        };
    }
    WindowBounds::centered(None, size, cx)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(x: f32, y: f32, width: f32, height: f32) -> WindowState {
        WindowState {
            x,
            y,
            width,
            height,
            maximized: false,
        }
    }

    #[test]
    fn sizes_have_a_minimum() {
        assert_eq!(state(0., 0., 10., 900.).size(), size(px(320.), px(900.)));
    }

    #[test]
    fn finds_windows_off_screen() {
        let screens = [
            Bounds::new(point(px(0.), px(0.)), size(px(1400.), px(900.))),
            Bounds::new(point(px(1400.), px(0.)), size(px(800.), px(600.))),
        ];
        let on = |s: WindowState| is_reachable(s.bounds(), &screens);
        assert!(on(state(100., 100., 900., 600.)));
        assert!(on(state(1500., 10., 900., 600.)));
        assert!(!on(state(3000., 100., 900., 600.)));
        assert!(!on(state(100., 880., 900., 600.)));
    }
}
