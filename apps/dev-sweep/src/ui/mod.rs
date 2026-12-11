//! The egui interface.
//!
//! - `app`          the app state, the screen layout and what each action does
//! - `welcome`      the first screen: places to look in, recent scans, any folder
//! - `results`      the header of a finished scan: the junk total, its bar and legend
//! - `list`         the projects and their junk folders, and the selection strip under them
//! - `map`          the treemap: projects, and the junk folders inside each
//! - `places_menu`  the menu under the arrow of "Scan Folder…"
//! - `mark`         the app's mark (the icon, drawn in code)

mod app;
mod list;
mod map;
mod mark;
mod places_menu;
mod results;
mod welcome;

pub use app::App;
use kit::theme;
use std::path::{Path, PathBuf};

/// Opens the main window and runs until it is closed. A folder given on the command line
/// (`devsweep ~/Projects`) is scanned right away.
pub fn run() -> eframe::Result {
    let folder = std::env::args_os().nth(1).map(PathBuf::from);
    let mut viewport = kit::frame::viewport("Dev Sweep", [1100.0, 720.0], [900.0, 560.0]);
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
        "Dev Sweep",
        options,
        Box::new(|cc| {
            theme::install(&cc.egui_ctx);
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
