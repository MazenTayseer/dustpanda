//! The first screen: the places build folders usually are, recent scans, or any folder.

use super::app::{Action, Places, RecentScan};
use eframe::egui::{self, RichText, Ui};
use kit::widgets::icons::Icon;
use kit::widgets::places::{PlaceRow, place_row, section_label};
use kit::widgets::{self, Kind};
use kit::{format, theme};
use std::path::{Path, PathBuf};

const MAX_WIDTH: f32 = 760.0;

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
            let (mark, _) = ui.allocate_exact_size(egui::Vec2::splat(44.0), egui::Sense::hover());
            super::mark::paint_mark(ui.painter(), mark);
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.set_max_width(width - 52.0);
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(RichText::new("Clear what your build tools rebuild").font(theme::bold(30.0)));
                ui.label(
                    RichText::new("Dev Sweep finds dependency and build folders (node_modules, target, .venv, DerivedData…) and groups them by project, so you can clear the ones you no longer work on. They come back the next time you build.")
                        .font(theme::regular(14.0))
                        .color(p.text_muted),
                );
            });
        });
        ui.add_space(32.0);

        section_label(ui, side, "PLACES TO LOOK");
        for (row, path) in places_to_scan(places, recent, now) {
            ui.horizontal(|ui| {
                indent(ui);
                if place_row(ui, &row, width).clicked() {
                    actions.push(Action::Scan(path.clone()));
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
            ui.label(RichText::new("or drop your projects folder onto this window").color(p.text_muted));
        });
        if kit::frame::MAC {
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                indent(ui);
                if widgets::link(ui, "How to let Dev Sweep look in protected folders (Full Disk Access)", 13.0).clicked() {
                    actions.push(Action::ShowFullDiskAccess);
                }
            });
        }

        let fixed = [&places.home, &places.developer, &places.derived_data];
        let others: Vec<&RecentScan> = recent
            .iter()
            .filter(|r| !fixed.iter().any(|f| f.as_ref() == Some(&r.path)))
            .collect();
        if !others.is_empty() {
            ui.add_space(36.0);
            section_label(ui, side, "RECENT");
            for scan in others {
                let row = PlaceRow {
                    icon: Icon::Folder,
                    name: super::file_name(&scan.path),
                    kind: parent(&scan.path).to_uppercase(),
                    gauge: None,
                    note: last_scan(Some(scan), now),
                };
                ui.horizontal(|ui| {
                    indent(ui);
                    if place_row(ui, &row, width).clicked() {
                        actions.push(Action::Scan(scan.path.clone()));
                    }
                });
                ui.add_space(8.0);
            }
        }
        ui.add_space(32.0);
    });
}

fn places_to_scan(places: &Places, recent: &[RecentScan], now: u64) -> Vec<(PlaceRow, PathBuf)> {
    let last = |path: &Path| last_scan(recent.iter().find(|r| r.path == path), now);
    let mut list = Vec::new();
    if let Some(home) = &places.home {
        list.push((
            PlaceRow {
                icon: Icon::Home,
                name: "Home".into(),
                kind: format!("ALL YOUR FILES · {}", super::file_name(home).to_uppercase()),
                gauge: None,
                note: last(home),
            },
            home.clone(),
        ));
    }
    if let Some(developer) = &places.developer {
        list.push((
            PlaceRow {
                icon: Icon::Folder,
                name: "Developer".into(),
                kind: "YOUR PROJECTS FOLDER".into(),
                gauge: None,
                note: last(developer),
            },
            developer.clone(),
        ));
    }
    if let Some(derived) = &places.derived_data {
        list.push((
            PlaceRow {
                icon: Icon::Folder,
                name: "Xcode Build Data".into(),
                kind: "DERIVEDDATA".into(),
                gauge: None,
                note: last(derived),
            },
            derived.clone(),
        ));
    }
    list
}

/// What the right side of a place says: the junk found last time, or that it is new.
fn last_scan(scan: Option<&RecentScan>, now: u64) -> String {
    scan.map_or_else(
        || "Not scanned yet".into(),
        |r| {
            format!(
                "{} of junk · {}",
                format::bytes(r.junk),
                format::ago(now.saturating_sub(r.scanned_at))
            )
        },
    )
}

/// The folder `path` is in, with the home folder as "~".
fn parent(path: &Path) -> String {
    let parent = path.parent().unwrap_or(path);
    match std::env::var_os("HOME").map(PathBuf::from) {
        Some(home) if parent.starts_with(&home) => {
            let rest = parent.strip_prefix(&home).unwrap_or(parent);
            if rest.as_os_str().is_empty() {
                "~".into()
            } else {
                format!("~/{}", rest.display())
            }
        }
        _ => parent.display().to_string(),
    }
}
