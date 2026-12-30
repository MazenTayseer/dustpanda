//! The hub's window.
//!
//! - `app`   the sections, the shared basket and its review, and what is saved
//! - `rail`  the column of sections on the left, with the disk's free space at its foot

mod app;
mod rail;
#[cfg(test)]
mod tests;

pub use app::{App, Section};
use kit::theme;

/// The smallest the window gets.
const SMALLEST: [f32; 2] = [1000.0, 600.0];

/// Tells the shared parts which app this is and its version.
fn introduce(ctx: &eframe::egui::Context) {
    kit::frame::set_app_name(ctx, "Dustpanda");
    kit::frame::set_release(ctx, env!("CARGO_PKG_VERSION"));
}

/// Opens the main window and runs until it is closed.
pub fn run() -> eframe::Result {
    let mut viewport = kit::frame::viewport("Dustpanda", [1300.0, 800.0], SMALLEST);
    if let Ok(icon) =
        eframe::icon_data::from_png_bytes(include_bytes!("../../assets/icons/icon.png"))
    {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "Dustpanda",
        options,
        Box::new(|cc| {
            theme::install(&cc.egui_ctx);
            introduce(&cc.egui_ctx);
            Ok(Box::new(App::new(cc)))
        }),
    )
}
