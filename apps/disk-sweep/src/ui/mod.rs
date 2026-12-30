//! The egui interface.
//!
//! - `screen`   Dustpanda Disk's screen: its state, its layout, and what each action does
//!   (shared with the Dustpanda hub)
//! - `app`      the standalone window around the screen: top bar, cleanup bar, saving
//! - `screens`  welcome (also while scanning), and the results around the list and map
//! - `views`    what is shown (zoom, selection) and its views: folder list, map, sunburst
//! - `panels`   toolbar (and its menu of places), banners
//! - `cleanup`  the right-click menu (the collector, Trash bin bar and review come from `flows`)
//! - `dialogs`  the hidden space and the locked-folders list (Settings and help come from `flows`)
//! - `theme`    the shared theme (Daylight and Ember); `widgets`, `format` and
//!   `window_buttons` come from the shared UI kit (crates/ui)

mod app;
mod cleanup;
mod dialogs;
mod panels;
mod screen;
mod screens;
#[cfg(test)]
mod tests;
mod theme;
mod views;

pub(crate) use kit::{format, widgets, window_buttons};

use app::App;
#[cfg(test)]
pub(crate) use screen::file_name;
pub(crate) use screen::{Action, Places, REVEAL_LABEL, RecentScan, Scan};
pub use screen::{Screen, ScreenSettings};

/// The app's name and what its scan covers, for the AI helper (the hub uses them too).
pub const AI_HELPER: (&str, &str) = ("Dustpanda Disk", "the folder the person scanned");
pub use views::MapView;

/// Opens the main window and runs until it is closed.
pub fn run() -> eframe::Result {
    let mut viewport = kit::frame::viewport("Dustpanda Disk", [1200.0, 780.0], [900.0, 560.0]);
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
        "Dustpanda Disk",
        options,
        Box::new(|cc| {
            theme::install(&cc.egui_ctx);
            kit::frame::set_app_name(&cc.egui_ctx, "Dustpanda Disk");
            Ok(Box::new(App::new(cc)))
        }),
    )
}
