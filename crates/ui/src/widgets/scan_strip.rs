//! A strip of tiles in the size colors, with a light running across like a scanner's:
//! something is being scanned.

use crate::{motion, theme};
use egui::{self, Color32, Rect, Sense, Ui, Vec2, pos2, vec2};

const COUNT: usize = 24;

/// How a strip's tiles look.
pub struct StripTiles {
    pub gap: f32,
    pub radius: u8,
    /// A tile the light isn't on.
    pub rest: Color32,
}

/// The strip, filling `size`. The light stays in the middle for people who asked for less
/// motion, so show counts that go up beside it.
pub fn scan_strip(ui: &mut Ui, size: Vec2, tiles: &StripTiles) {
    let p = theme::palette_in(ui);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "Scanning"));
    let count = COUNT as f32;
    let center = if motion::reduced(ui.ctx()) {
        (count - 1.0) / 2.0
    } else {
        ui.ctx().request_repaint();
        let t = ui.input(|i| i.time) as f32;
        ((t / 2.2).fract() * (count + 12.0)) - 6.0
    };
    let width = (rect.width() - (count - 1.0) * tiles.gap) / count;
    for i in 0..COUNT {
        let left = rect.left() + i as f32 * (width + tiles.gap);
        let distance = (i as f32 - center).abs();
        let color = if distance > 5.5 {
            tiles.rest
        } else {
            p.size[(5.0 - distance).round().clamp(0.0, 5.0) as usize]
        };
        let tile = Rect::from_min_size(pos2(left, rect.top()), vec2(width, rect.height()));
        ui.painter().rect_filled(tile, tiles.radius, color);
    }
}
