//! Window features GPUI doesn't have: staying above other windows, and
//! Windows 11's native corners and outline.

use gpui::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
#[cfg(windows)]
use vanitty_config::Color;

fn raw_handle(window: &Window) -> Option<RawWindowHandle> {
    Some(HasWindowHandle::window_handle(window).ok()?.as_raw())
}

/// Keeps the window above others, or stops. False where the system won't
/// let apps ask, such as on Wayland.
#[cfg(target_os = "linux")]
pub fn set_always_on_top(window: &Window, on: bool) -> bool {
    use x11rb::connection::Connection as _;
    use x11rb::protocol::xproto::{ClientMessageEvent, ConnectionExt as _, EventMask};

    let id = match raw_handle(window) {
        Some(RawWindowHandle::Xcb(handle)) => handle.window.get(),
        _ => return false,
    };
    let ask = || -> Result<(), Box<dyn std::error::Error>> {
        let (x11, screen) = x11rb::connect(None)?;
        let atom = |name: &str| -> Result<u32, Box<dyn std::error::Error>> {
            Ok(x11.intern_atom(false, name.as_bytes())?.reply()?.atom)
        };
        let (state, above) = (atom("_NET_WM_STATE")?, atom("_NET_WM_STATE_ABOVE")?);
        let message = ClientMessageEvent::new(32, id, state, [u32::from(on), above, 0, 1, 0]);
        x11.send_event(
            false,
            x11.setup().roots[screen].root,
            EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
            message,
        )?
        .check()?;
        Ok(())
    };
    ask()
        .inspect_err(|error| log::warn!("couldn't set always on top: {error}"))
        .is_ok()
}

/// Keeps the window above others, or stops.
#[cfg(target_os = "macos")]
pub fn set_always_on_top(window: &Window, on: bool) -> bool {
    use objc2_app_kit::{NSFloatingWindowLevel, NSNormalWindowLevel, NSView};

    let Some(RawWindowHandle::AppKit(handle)) = raw_handle(window) else {
        return false;
    };
    // SAFETY: GPUI hands out the live content view of this window, and calls
    // us on the main thread.
    let view: &NSView = unsafe { handle.ns_view.cast().as_ref() };
    let Some(window) = view.window() else {
        return false;
    };
    window.setLevel(if on {
        NSFloatingWindowLevel
    } else {
        NSNormalWindowLevel
    });
    true
}

#[cfg(windows)]
fn hwnd(window: &Window) -> Option<windows_sys::Win32::Foundation::HWND> {
    match raw_handle(window)? {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get() as _),
        _ => None,
    }
}

/// Keeps the window above others, or stops.
#[cfg(windows)]
pub fn set_always_on_top(window: &Window, on: bool) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos,
    };

    let Some(hwnd) = hwnd(window) else {
        return false;
    };
    let place = if on { HWND_TOPMOST } else { HWND_NOTOPMOST };
    let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
    // SAFETY: hwnd is this live window's handle; the other arguments are plain values.
    unsafe { SetWindowPos(hwnd, place, 0, 0, 0, 0, flags) != 0 }
}

/// Styles the native Windows 11 frame: rounded or square corners, and an
/// outline in the theme's border color. Older Windows ignores both.
#[cfg(windows)]
pub fn style_frame(window: &Window, rounded: bool, border: &Color) {
    use windows_sys::Win32::Graphics::Dwm::{
        DWMWA_BORDER_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND, DWMWCP_ROUND,
        DwmSetWindowAttribute,
    };

    let Some(hwnd) = hwnd(window) else {
        return;
    };
    let corners = if rounded {
        DWMWCP_ROUND
    } else {
        DWMWCP_DONOTROUND
    };
    let color = colorref(border);
    // SAFETY: hwnd is this live window's handle, and each value is a 4-byte
    // integer as these attributes expect.
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            (&raw const corners).cast(),
            4,
        );
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR as u32,
            (&raw const color).cast(),
            4,
        );
    }
}

/// A Win32 COLORREF (`0x00bbggrr`).
#[cfg(windows)]
fn colorref(color: &Color) -> u32 {
    let [r, g, b, _] = color.to_f32().map(|c| (c * 255.).round() as u32);
    (b << 16) | (g << 8) | r
}
