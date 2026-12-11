//! Places to scan, as rows: the welcome screens of the apps list disks and folders with
//! these, under a `section_label`.

use super::icons::{self, Icon};
use super::text_line;
use crate::theme;
use egui::{self, Align2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

const PLACE_HEIGHT: f32 = 76.0;

/// One place to scan, as its row shows it.
pub struct PlaceRow {
    pub icon: Icon,
    pub name: String,
    /// What it is, in capitals under the name ("INTERNAL DISK").
    pub kind: String,
    /// How full the disk is, with the used and free figures, for disks.
    pub gauge: Option<(f32, String, String)>,
    /// For folders: what the right side says instead of a gauge.
    pub note: String,
}

/// One place as a row: an ink plate with its icon, the name and kind, the disk's gauge
/// (or a note), and a Scan button. The whole row scans.
pub fn place_row(ui: &mut Ui, place: &PlaceRow, width: f32) -> egui::Response {
    let p = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(vec2(width, PLACE_HEIGHT), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Scan {}", place.name))
    });
    let hovered = response.hovered();
    let painter = ui.painter();
    painter.rect(
        rect,
        theme::RADIUS_PANEL,
        p.bg,
        Stroke::new(1.0, if hovered { p.border_strong } else { p.border }),
        StrokeKind::Inside,
    );
    let inner = rect.shrink2(vec2(18.0, 0.0));

    let plate = Rect::from_min_size(
        pos2(inner.left(), rect.center().y - 20.0),
        Vec2::splat(40.0),
    );
    painter.rect_filled(plate, theme::RADIUS_CONTROL, p.text);
    icons::paint(painter, plate.shrink(11.0), place.icon, p.bg);

    // The Scan button: drawn, since the whole row is the click target.
    let label = painter.layout_no_wrap("Scan".into(), theme::semibold(14.0), p.text);
    let button = Rect::from_min_size(
        pos2(
            inner.right() - label.size().x - 32.0,
            rect.center().y - theme::CONTROL_HEIGHT / 2.0,
        ),
        vec2(label.size().x + 32.0, theme::CONTROL_HEIGHT),
    );
    let (fill, ink) = if hovered {
        (p.text, p.bg)
    } else {
        (p.bg, p.text)
    };
    painter.rect(
        button,
        theme::RADIUS_CONTROL,
        fill,
        Stroke::new(2.0, p.text),
        StrokeKind::Inside,
    );
    painter.text(
        button.center(),
        Align2::CENTER_CENTER,
        "Scan",
        theme::semibold(14.0),
        ink,
    );

    let text_left = plate.right() + 14.0;
    let right = button.left() - 24.0;
    let gauge_width = (right - text_left - 190.0).min(300.0);
    let text_right = if place.gauge.is_some() && gauge_width >= 140.0 {
        right - gauge_width - 24.0
    } else {
        right
    };
    let name = text_line(
        painter,
        &place.name,
        theme::semibold(16.0),
        p.text,
        text_right - text_left,
    );
    painter.galley(pos2(text_left, rect.center().y - 20.0), name, p.text);
    let kind = text_line(
        painter,
        &place.kind,
        theme::condensed(12.0),
        p.text_muted,
        text_right - text_left,
    );
    painter.galley(pos2(text_left, rect.center().y + 4.0), kind, p.text_muted);

    match &place.gauge {
        Some((fraction, used, free)) if gauge_width >= 140.0 => {
            let bar = Rect::from_min_size(
                pos2(right - gauge_width, rect.center().y - 14.0),
                vec2(gauge_width, 12.0),
            );
            super::paint_gauge(painter, bar, *fraction, used, free, p);
        }
        Some(..) => {}
        None => {
            painter.text(
                pos2(right, rect.center().y),
                Align2::RIGHT_CENTER,
                &place.note,
                theme::regular(13.0),
                p.text_muted,
            );
        }
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A heading for a group, in condensed capitals like a sign.
pub fn section_label(ui: &mut Ui, side: f32, text: &str) {
    let p = theme::palette(ui.ctx());
    ui.horizontal(|ui| {
        ui.add_space(side);
        ui.label(
            RichText::new(text)
                .font(theme::condensed(13.0))
                .color(p.text_muted),
        );
    });
    ui.add_space(4.0);
}
