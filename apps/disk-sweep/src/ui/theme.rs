//! The shared Cleaning Kits theme (`kit::theme`), plus Disk Sweep's own part: which chart
//! color and name each file type gets.

pub use kit::theme::*;

use crate::scan::FileType;
use eframe::egui::Color32;

/// The order of the chart colors: file type `i` takes `Palette::data[i]`.
const TYPE_ORDER: [FileType; 8] = [
    FileType::Video,
    FileType::Code,
    FileType::Archive,
    FileType::App,
    FileType::Image,
    FileType::Audio,
    FileType::Document,
    FileType::Data,
];

/// `palette.type_color(t)`: the chart color of a file type.
pub trait TypeColor {
    fn type_color(&self, t: FileType) -> Color32;
}

impl TypeColor for Palette {
    fn type_color(&self, t: FileType) -> Color32 {
        let index = TYPE_ORDER
            .iter()
            .position(|&x| x == t)
            .unwrap_or(usize::MAX);
        self.data_color(index)
    }
}

pub fn type_label(t: FileType) -> &'static str {
    match t {
        FileType::Image => "Images",
        FileType::Video => "Video",
        FileType::Audio => "Audio",
        FileType::Document => "Documents",
        FileType::Archive => "Archives",
        FileType::Code => "Code",
        FileType::App => "Apps",
        FileType::Data => "Data",
        FileType::Other => "Other",
    }
}
