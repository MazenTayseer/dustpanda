//! The egui interface.
//!
//! - `app`      the app state, the screen layout, and what each action does
//! - `screens`  welcome, scanning, and the results around the list and map
//! - `views`    what is shown (zoom, selection) and its views: folder list, treemap, sunburst
//! - `panels`   toolbar (and its menu of places), banners
//! - `cleanup`  the cleanup collector, its bar, the review, the right-click menu
//! - `dialogs`  settings and help dialogs
//! - `mark`     the app's mark (the icon, drawn in code)
//! - `theme`    the shared theme plus file-type colors; `widgets`, `format` and
//!   `window_buttons` come from the shared UI kit (crates/ui)

mod app;
mod cleanup;
mod dialogs;
mod mark;
mod panels;
mod screens;
#[cfg(test)]
mod tests;
mod theme;
mod views;

pub(crate) use kit::{format, widgets, window_buttons};

use app::App;
pub(crate) use app::{Action, MAC, Places, REVEAL_LABEL, RecentScan, Scan, file_name};
use eframe::egui;

/// Opens the main window and runs until it is closed.
pub fn run() -> eframe::Result {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Disk Sweep")
        .with_inner_size([1200.0, 780.0])
        .with_min_inner_size([900.0, 560.0])
        .with_drag_and_drop(true);
    if let Ok(icon) =
        eframe::icon_data::from_png_bytes(include_bytes!("../../assets/icons/icon.png"))
    {
        viewport = viewport.with_icon(icon);
    }
    if MAC {
        viewport = viewport
            .with_fullsize_content_view(true)
            .with_titlebar_shown(false)
            .with_title_shown(false);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "Disk Sweep",
        options,
        Box::new(|cc| {
            theme::install(&cc.egui_ctx);
            Ok(Box::new(App::new(cc)))
        }),
    )
}
