//! The first page's column, and the recent scans it lists.

use super::icons::{self, Icon};
use super::text_line;
use crate::theme;
use egui::{self, Align2, Rect, Sense, Ui, pos2, vec2};

/// One line of the recent scans.
const RECENT_HEIGHT: f32 = 46.0;
/// How far their icons and dates are set in, so they line up with the words above.
const ROW_INSET: f32 = 1.0;
/// The first page's column: centered, and no wider than this however wide the window.
const COLUMN_WIDTH: f32 = 800.0;
/// Between the column and the edges of a narrow window.
const COLUMN_INSET: f32 = 16.0;

/// The recent scans, a line each. Returns the one clicked.
pub fn recent_rows(ui: &mut Ui, recent: &[RecentRow], width: f32) -> Option<usize> {
    let mut clicked = None;
    for (i, scan) in recent.iter().enumerate() {
        if recent_row(ui, scan, width).clicked() {
            clicked = Some(i);
        }
    }
    clicked
}

/// A recent scan as a line: its name and path, a figure (how big), and when.
fn recent_row(ui: &mut Ui, scan: &RecentRow, width: f32) -> egui::Response {
    let RecentRow {
        name,
        path,
        value,
        when,
    } = scan;
    let p = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(vec2(width, RECENT_HEIGHT), Sense::click());
    let label = format!("Scan {path} again, {value}, {when}");
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
    let painter = ui.painter();
    if response.hovered() {
        // With as much room around the words as in a row that is set in.
        let out = theme::space::ROW_PADDING - ROW_INSET;
        painter.rect_filled(
            rect.expand2(vec2(out, 0.0)),
            theme::radius::CONTROL,
            p.hover,
        );
    }
    painter.hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        egui::Stroke::new(1.0, p.border),
    );
    let left = rect.left() + ROW_INSET;
    let right = rect.right() - ROW_INSET;
    let y = rect.center().y;
    icons::paint(
        painter,
        Rect::from_center_size(pos2(left + 9.0, y), egui::Vec2::splat(16.0)),
        Icon::Folder,
        p.text,
    );
    let room = ((width - 300.0) * 0.7).max(40.0);
    let name = text_line(painter, name, theme::text::strong(), p.text, room);
    let name_width = name.size().x;
    painter.galley(pos2(left + 30.0, y - name.size().y / 2.0), name, p.text);
    let path = text_line(
        painter,
        path,
        theme::text::small(),
        p.text_muted,
        (width - name_width - 300.0).max(40.0),
    );
    painter.galley(
        pos2(left + 30.0 + name_width + 12.0, y - path.size().y / 2.0),
        path,
        p.text_muted,
    );
    painter.text(
        pos2(right, y),
        Align2::RIGHT_CENTER,
        when,
        theme::text::small(),
        p.text_muted,
    );
    painter.text(
        pos2(right - 112.0, y),
        Align2::RIGHT_CENTER,
        value,
        theme::text::strong(),
        p.text,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A recent scan, as the first page lists it.
pub struct RecentRow {
    pub name: String,
    pub path: String,
    /// The figure on the right: how big it was, or what there was to clear.
    pub value: String,
    /// When it was scanned ("3 days ago").
    pub when: String,
}

/// Lays `add` out in the first page's column, and tells it how wide that is.
pub fn column(ui: &mut Ui, add: impl FnOnce(&mut Ui, f32)) {
    let room = ui.available_width();
    let width = (room - 2.0 * COLUMN_INSET).clamp(0.0, COLUMN_WIDTH);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(((room - width) / 2.0).round());
        ui.vertical(|ui| {
            ui.set_width(width);
            add(ui, width);
        });
    });
}
