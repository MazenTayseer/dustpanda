//! Bars that show how full something is.

use crate::theme::Palette;
use egui::{self, Color32, Rect, vec2};

/// A thin rounded bar showing `fraction` (0 to 1) filled.
pub fn paint_meter(
    painter: &egui::Painter,
    rect: Rect,
    fraction: f32,
    track: Color32,
    fill: Color32,
) {
    let radius = rect.height() / 2.0;
    painter.rect_filled(rect, radius, track);
    let filled = rect.width() * fraction.clamp(0.0, 1.0);
    if filled > 0.5 {
        painter.rect_filled(
            Rect::from_min_size(rect.min, vec2(filled.max(rect.height()), rect.height())),
            radius,
            fill,
        );
    }
}

/// A disk's usage bar: the used part in the size ramp's color for how full it is, so a
/// nearly full disk reads hot.
pub fn paint_usage(painter: &egui::Painter, bar: Rect, fraction: f32, p: &Palette) {
    let fraction = fraction.clamp(0.0, 1.0);
    let step = ((fraction * 6.0) as usize).min(5);
    paint_meter(painter, bar, fraction, p.sunk, p.size[step.max(1)]);
}
