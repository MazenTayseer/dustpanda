//! The type scale (DESIGN.md, Typography): one font per role, so a restyle changes sizes
//! here rather than at every call site. Text that grows with what holds it (map tiles,
//! the sunburst's labels) still picks its own size.

use super::fonts::{bold, heavy, medium, mono, regular, semibold};
use egui::FontId;

/// The one big total in a results header ("306 GB").
pub fn display() -> FontId {
    heavy(38.0)
}

/// The place after the big total ("in sam").
pub fn display_place() -> FontId {
    semibold(19.0)
}

/// The welcome screen's title.
pub fn headline() -> FontId {
    heavy(36.0)
}

/// The title of Tidybara Disk's first page, which also counts while it scans.
pub fn headline_large() -> FontId {
    heavy(40.0)
}

/// The running total while a scan works.
pub fn counter() -> FontId {
    heavy(96.0)
}

/// The title of an empty or waiting pane ("Nothing to clear").
pub fn heading() -> FontId {
    bold(20.0)
}

/// Dialog titles.
pub fn title() -> FontId {
    bold(19.0)
}

/// A heading over a group: "Disks", "Places to look", "Recent".
pub fn section() -> FontId {
    bold(17.0)
}

/// What a screen is for, under its title.
pub fn lede() -> FontId {
    regular(15.0)
}

/// What leads at the size of a lede: a place to scan, a count, a notice's title.
pub fn lede_strong() -> FontId {
    bold(15.0)
}

/// What is typed in the welcome screen's question box.
pub fn question() -> FontId {
    regular(18.0)
}

/// Ordinary text: hints, meta lines, messages.
pub fn body() -> FontId {
    regular(14.0)
}

/// Rows of a list and the parts of a path.
pub fn row() -> FontId {
    medium(14.0)
}

/// A name that leads its row: folders, projects, places.
pub fn strong() -> FontId {
    semibold(14.0)
}

/// Button and switch labels.
pub fn button() -> FontId {
    semibold(14.0)
}

/// Sizes beside rows and short labels ("Folders").
pub fn label() -> FontId {
    medium(13.0)
}

/// The line under a name, and other small text.
pub fn small() -> FontId {
    regular(13.0)
}

/// Small text that leads: a group's name in a list, a chip's name.
pub fn small_strong() -> FontId {
    semibold(13.0)
}

/// Legend labels, tile captions and notes.
pub fn caption() -> FontId {
    regular(12.0)
}

/// A caption that leads: a part's name, a column head.
pub fn caption_strong() -> FontId {
    semibold(12.0)
}

/// Paths and commands.
pub fn code() -> FontId {
    mono(12.0)
}
