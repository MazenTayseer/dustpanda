//! Rows for the apps' popup menus (the places under "Scan Folder…", bulk actions).

use super::icons::{self, Icon};
use crate::theme;
use egui::{self, Rect, Sense, Ui, Vec2, pos2, vec2};

/// A small gray section title.
pub fn heading(ui: &mut Ui, title: &str) {
    let p = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, title));
    ui.painter().text(
        pos2(rect.left() + 8.0, rect.center().y + 2.0),
        egui::Align2::LEFT_CENTER,
        title,
        theme::medium(11.0),
        p.text_faint,
    );
}

/// One menu item: icon, name, and a figure on the right (empty for none). `current`
/// marks the item that is in use now (the place being shown).
pub fn row(ui: &mut Ui, icon: Icon, name: &str, value: &str, current: bool) -> egui::Response {
    let p = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::MenuItem, true, name));
    let painter = ui.painter();
    let fill = if response.hovered() {
        p.hover
    } else if current {
        p.selection
    } else {
        egui::Color32::TRANSPARENT
    };
    painter.rect_filled(rect, theme::RADIUS_CONTROL, fill);

    let left = rect.left() + 8.0;
    let y = rect.center().y;
    let tint = if current { p.accent } else { p.text_muted };
    icons::paint(
        painter,
        Rect::from_center_size(pos2(left + 8.0, y), Vec2::splat(15.0)),
        icon,
        tint,
    );

    let right = rect.right() - 8.0;
    let mut room = right - (left + 26.0);
    if !value.is_empty() {
        let galley = painter.layout_no_wrap(value.to_string(), theme::mono(11.0), p.text_muted);
        room -= galley.size().x + 12.0;
        painter.galley(
            pos2(right - galley.size().x, y - galley.size().y / 2.0),
            galley,
            p.text_muted,
        );
    }
    let galley = super::text_line(painter, name, theme::medium(13.0), p.text, room);
    painter.galley(pos2(left + 26.0, y - galley.size().y / 2.0), galley, p.text);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}
