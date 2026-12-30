//! Checkboxes, and the tick that marks what is in Cleanup.

use super::icons::{self, Icon};
use crate::theme::{self, Palette};
use egui::{self, Color32, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, vec2};

/// How a checkbox is ticked.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tick {
    Off,
    On,
    /// Some of what it stands for is ticked.
    Some,
}

/// A checkbox (round-cornered square) in `rect`: an outline when off, filled with a tick
/// (or a dash) when on.
pub fn paint_checkbox(painter: &egui::Painter, rect: Rect, tick: Tick, p: &Palette) {
    let radius = (rect.width() * 0.28).round() as u8;
    match tick {
        Tick::Off => {
            painter.rect(
                rect,
                radius,
                Color32::TRANSPARENT,
                Stroke::new(1.5, p.text_muted),
                StrokeKind::Inside,
            );
        }
        Tick::On | Tick::Some => {
            painter.rect_filled(rect, radius, p.accent_fill);
            let icon = if tick == Tick::On {
                Icon::Check
            } else {
                Icon::Dash
            };
            icons::paint(painter, rect.shrink(2.0), icon, p.accent_fill_text);
        }
    }
}

/// The Cleanup badge in a map tile's corner: a tick on a square in `got`.
pub fn paint_tick_badge(painter: &egui::Painter, rect: Rect, p: &Palette) {
    let ink = if p.dark {
        Color32::BLACK
    } else {
        Color32::WHITE
    };
    painter.rect(rect, 3, p.got, Stroke::new(1.5, ink), StrokeKind::Outside);
    icons::paint(painter, rect.shrink(2.5), Icon::Check, ink);
}

/// What a tick box says: its name, and the hint for ticking and for unticking it.
pub struct TickWords<'a> {
    pub label: &'a str,
    pub tick: &'a str,
    pub untick: &'a str,
}

/// A tick box centered on `at` (inside a row, which keeps its own click). Returns whether
/// it was clicked.
pub fn tick_box(
    ui: &Ui,
    at: Pos2,
    id: impl std::hash::Hash + std::fmt::Debug,
    tick: Tick,
    words: &TickWords<'_>,
) -> bool {
    let space = box_at(at).expand(4.0);
    tick_box_in(ui, space, at, id, tick, words)
}

/// A tick box centered on `at` with `text` after it, which ticks it too. Returns whether it
/// was clicked. A screen reader reads the label in `words`.
pub fn tick_box_with_text(
    ui: &Ui,
    at: Pos2,
    id: impl std::hash::Hash + std::fmt::Debug,
    tick: Tick,
    text: &str,
    words: &TickWords<'_>,
) -> bool {
    let p = theme::palette(ui.ctx());
    let left = egui::pos2(box_at(at).right() + 8.0, at.y);
    let font = theme::text::strong();
    let text = ui
        .painter()
        .text(left, egui::Align2::LEFT_CENTER, text, font, p.text);
    let space = box_at(at).expand(4.0).union(text);
    tick_box_in(ui, space, at, id, tick, words)
}

/// The square of a tick box centered on `at`.
fn box_at(at: Pos2) -> Rect {
    Rect::from_center_size(at, vec2(16.0, 16.0))
}

/// A tick box centered on `at` that takes clicks anywhere in `space`.
fn tick_box_in(
    ui: &Ui,
    space: Rect,
    at: Pos2,
    id: impl std::hash::Hash + std::fmt::Debug,
    tick: Tick,
    words: &TickWords<'_>,
) -> bool {
    let p = theme::palette(ui.ctx());
    let on = tick == Tick::On;
    let response = ui
        .interact(space, ui.scope_id().with(id), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(if on { words.untick } else { words.tick });
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, words.label));
    paint_checkbox(ui.painter(), box_at(at), tick, p);
    response.clicked()
}
