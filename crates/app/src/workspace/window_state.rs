//! Remembers the size and place of the last used window between runs.

use gpui::{App, Bounds, Pixels, Size, Window, WindowBounds, point, px, size};
use serde::{Deserialize, Serialize};
use vanitty_config::ConfigDir;

const FILE: &str = "window.json";
/// The shadow on two sides, which counts as part of a Linux window.
const SHADOW: f32 = if cfg!(target_os = "linux") { 40. } else { 0. };
/// 320 by 200 to look at.
pub const MIN_SIZE: Size<Pixels> = size(px(320. + SHADOW), px(200. + SHADOW));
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
        // This counts the shadow Linux windows draw around themselves, as the
        // bounds a window is opened with do.
        let state = window.window_bounds();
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

    /// A maximized window keeps the size and place saved before it, to go
    /// back to: X11 only tells how big it is now.
    fn over(self, before: Option<Self>) -> Self {
        match before {
            Some(before) if self.maximized => Self {
                maximized: true,
                ..before
            },
            _ => self,
        }
    }

    pub fn save(self, dir: &ConfigDir) {
        let saved = serde_json::to_string(&self.over(Self::load(dir)))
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
            .update(cx, |_, window, _| window.window_bounds().get_bounds())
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
        assert_eq!(
            state(0., 0., 10., 900.).size(),
            size(MIN_SIZE.width, px(900.))
        );
    }

    #[test]
    fn maximizing_keeps_the_size_before() {
        let (small, full) = (state(10., 20., 900., 600.), state(0., 0., 1400., 900.));
        let maximized = |state| WindowState {
            maximized: true,
            ..state
        };
        assert_eq!(maximized(full).over(Some(small)), maximized(small));
        assert_eq!(maximized(full).over(None), maximized(full));
        assert_eq!(full.over(Some(maximized(small))), full);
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
