//! Window features GPUI doesn't have: staying above other windows, and
//! Windows 11's native corners and outline.

use gpui::Window;
#[cfg(target_os = "linux")]
use gpui::{Pixels, Point};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
#[cfg(windows)]
use vanitty_config::Color;

fn raw_handle(window: &Window) -> Option<RawWindowHandle> {
    Some(HasWindowHandle::window_handle(window).ok()?.as_raw())
}

#[cfg(target_os = "linux")]
type X11Result<T> = Result<T, Box<dyn std::error::Error>>;

/// Asks the X server something about this window, given its and the root's id.
/// False on Wayland or when it fails.
#[cfg(target_os = "linux")]
fn ask_x11(
    window: &Window,
    what: &str,
    ask: impl FnOnce(&x11rb::rust_connection::RustConnection, u32, u32) -> X11Result<()>,
) -> bool {
    use x11rb::connection::Connection as _;

    let Some(RawWindowHandle::Xcb(handle)) = raw_handle(window) else {
        return false;
    };
    x11rb::connect(None)
        .map_err(Into::into)
        .and_then(|(x11, screen)| {
            let root = x11.setup().roots[screen].root;
            ask(&x11, handle.window.get(), root)
        })
        .inspect_err(|error| log::warn!("couldn't {what}: {error}"))
        .is_ok()
}

/// Keeps the window above others, or stops. False where the system won't
/// let apps ask, such as on Wayland.
#[cfg(target_os = "linux")]
pub fn set_always_on_top(window: &Window, on: bool) -> bool {
    use x11rb::protocol::xproto::{ClientMessageEvent, ConnectionExt as _, EventMask};

    ask_x11(window, "set always on top", |x11, id, root| {
        let atom = |name: &str| -> X11Result<u32> {
            Ok(x11.intern_atom(false, name.as_bytes())?.reply()?.atom)
        };
        let (state, above) = (atom("_NET_WM_STATE")?, atom("_NET_WM_STATE_ABOVE")?);
        let message = ClientMessageEvent::new(32, id, state, [u32::from(on), above, 0, 1, 0]);
        let mask = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
        x11.send_event(false, root, mask, message)?.check()?;
        Ok(())
    })
}

/// Moves a new window to where it was asked to open. X11 window managers
/// ignore the place a window is made at.
#[cfg(target_os = "linux")]
pub fn move_to(window: &Window, origin: Point<Pixels>) {
    use x11rb::protocol::xproto::{ConfigureWindowAux, ConnectionExt as _};

    #[allow(clippy::cast_possible_truncation)]
    let device = |value: Pixels| (f32::from(value) * window.scale_factor()).round() as i32;
    let place = ConfigureWindowAux::new()
        .x(device(origin.x))
        .y(device(origin.y));
    ask_x11(window, "move the window", |x11, id, _| {
        x11.configure_window(id, &place)?.check()?;
        Ok(())
    });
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

/// Maximizes the window, or puts it back. GPUI only does the first here.
#[cfg(windows)]
pub fn toggle_zoom(window: &Window) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SW_RESTORE, ShowWindowAsync};

    if !window.is_maximized() {
        window.zoom_window();
    } else if let Some(hwnd) = hwnd(window) {
        // SAFETY: hwnd is this live window's handle.
        unsafe { ShowWindowAsync(hwnd, SW_RESTORE) };
    }
}

/// Maximizes the window, or puts it back.
#[cfg(not(windows))]
pub fn toggle_zoom(window: &Window) {
    window.zoom_window();
}

/// A Win32 COLORREF (`0x00bbggrr`).
#[cfg(windows)]
fn colorref(color: &Color) -> u32 {
    let [r, g, b, _] = color.rgba().map(u32::from);
    (b << 16) | (g << 8) | r
}
