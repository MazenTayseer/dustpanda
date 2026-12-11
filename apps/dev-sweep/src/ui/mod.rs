//! The egui interface.
//!
//! - `app`  the app state and the screen layout, in the shared frame (`kit::frame`)

mod app;
#[cfg(test)]
mod tests;

use app::App;
use kit::theme;

/// Opens the main window and runs until it is closed.
pub fn run() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: kit::frame::viewport("Dev Sweep", [1100.0, 720.0], [900.0, 560.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Dev Sweep",
        options,
        Box::new(|cc| {
            theme::install(&cc.egui_ctx);
            Ok(Box::new(App::new(cc)))
        }),
    )
}
