//! The egui interface.
//!
//! - `screen`   Dustpanda Apps' screen: its state, its layout and what each action does
//!   (shared with the Dustpanda hub)
//! - `app`      the standalone window around the screen: top bar, cleanup bar, saving
//! - `list`     the app panel: Installed and Already removed, search, the apps and their
//!   pieces, and the details strip under it
//! - `shelves`  the map of every app: a shelf per age, each app a block sized by its space
//! - `opened`   one app taken apart: its ring, the list of what goes with it, and the
//!   "still open" banner
//! - `icons`    the apps' own icons, read beside the window
//! - `header`   the figure over the map and the age legend; the waiting and empty states

mod app;
mod header;
mod icons;
mod list;
mod opened;
mod screen;
mod shelves;

#[cfg(test)]
mod tests;

pub use app::App;

/// The app's name and what its scan covers, for the AI helper (the hub uses them too).
pub const AI_HELPER: (&str, &str) = (
    "Dustpanda Apps",
    "the apps installed on this Mac and the files they keep in the Library. Only whole apps can be suggested: clearing one moves the app and everything it keeps to the Trash",
);
use eframe::egui::{self, Align2, Color32, Rect, pos2};
use kit::theme;
pub use screen::{Screen, ScreenSettings};
use std::path::PathBuf;

/// Opens the main window and runs until it is closed. An app given on the command line
/// (`leftovers /Applications/Zoom.app`) is opened once the apps are found.
pub fn run() -> eframe::Result {
    let chosen = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        // Absolute and with symlinks and `..` resolved, so protected places match it.
        .map(|p| std::fs::canonicalize(&p).unwrap_or(p));
    let mut viewport = kit::frame::viewport("Dustpanda Apps", [1200.0, 780.0], [960.0, 600.0]);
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
        "Dustpanda Apps",
        options,
        Box::new(|cc| {
            theme::install(&cc.egui_ctx);
            kit::frame::set_app_name(&cc.egui_ctx, "Dustpanda Apps");
            Ok(Box::new(App::new(cc, chosen)))
        }),
    )
}

/// The calm colors app tiles are filled with, picked by name so an app keeps its color.
/// They mark which app is which and mean nothing else, so they stay out of the charts.
const TILE_COLORS: [Color32; 8] = [
    Color32::from_rgb(0x30, 0x5c, 0x90),
    Color32::from_rgb(0x00, 0x7c, 0x6b),
    Color32::from_rgb(0x93, 0x4b, 0x80),
    Color32::from_rgb(0xa4, 0x57, 0x21),
    Color32::from_rgb(0x49, 0x4f, 0x94),
    Color32::from_rgb(0x4f, 0x6c, 0x24),
    Color32::from_rgb(0x97, 0x39, 0x49),
    Color32::from_rgb(0x2c, 0x70, 0x89),
];

/// An app's tile: its own icon, or until that is read (or when it has none) a rounded
/// square in its color with its first letter. A removed app's tile is only an outline,
/// since the app itself is gone.
pub fn paint_tile(
    painter: &egui::Painter,
    rect: Rect,
    name: &str,
    removed: bool,
    icon: Option<&egui::TextureHandle>,
) {
    if let Some(icon) = icon {
        // Mac icons keep a clear edge of about a tenth, which the letter tiles don't have.
        let rect = rect.expand(rect.width() * 0.1);
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        painter.image(icon.id(), rect, whole, Color32::WHITE);
        return;
    }
    let hash = name
        .bytes()
        .fold(0u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b)));
    let color = TILE_COLORS[hash as usize % TILE_COLORS.len()];
    let radius = (rect.width() * 0.24) as u8;
    let letter = name
        .chars()
        .find(|c| c.is_alphanumeric())
        .map_or_else(String::new, |c| c.to_uppercase().collect());
    let font = theme::bold(rect.height() * 0.56);
    if removed {
        let p = theme::palette(painter.ctx());
        painter.rect_stroke(
            rect.shrink(0.5),
            radius,
            egui::Stroke::new(1.0, p.text_muted),
            egui::StrokeKind::Inside,
        );
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            letter,
            font,
            p.text_muted,
        );
    } else {
        painter.rect_filled(rect, radius, color);
        painter.text(
            pos2(rect.center().x, rect.center().y + 0.5),
            Align2::CENTER_CENTER,
            letter,
            font,
            Color32::WHITE,
        );
    }
}

/// How long ago, in a few letters: "today", "2 days", "3 wk", "11 mo", "2 yr".
pub fn short_age(seconds: u64) -> String {
    let days = seconds / 86_400;
    match days {
        0 => "today".into(),
        1 => "1 day".into(),
        2..=13 => format!("{days} days"),
        14..=59 => format!("{} wk", days / 7),
        60..=364 => format!("{} mo", days / 30),
        _ => format!("{} yr", days / 365),
    }
}
