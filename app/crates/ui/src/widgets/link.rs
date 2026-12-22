//! Text that acts like a link.

use crate::theme;
use egui::{self, Response, Sense, Stroke, Ui, vec2};

/// Text that acts like a link.
pub fn link(ui: &mut Ui, text: &str, size: f32) -> Response {
    let p = theme::palette_in(ui);
    let response = ui.add(
        egui::Label::new(
            egui::RichText::new(text)
                .font(theme::regular(size))
                .color(p.text),
        )
        .selectable(false)
        .sense(Sense::click()),
    );
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    // Links are underlined, so they don't depend on color; hovering thickens the line.
    let r = response.rect;
    ui.painter().line_segment(
        [
            r.left_bottom() + vec2(0.0, 0.5),
            r.right_bottom() + vec2(0.0, 0.5),
        ],
        Stroke::new(if response.hovered() { 1.5 } else { 1.0 }, p.text),
    );
    response
}
