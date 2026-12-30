//! The egui interface.
//!
//! - `screen`       Dustpanda Dev's screen: its state, its layout and what each action does
//!   (shared with the Dustpanda hub)
//! - `app`          the standalone window around the screen: top bar, cleanup bar, saving
//! - `welcome`      the first page: what each place had to clear, for `flows::first_page`
//! - `results`      the header over the map, the details strip, "nothing to clear"
//! - `list`         the folder panel of a scan: projects and their build folders
//! - `map`          the map: projects, or the build folders of the open one
//! - `places_menu`  the menu under the arrow of "Scan Folder…"

mod app;
mod list;
mod map;
mod places_menu;
mod results;
mod screen;
mod welcome;

#[cfg(test)]
mod tests;

pub use app::App;

/// The app's name and what its scan covers, for the AI helper (the hub uses them too).
pub const AI_HELPER: (&str, &str) = (
    "Dustpanda Dev",
    "the build folders and tool caches Dustpanda Dev found (each one's note says how it comes back). Only those junk folders can be suggested, never a project itself",
);
use kit::theme;
pub use screen::{Probe, Screen, ScreenSettings, SortBy};
use std::path::{Path, PathBuf};

/// Opens the main window and runs until it is closed. A folder given on the command line
/// (`devsweep ~/Projects`) is scanned right away.
pub fn run() -> eframe::Result {
    let folder = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        // Absolute and with symlinks and `..` resolved, so protected places match it.
        .map(|p| std::fs::canonicalize(&p).unwrap_or(p));
    let mut viewport = kit::frame::viewport("Dustpanda Dev", [1100.0, 720.0], [900.0, 560.0]);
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
        "Dustpanda Dev",
        options,
        Box::new(|cc| {
            theme::install(&cc.egui_ctx);
            kit::frame::set_app_name(&cc.egui_ctx, "Dustpanda Dev");
            Ok(Box::new(App::new(cc, folder)))
        }),
    )
}

/// The last part of `path`, or the whole path for a root like "/".
pub fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}
