//! The first screen: the folder panel on the left to browse to any folder, and on the
//! right the disks, the home folder and recent scans, each a click from a scan.

use crate::ui::widgets::icons::Icon;
use crate::ui::widgets::places::{self, PlaceRow, place_row, section_label};
use crate::ui::widgets::{self};
use crate::ui::{Action, Places, RecentScan, file_name, format, theme};
use eframe::egui::{self, RichText, Ui};
use std::path::PathBuf;

pub use flows::Browser;

/// The description under the heading keeps a readable line length; everything else
/// fills the width beside the folder panel.
const TEXT_WIDTH: f32 = 700.0;

/// The folder panel: the disks and the home folder, opened on the home folder.
pub fn folders(ui: &mut Ui, browser: &mut Browser, places: &Places, actions: &mut Vec<Action>) {
    let mut roots: Vec<flows::Root> = places
        .volumes
        .iter()
        .map(|v| flows::Root {
            icon: Icon::Disk,
            name: v.name.clone(),
            path: v.mount_point.clone().into(),
        })
        .collect();
    if let Some(home) = &places.home {
        roots.push(flows::Root {
            icon: Icon::Home,
            name: file_name(home),
            path: home.clone(),
        });
    }
    browser.set_roots(roots, places.home.as_deref());
    match flows::folders(ui, browser) {
        Some(flows::Pick::Scan(path)) => actions.push(Action::Scan(path)),
        Some(flows::Pick::ChooseFolder) => actions.push(Action::ChooseFolder),
        None => {}
    }
}

/// One place to scan: a disk, or the home folder, and the card that shows it.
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
    // The footer: dropping, and how to reach protected folders.
    egui::Panel::bottom("disk-welcome-footer")
        .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(4, 10)))
        .show_separator_line(false)
        .show(ui, |ui| {
            let width = (ui.available_width() - 32.0).max(0.0);
            ui.horizontal(|ui| {
                ui.add_space(16.0);
                ui.set_max_width(width + 16.0);
                ui.label(
                    RichText::new("You can also drop a folder onto this window.")
                        .color(p.text_muted),
                );
                if crate::ui::MAC {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if widgets::link(ui, "How to scan protected folders", 14.0).clicked() {
                            actions.push(Action::ShowFullDiskAccess);
                        }
                    });
                }
            });
        });
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        let width = (ui.available_width() - 32.0).max(0.0);
        let side = 16.0;
        let indent = |ui: &mut Ui| ui.add_space(side);
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            indent(ui);
            ui.vertical(|ui| {
                ui.set_max_width(width);
                ui.spacing_mut().item_spacing.y = 6.0;
                ui.label(RichText::new("See what’s using your space").font(theme::heavy(36.0)));
                ui.set_max_width(width.min(TEXT_WIDTH));
                ui.label(
                    RichText::new("Pick a disk or folder. Tidybara Disk only reads while it scans; nothing changes until you choose to move something to the Trash.")
                        .font(theme::regular(15.0))
                        .color(p.text_muted),
                );
            });
        });
        ui.add_space(26.0);

        section_label(ui, side, "Disks");
        for place in places_to_scan(places, recent) {
            ui.horizontal(|ui| {
                indent(ui);
                if place_row(ui, &place.row, width).clicked() {
                    actions.push(Action::Scan(place.path.clone()));
                }
            });
            ui.add_space(10.0);
        }

        if !recent.is_empty() {
            ui.add_space(20.0);
            section_label(ui, side, "Recent");
            for scan in recent {
                ui.horizontal(|ui| {
                    indent(ui);
                    if recent_row(ui, scan, now, width).clicked() {
                        actions.push(Action::Scan(scan.path.clone()));
                    }
                });
            }
        }
        ui.add_space(24.0);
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
                    kind: String::new(),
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
                kind: format!("Your files, {}", file_name(home)),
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

/// A recent scan: its name and path, how big it was, and when.
fn recent_row(ui: &mut Ui, scan: &RecentScan, now: u64, width: f32) -> egui::Response {
    places::recent_row(
        ui,
        &file_name(&scan.path),
        &scan.path.display().to_string(),
        &format::bytes(scan.total_size),
        &format::ago(now.saturating_sub(scan.scanned_at)),
        width,
    )
}
