//! macOS: moves the window buttons (close, minimize, zoom) down so they sit centered in the
//! app's top bar, like a window with a native toolbar, instead of hugging the top edge.
//!
//! macOS lays the buttons out again on its own now and then (resizing, leaving full screen),
//! so `place` is called every frame; it only touches the views when something moved.

#[cfg(target_os = "macos")]
mod mac {
    use objc2::rc::Retained;
    use objc2_app_kit::{NSView, NSWindow, NSWindowButton};
    use objc2_foundation::NSPoint;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    pub struct WindowButtons {
        window: Retained<NSWindow>,
    }

    impl WindowButtons {
        pub fn new(handle: &impl HasWindowHandle) -> Option<Self> {
            let RawWindowHandle::AppKit(handle) = handle.window_handle().ok()?.as_raw() else {
                return None;
            };
            // SAFETY: on macOS the handle's view is the window's live NSView, and eframe
            // calls us on the main thread.
            let view = unsafe { handle.ns_view.cast::<NSView>().as_ref() };
            Some(Self {
                window: view.window()?,
            })
        }

        /// Centers the buttons in a bar `bar_height` points tall, the first one `left` points in.
        pub fn place(&self, bar_height: f64, left: f64) {
            let buttons = [
                NSWindowButton::CloseButton,
                NSWindowButton::MiniaturizeButton,
                NSWindowButton::ZoomButton,
            ]
            .map(|kind| self.window.standardWindowButton(kind));
            let [Some(close), Some(minimize), Some(zoom)] = buttons else {
                return;
            };
            // The buttons live in a title bar view inside a container as tall as the title bar;
            // the container has to grow too, or the buttons would be cut off.
            // SAFETY: reading a view's parent; all of this runs on the main thread.
            let container = unsafe { close.superview().and_then(|v| v.superview()) };
            let Some(container) = container else {
                return;
            };
            let mut frame = container.frame();
            let top = self.window.frame().size.height - bar_height;
            if frame.size.height != bar_height || frame.origin.y != top {
                frame.size.height = bar_height;
                frame.origin.y = top;
                container.setFrame(frame);
            }

            let size = close.frame().size;
            // Keep the system's spacing between the buttons.
            let step = minimize.frame().origin.x - close.frame().origin.x;
            let y = ((bar_height - size.height) / 2.0).round();
            for (i, button) in [close, minimize, zoom].iter().enumerate() {
                let origin = NSPoint::new(left + step * i as f64, y);
                if button.frame().origin != origin {
                    button.setFrameOrigin(origin);
                }
            }
        }
    }
}

#[cfg(target_os = "macos")]
pub use mac::WindowButtons;

/// Other systems draw their own window frame; nothing to move.
#[cfg(not(target_os = "macos"))]
pub struct WindowButtons;

#[cfg(not(target_os = "macos"))]
impl WindowButtons {
    pub fn new(_handle: &impl raw_window_handle::HasWindowHandle) -> Option<Self> {
        None
    }

    pub fn place(&self, _bar_height: f64, _left: f64) {}
}
