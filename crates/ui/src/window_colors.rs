//! macOS: says that the app draws in sRGB, so its colors look the same on every screen.
//!
//! Without this macOS takes the numbers as the screen's own, and a wide-color screen (every
//! recent MacBook) shows each color stronger than the theme says.

/// Call once, when the window opens. The setting stays when the window moves to another screen.
#[cfg(target_os = "macos")]
pub fn use_srgb(handle: &impl raw_window_handle::HasWindowHandle) {
    use objc2_app_kit::{NSColorSpace, NSView};
    use raw_window_handle::RawWindowHandle;

    let Ok(handle) = handle.window_handle() else {
        return;
    };
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        return;
    };
    // SAFETY: on macOS the handle's view is the window's live NSView, and eframe calls us on
    // the main thread.
    let view = unsafe { handle.ns_view.cast::<NSView>().as_ref() };
    if let Some(window) = view.window() {
        window.setColorSpace(Some(&NSColorSpace::sRGBColorSpace()));
    }
}

/// Other systems already take the colors as sRGB, or leave them to the screen.
#[cfg(not(target_os = "macos"))]
pub fn use_srgb(_handle: &impl raw_window_handle::HasWindowHandle) {}
