//! The ring around what the keyboard is on.
//!
//! One ring for everything that takes focus, drawn at the end of the frame around whatever
//! has it, so no control can be missed and none draws its own. A click never moves focus in
//! egui, so the ring shows only for people using the keyboard (or a screen reader).

use crate::theme;
use egui::{Rect, Stroke, StrokeKind, Ui};

/// The ring's line, and the line around it that keeps it visible on any color.
const LINE: f32 = 2.0;
const EDGE: f32 = 1.5;
/// Between what is focused and its ring.
const GAP: f32 = 1.0;

/// Draws the ring. Runs once at the end of every pass (see `theme::install`).
pub(crate) fn draw_ring(ui: &mut Ui) {
    let ctx = ui.ctx();
    let Some(id) = ctx.memory(|m| m.focused()) else {
        return;
    };
    // A text field shows its own outline and a caret.
    if ctx.text_edit_focused() {
        return;
    }
    let Some(focused) = ctx.read_response(id) else {
        return;
    };
    // Only the part that shows: a row half scrolled away is ringed where it is seen.
    let at = focused.interact_rect;
    if !at.is_positive() {
        return;
    }
    let window = ctx.content_rect().shrink(LINE + EDGE);
    let ring = at.expand(GAP).intersect(window);
    let p = theme::palette(ctx);
    let radius = theme::radius::CONTROL + GAP as u8;
    let painter = ctx.layer_painter(focused.layer_id);
    let line = |rect: Rect, radius: u8, width: f32, color| {
        painter.rect_stroke(rect, radius, Stroke::new(width, color), StrokeKind::Outside);
    };
    // Two lines, dark and light: whatever is behind, one of them stands out.
    line(ring, radius, LINE, p.accent);
    line(ring.expand(LINE), radius + LINE as u8, EDGE, p.focus_edge);
}
