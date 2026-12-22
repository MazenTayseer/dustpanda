//! A chart's color ramp explained, and the small swatches that repeat its colors.

use super::text_line;
use crate::theme::{self, Palette};
use egui::{self, Align2, Color32, CornerRadius, Rect, Stroke, StrokeKind, pos2, vec2};

/// A small colored square with a thin edge, marking an item's color in lists and chips.
/// The edge keeps the darkest ramp steps visible on a dark panel.
pub fn paint_swatch(painter: &egui::Painter, rect: Rect, color: Color32, p: &Palette) {
    painter.rect(
        rect,
        2,
        color,
        Stroke::new(1.0, theme::mix(color, p.text, 0.25).gamma_multiply(0.6)),
        StrokeKind::Inside,
    );
}

/// The legend of a ramp: its title above six blocks, each named below. `rect` is the
/// whole legend.
pub fn paint_legend(
    painter: &egui::Painter,
    rect: Rect,
    title: &str,
    colors: &[Color32; 6],
    labels: &[impl AsRef<str>],
    p: &Palette,
) {
    painter.text(
        rect.left_top(),
        Align2::LEFT_TOP,
        title,
        theme::text::caption(),
        p.text_muted,
    );
    let w = rect.width() / 6.0;
    let bar_top = rect.top() + 21.0;
    for (i, color) in colors.iter().enumerate() {
        let r = Rect::from_min_size(pos2(rect.left() + i as f32 * w, bar_top), vec2(w, 9.0));
        let radius = CornerRadius {
            nw: if i == 0 { 3 } else { 0 },
            sw: if i == 0 { 3 } else { 0 },
            ne: if i == 5 { 3 } else { 0 },
            se: if i == 5 { 3 } else { 0 },
        };
        painter.rect_filled(r, radius, *color);
    }
    // Each name starts under its block, or just after the one before when that ran
    // long; the last ends at the legend's right edge.
    let font = theme::regular(11.5);
    let y = bar_top + 15.0;
    let mut cursor = rect.left();
    for (i, label) in labels.iter().take(6).enumerate() {
        let start = (rect.left() + i as f32 * w).max(cursor);
        if i == 5 {
            let galley = text_line(
                painter,
                label.as_ref(),
                font.clone(),
                p.text_muted,
                rect.right() - cursor,
            );
            painter.galley(
                pos2(rect.right() - galley.size().x, y),
                galley,
                p.text_muted,
            );
        } else {
            let end = rect.left() + (i as f32 + if i == 0 { 1.6 } else { 1.0 }) * w - 4.0;
            let galley = text_line(
                painter,
                label.as_ref(),
                font.clone(),
                p.text_muted,
                end - start,
            );
            cursor = start + galley.size().x + 8.0;
            painter.galley(pos2(start, y), galley, p.text_muted);
        }
    }
}

/// How tall `paint_legend` draws.
pub const LEGEND_HEIGHT: f32 = 44.0;
