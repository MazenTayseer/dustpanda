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
    /// What it is, under the name ("Your files, sam"). Disks show their usage there instead.
    pub kind: String,
    /// How full the disk is, with the used ("781 GB used of 995 GB") and free figures.
    pub gauge: Option<(f32, String, String)>,
    /// For folders: what the right side says instead of a gauge.
    pub note: String,
}

/// One place as a card: its icon, the name and what it is, the disk's usage bar (or a
/// note), and a Scan button. The whole card scans.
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
        p.r_panel,
        if hovered && p.dark { p.hover } else { p.bg },
        Stroke::new(1.0, if hovered { p.border_strong } else { p.bg }),
        StrokeKind::Inside,
    );
    let inner = rect.shrink2(vec2(20.0, 0.0));

    let icon = Rect::from_min_size(
        pos2(inner.left(), rect.center().y - 10.0),
        Vec2::splat(20.0),
    );
    icons::paint(painter, icon, place.icon, p.text);

    // The Scan button: drawn, since the whole card is the click target.
    let label = painter.layout_no_wrap("Scan".into(), theme::semibold(14.0), p.accent_fill_text);
    let button = Rect::from_min_size(
        pos2(
            inner.right() - label.size().x - 34.0,
            rect.center().y - theme::CONTROL_HEIGHT / 2.0,
        ),
        vec2(label.size().x + 34.0, theme::CONTROL_HEIGHT),
    );
    let fill = if hovered {
        p.accent_fill.gamma_multiply(0.9)
    } else {
        p.accent_fill
    };
    painter.rect_filled(button, p.r_control, fill);
    painter.galley(
        button.center() - label.size() / 2.0,
        label,
        p.accent_fill_text,
    );

    let text_left = icon.right() + 18.0;
    let right = button.left() - 16.0;
    let gauge_width = (right - text_left - 230.0).min(230.0);
    let show_gauge = place.gauge.is_some() && gauge_width >= 100.0;
    let text_right = if show_gauge {
        right - gauge_width - 24.0
    } else {
        right - 160.0
    };
    let name = text_line(
        painter,
        &place.name,
        theme::semibold(16.0),
        p.text,
        text_right - text_left,
    );
    painter.galley(pos2(text_left, rect.center().y - 20.0), name, p.text);
    let under = match &place.gauge {
        Some((_, used, _)) => used.as_str(),
        None => place.kind.as_str(),
    };
    let under = text_line(
        painter,
        under,
        theme::regular(13.0),
        p.text_muted,
        text_right - text_left,
    );
    painter.galley(pos2(text_left, rect.center().y + 3.0), under, p.text_muted);

    match &place.gauge {
        Some((fraction, _, free)) if show_gauge => {
            let bar = Rect::from_min_size(
                pos2(right - gauge_width, rect.center().y - 11.0),
                vec2(gauge_width, 8.0),
            );
            super::paint_usage(painter, bar, *fraction, p);
            painter.text(
                pos2(right, rect.center().y + 12.0),
                Align2::RIGHT_CENTER,
                free,
                theme::medium(13.0),
                p.text,
            );
        }
        Some((_, _, free)) => {
            painter.text(
                pos2(right, rect.center().y),
                Align2::RIGHT_CENTER,
                free,
                theme::medium(13.0),
                p.text,
            );
        }
        None => {
            painter.text(
                pos2(right, rect.center().y),
                Align2::RIGHT_CENTER,
                &place.note,
                theme::medium(13.0),
                p.text,
            );
        }
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A heading for a group of places ("Disks", "Recent").
pub fn section_label(ui: &mut Ui, side: f32, text: &str) {
    let p = theme::palette(ui.ctx());
    ui.horizontal(|ui| {
        ui.add_space(side);
        ui.label(RichText::new(text).font(theme::bold(17.0)).color(p.text));
    });
    ui.add_space(6.0);
}

/// A recent scan as a line: its name and path, a figure (how big), and when.
pub fn recent_row(
    ui: &mut Ui,
    name: &str,
    path: &str,
    value: &str,
    when: &str,
    width: f32,
) -> egui::Response {
    let p = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(vec2(width, 46.0), Sense::click());
    let painter = ui.painter();
    if response.hovered() {
        painter.rect_filled(rect, p.r_control, p.hover);
    }
    painter.hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        egui::Stroke::new(1.0, p.border),
    );
    let left = rect.left() + 18.0;
    let right = rect.right() - 18.0;
    let y = rect.center().y;
    icons::paint(
        painter,
        Rect::from_center_size(pos2(left + 9.0, y), egui::Vec2::splat(16.0)),
        Icon::Folder,
        p.text,
    );
    let name = painter.layout_no_wrap(name.to_string(), theme::semibold(14.0), p.text);
    let name_width = name.size().x;
    painter.galley(pos2(left + 30.0, y - name.size().y / 2.0), name, p.text);
    let path = text_line(
        painter,
        path,
        theme::regular(13.0),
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
        theme::regular(13.0),
        p.text_muted,
    );
    painter.text(
        pos2(right - 112.0, y),
        Align2::RIGHT_CENTER,
        value,
        theme::semibold(14.0),
        p.text,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}
