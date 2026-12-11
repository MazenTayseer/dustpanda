//! The first screen: pick a disk, the home folder, a recent scan, or any folder.

use crate::ui::widgets::icons::Icon;
use crate::ui::widgets::places::{PlaceRow, place_row, section_label};
use crate::ui::widgets::{self, Kind};
use crate::ui::{Action, Places, RecentScan, file_name, format, theme};
use eframe::egui::{self, Align2, RichText, Sense, Ui, Vec2, pos2, vec2};
use std::path::PathBuf;

const MAX_WIDTH: f32 = 760.0;

/// One place to scan: a disk, or the home folder, and the row that shows it.
struct Place {
    row: PlaceRow,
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
                if place_row(ui, &place.row, width).clicked() {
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

fn places_to_scan(places: &Places, recent: &[RecentScan]) -> Vec<Place> {
    let mut list: Vec<Place> = places
        .volumes
        .iter()
        .map(|v| {
            let used = v.total_bytes.saturating_sub(v.available_bytes);
            Place {
                row: PlaceRow {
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
                },
                path: v.mount_point.clone().into(),
            }
        })
        .collect();
    if let Some(home) = &places.home {
        let last = recent.iter().find(|r| &r.path == home);
        list.push(Place {
            row: PlaceRow {
                icon: Icon::Home,
                name: "Home".into(),
                kind: format!("YOUR FILES · {}", file_name(home).to_uppercase()),
                gauge: None,
                note: last.map_or_else(
                    || "Not scanned yet".into(),
                    |r| format!("{} at last scan", format::bytes(r.total_size)),
                ),
            },
            path: home.clone(),
        });
    }
    list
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
