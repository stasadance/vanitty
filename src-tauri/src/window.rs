use std::sync::atomic::{AtomicU32, Ordering};

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use tauri_plugin_window_state::{StateFlags, WindowExt};

use crate::cli::{Launch, Launches};

static NEXT: AtomicU32 = AtomicU32::new(0);

/// macOS keeps its native, already rounded frame with the traffic lights laid
/// over our title bar. Windows is frameless but keeps its native shadow, so
/// Windows 11 rounds the corners and draws the outline itself (see
/// `window_frame`). Linux is frameless and transparent so the webview draws
/// the rounded border and the window controls itself.
pub fn create(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    create_with(app, None)
}

/// Opens a window whose first tab is `launch`.
pub fn create_with(app: &AppHandle, launch: Option<Launch>) -> tauri::Result<WebviewWindow> {
    let first = app.webview_windows().is_empty();
    let label = format!("main-{}", NEXT.fetch_add(1, Ordering::Relaxed));
    if let Some(launch) = launch {
        Launches::queue(app, &label, launch);
    }
    let builder = WebviewWindowBuilder::new(app, label, WebviewUrl::default())
        .title("Vanitty")
        .visible(false)
        .inner_size(900.0, 600.0)
        .min_inner_size(320.0, 200.0);

    #[cfg(target_os = "macos")]
    let builder = builder
        .title_bar_style(tauri::TitleBarStyle::Overlay)
        .hidden_title(true);

    // A transparent window on Windows still gets the DWM shadow and 1px
    // outline around its full rectangle, which clashes with a CSS radius.
    #[cfg(windows)]
    let builder = builder.decorations(false).shadow(true);

    #[cfg(target_os = "linux")]
    let builder = builder.decorations(false).transparent(true);

    let window = builder.build()?;

    // The first window comes back where it was last closed. Later ones only
    // take its size so they don't open stacked exactly on top of it.
    let flags = if first {
        saved_state()
    } else {
        StateFlags::SIZE
    };
    let _ = window.restore_state(flags);
    window.show()?;

    Ok(window)
}

/// What we remember about a window across launches.
pub fn saved_state() -> StateFlags {
    StateFlags::SIZE | StateFlags::POSITION | StateFlags::MAXIMIZED
}

/// Every window shares one saved state, so whichever was used last wins.
pub fn state_plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri_plugin_window_state::Builder::new()
        .with_state_flags(saved_state())
        .map_label(|_| "main")
        .skip_initial_state("main")
        .build()
}

#[tauri::command]
pub fn window_new(app: AppHandle) -> Result<(), String> {
    create(&app).map(|_| ()).map_err(|e| e.to_string())
}

/// Styles the native Windows 11 frame: rounded or square corners, and an
/// outline in the theme's border color. Older Windows ignores both and keeps
/// square corners. Other platforms draw the frame in CSS, so this does nothing.
#[tauri::command]
pub fn window_frame(window: WebviewWindow, rounded: bool, color: Option<String>) {
    #[cfg(windows)]
    {
        use std::ffi::c_void;
        use windows_sys::Win32::Graphics::Dwm::{
            DWMWA_BORDER_COLOR, DWMWA_COLOR_DEFAULT, DWMWA_WINDOW_CORNER_PREFERENCE,
            DWMWCP_DONOTROUND, DWMWCP_ROUND, DwmSetWindowAttribute,
        };

        let Ok(hwnd) = window.hwnd() else { return };
        let hwnd = hwnd.0 as windows_sys::Win32::Foundation::HWND;
        let corners = if rounded {
            DWMWCP_ROUND
        } else {
            DWMWCP_DONOTROUND
        };
        let border = color
            .as_deref()
            .and_then(colorref)
            .unwrap_or(DWMWA_COLOR_DEFAULT);
        // SAFETY: hwnd is this live window's handle, and each value is a
        // 4-byte integer as these attributes expect.
        unsafe {
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                (&raw const corners).cast::<c_void>(),
                4,
            );
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_BORDER_COLOR as u32,
                (&raw const border).cast::<c_void>(),
                4,
            );
        }
    }
    #[cfg(not(windows))]
    let _ = (window, rounded, color);
}

/// Turns `#rgb` or `#rrggbb` into a Win32 COLORREF (0x00bbggrr).
#[cfg_attr(not(windows), allow(dead_code))]
fn colorref(color: &str) -> Option<u32> {
    let hex = color.trim().strip_prefix('#')?;
    if !hex.is_ascii() {
        return None;
    }
    let hex: String = match hex.len() {
        3 => hex.chars().flat_map(|c| [c, c]).collect(),
        6 | 8 => hex[..6].to_string(),
        _ => return None,
    };
    let rgb = u32::from_str_radix(&hex, 16).ok()?;
    let (r, g, b) = (rgb >> 16, (rgb >> 8) & 0xff, rgb & 0xff);
    Some((b << 16) | (g << 8) | r)
}

#[cfg(test)]
mod tests {
    use super::colorref;

    #[test]
    fn parses_hex_colors_as_colorref() {
        assert_eq!(colorref("#333"), Some(0x0033_3333));
        assert_eq!(colorref("#ff8000"), Some(0x0000_80ff));
        assert_eq!(colorref("#ff8000cc"), Some(0x0000_80ff));
        assert_eq!(colorref("red"), None);
        assert_eq!(colorref("#12"), None);
    }
}
