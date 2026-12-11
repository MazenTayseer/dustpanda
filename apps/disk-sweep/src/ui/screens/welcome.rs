//! The first screen: pick a disk, the home folder, a recent scan, or any folder.

use crate::ui::widgets::icons::{self, Icon};
use crate::ui::widgets::{self, Kind};
use crate::ui::{Action, Places, RecentScan, file_name, format, theme};
use eframe::egui::{self, Align2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};
use std::path::PathBuf;

const MAX_WIDTH: f32 = 760.0;
const PLACE_HEIGHT: f32 = 76.0;

/// One place to scan: a disk, or the home folder.
struct Place {
    icon: Icon,
    name: String,
    /// What it is, in capitals under the name ("INTERNAL DISK").
    kind: String,
    /// How full the disk is, with the used and free figures, for disks.
    gauge: Option<(f32, String, String)>,
    /// For folders: what the right side says instead of a gauge.
    note: String,
    path: PathBuf,
}

pub fn show(
    ui: &mut Ui,
    places: &Places,
    recent: &[RecentScan],
    now: u64,
    actions: &mut Vec<Action>,
) {
    let p = theme::palette(ui.ctx());
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        let width = (ui.available_width() - 48.0).min(MAX_WIDTH);
        let side = (ui.available_width() - width) / 2.0;
        let indent = |ui: &mut Ui| ui.add_space(side);
        ui.add_space(40.0);
        ui.horizontal(|ui| {
            indent(ui);
            let (mark, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
            crate::ui::mark::paint_mark(ui.painter(), mark);
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.set_max_width(width - 52.0);
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(RichText::new("See what's using your space").font(theme::bold(30.0)));
                ui.label(
                    RichText::new("Pick a disk or folder. Disk Sweep only reads while it scans; nothing changes until you choose to move something to the Trash.")
                        .font(theme::regular(14.0))
                        .color(p.text_muted),
                );
            });
        });
        ui.add_space(32.0);

        section_label(ui, side, "PLACES TO SCAN");
        for place in places_to_scan(places, recent) {
            ui.horizontal(|ui| {
                indent(ui);
                if show_place(ui, &place, width).clicked() {
                    actions.push(Action::Scan(place.path.clone()));
                }
            });
            ui.add_space(8.0);
        }

        ui.add_space(12.0);
        ui.horizontal(|ui| {
            indent(ui);
            if widgets::button(ui, "Choose a Folder…", Kind::Primary, true).clicked() {
                actions.push(Action::ChooseFolder);
            }
            ui.add_space(4.0);
            ui.label(RichText::new("or drop a folder onto this window").color(p.text_muted));
        });
        if crate::ui::MAC {
            // macOS hides some folders until the app is allowed in; say how up front.
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                indent(ui);
                if widgets::link(ui, "How to let Disk Sweep scan protected folders (Full Disk Access)", 13.0).clicked() {
                    actions.push(Action::ShowFullDiskAccess);
                }
            });
        }

        if !recent.is_empty() {
            ui.add_space(36.0);
            section_label(ui, side, "RECENT");
            for scan in recent {
                ui.horizontal(|ui| {
                    indent(ui);
                    if recent_row(ui, scan, now, width).clicked() {
                        actions.push(Action::Scan(scan.path.clone()));
                    }
                });
            }
        }
        ui.add_space(32.0);
    });
}

/// A heading for a group, in condensed capitals like a sign.
fn section_label(ui: &mut Ui, side: f32, text: &str) {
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

fn places_to_scan(places: &Places, recent: &[RecentScan]) -> Vec<Place> {
    let mut list: Vec<Place> = places
        .volumes
        .iter()
        .map(|v| {
            let used = v.total_bytes.saturating_sub(v.available_bytes);
            Place {
                icon: Icon::Disk,
                name: v.name.clone(),
                kind: if v.removable {
                    "EXTERNAL DISK"
                } else if v.mount_point == "/" {
                    "INTERNAL DISK"
                } else {
                    "DISK"
                }
                .into(),
                gauge: Some((
                    used as f32 / v.total_bytes.max(1) as f32,
                    format!(
                        "{} used of {}",
                        format::bytes(used),
                        format::bytes(v.total_bytes)
                    ),
                    format!("{} free", format::bytes(v.available_bytes)),
                )),
                note: String::new(),
                path: v.mount_point.clone().into(),
            }
        })
        .collect();
    if let Some(home) = &places.home {
        let last = recent.iter().find(|r| &r.path == home);
        list.push(Place {
            icon: Icon::Home,
            name: "Home".into(),
            kind: format!("YOUR FILES · {}", file_name(home).to_uppercase()),
            gauge: None,
            note: last.map_or_else(
                || "Not scanned yet".into(),
                |r| format!("{} at last scan", format::bytes(r.total_size)),
            ),
            path: home.clone(),
        });
    }
    list
}

/// One place as a row: an ink plate with its icon, the name and kind, the disk's gauge
/// (or a note), and a Scan button. The whole row scans.
fn show_place(ui: &mut Ui, place: &Place, width: f32) -> egui::Response {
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
    let name = widgets::text_line(
        painter,
        &place.name,
        theme::semibold(16.0),
        p.text,
        text_right - text_left,
    );
    painter.galley(pos2(text_left, rect.center().y - 20.0), name, p.text);
    let kind = widgets::text_line(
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
            widgets::paint_gauge(painter, bar, *fraction, used, free, p);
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

fn recent_row(ui: &mut Ui, scan: &RecentScan, now: u64, width: f32) -> egui::Response {
    let p = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(vec2(width, 44.0), Sense::click());
    let painter = ui.painter();
    if response.hovered() {
        painter.rect_filled(rect, theme::RADIUS_CONTROL, p.hover);
    }
    let left = rect.left() + 10.0;
    let right = rect.right() - 10.0;
    painter.text(
        pos2(left, rect.top() + 14.0),
        Align2::LEFT_CENTER,
        file_name(&scan.path),
        theme::medium(13.0),
        p.text,
    );
    let path = widgets::text_line(
        painter,
        scan.path.display().to_string(),
        theme::mono(11.0),
        p.text_muted,
        width - 260.0,
    );
    painter.galley(pos2(left, rect.top() + 23.0), path, p.text_muted);
    painter.text(
        pos2(right, rect.center().y),
        Align2::RIGHT_CENTER,
        format::ago(now.saturating_sub(scan.scanned_at)),
        theme::regular(12.0),
        p.text_muted,
    );
    painter.text(
        pos2(right - 110.0, rect.center().y),
        Align2::RIGHT_CENTER,
        format::bytes(scan.total_size),
        theme::mono(12.0),
        p.text,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}
