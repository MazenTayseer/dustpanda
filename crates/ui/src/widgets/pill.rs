//! A small label beside a title.

use crate::theme;
use egui::{self, Role, Sense, Ui, WidgetInfo, vec2};

/// A small muted label on a sunk ground, beside a title.
pub fn pill(ui: &mut Ui, text: &str) {
    let p = theme::palette_in(ui);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), theme::medium(12.0), p.text_muted);
    let (rect, response) =
        ui.allocate_exact_size(vec2(galley.size().x + 16.0, 22.0), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
    ui.painter()
        .rect_filled(rect, theme::radius::CONTROL.min(6), p.sunk);
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, p.text_muted);
}
