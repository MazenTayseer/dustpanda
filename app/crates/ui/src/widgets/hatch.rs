//! Stripes for space that is in use but not in a folder, so it never reads as a file
//! or folder with a color of its own.

use crate::theme::Palette;
use egui::{self, Rect, Stroke, StrokeKind, pos2, vec2};

/// Fills `rect` with wide slanted stripes and an edge.
pub fn paint_hatch(painter: &egui::Painter, rect: Rect, radius: u8, p: &Palette) {
    painter.rect_filled(rect, radius, p.tm_group);
    stripes(painter, rect, 14.0, Stroke::new(4.0, p.tm_stripe));
    let edge = Stroke::new(1.0, p.border_strong);
    painter.rect_stroke(rect, radius, edge, StrokeKind::Inside);
}

/// The same at the size of an icon or a thin bar, in ink that shows on any ground.
pub fn paint_hatch_swatch(painter: &egui::Painter, rect: Rect, p: &Palette) {
    painter.rect_filled(rect, 3, p.bg);
    stripes(painter, rect, 4.5, Stroke::new(1.4, p.text));
    painter.rect_stroke(rect, 3, Stroke::new(1.0, p.text), StrokeKind::Inside);
}

fn stripes(painter: &egui::Painter, rect: Rect, step: f32, stroke: Stroke) {
    let clip = painter.with_clip_rect(rect.shrink(0.5).intersect(painter.clip_rect()));
    let slant = vec2(rect.height(), -rect.height());
    let mut x = rect.left() - rect.height() + step / 2.0;
    while x < rect.right() {
        // A little longer at both ends, so the cut-off corners fall outside.
        let (from, over) = (pos2(x, rect.bottom()), vec2(4.0, -4.0));
        clip.line_segment([from - over, from + slant + over], stroke);
        x += step;
    }
}
