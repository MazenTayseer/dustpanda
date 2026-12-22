//! The pieces of a selectable list: its rows, their tick boxes, and the name-and-size line
//! that heads the details of what is selected.

use crate::format;
use crate::theme;
use crate::widgets::{Tick, paint_checkbox};
use egui::{self, Color32, Pos2, Rect, Response, RichText, Sense, Ui, vec2};

/// A row `height` tall across the whole width, with its hover and selection fill;
/// clicking it selects. `label` names it for screen readers.
pub fn list_row(ui: &mut Ui, height: f32, selected: bool, label: &str) -> (Rect, Response) {
    let p = theme::palette(ui.ctx());
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::Role::ListItem, true, selected, label));
    let fill = if selected {
        p.selection
    } else if response.hovered() {
        p.hover
    } else {
        Color32::TRANSPARENT
    };
    ui.painter()
        .rect_filled(rect.shrink2(vec2(8.0, 0.0)), p.r_control, fill);
    (rect, response)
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
    let p = theme::palette(ui.ctx());
    let rect = Rect::from_center_size(at, vec2(16.0, 16.0));
    let on = tick == Tick::On;
    let response = ui
        .interact(rect.expand(4.0), ui.scope_id().with(id), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(if on { words.untick } else { words.tick });
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, words.label));
    paint_checkbox(ui.painter(), rect, tick, p);
    response.clicked()
}

/// A bold name and its size on one line `width` wide: the size at the right, the name
/// cut to fit the rest.
pub fn name_and_size(ui: &mut Ui, name: String, size: u64, width: f32) {
    let p = theme::palette(ui.ctx());
    ui.horizontal(|ui| {
        ui.set_width(width);
        let size_text = format::bytes(size);
        let size_width = ui
            .painter()
            .layout_no_wrap(size_text.clone(), theme::bold(16.0), p.text)
            .size()
            .x;
        ui.scope(|ui| {
            ui.set_max_width(width - size_width - 12.0);
            ui.add(egui::Label::new(RichText::new(name).font(theme::bold(16.0))).truncate());
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(size_text).font(theme::bold(16.0)));
        });
    });
}
