//! The first screen: the folder panel on the left to browse to any folder, and on the
//! right the places build folders usually are and recent scans, each a click from a scan.

use super::screen::{Action, Places, RecentScan};
use eframe::egui::{self, RichText, Ui};
use kit::widgets;
use kit::widgets::icons::Icon;
use kit::widgets::places::{self, PlaceRow, place_row, section_label};
use kit::{format, theme};
use std::path::{Path, PathBuf};

pub use flows::Browser;

/// The longest line of the welcome text, for reading; the rows use the full width.
const TEXT_WIDTH: f32 = 800.0;

/// The folder panel: the home folder, opened on the projects folder when there is one.
pub fn folders(ui: &mut Ui, browser: &mut Browser, places: &Places, actions: &mut Vec<Action>) {
    let mut roots = Vec::new();
    if let Some(home) = &places.home {
        roots.push(flows::Root {
            icon: Icon::Home,
            name: super::file_name(home),
            path: home.clone(),
        });
    }
    browser.set_roots(
        roots,
        places.developer.as_deref().or(places.home.as_deref()),
    );
    match flows::folders(ui, browser) {
        Some(flows::Pick::Scan(path)) => actions.push(Action::Scan(path)),
        Some(flows::Pick::ChooseFolder) => actions.push(Action::ChooseFolder),
        None => {}
    }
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
    egui::Panel::bottom("dev-welcome-footer")
        .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(4, 10)))
        .show_separator_line(false)
        .show(ui, |ui| {
            let width = (ui.available_width() - 32.0).max(0.0);
            ui.horizontal(|ui| {
                ui.add_space(16.0);
                ui.set_max_width(width + 16.0);
                ui.label(
                    RichText::new("You can also drop your projects folder onto this window.")
                        .color(p.text_muted),
                );
                if kit::frame::MAC {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if widgets::link(ui, "How to look in protected folders", 14.0).clicked() {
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
                ui.label(RichText::new("Clear what your build tools rebuild").font(theme::heavy(36.0)));
                ui.set_max_width(width.min(TEXT_WIDTH));
                ui.label(
                    RichText::new("Tidybara Dev finds dependency and build folders (node_modules, target, .venv, DerivedData…) and groups them by project, so you can clear the ones you no longer work on. They come back the next time you build.")
                        .font(theme::regular(15.0))
                        .color(p.text_muted),
                );
            });
        });
        ui.add_space(26.0);

        section_label(ui, side, "Places to look");
        for (row, path) in places_to_scan(places, recent, now) {
            ui.horizontal(|ui| {
                indent(ui);
                if place_row(ui, &row, width).clicked() {
                    actions.push(Action::Scan(path.clone()));
                }
            });
            ui.add_space(10.0);
        }

        let fixed = [&places.home, &places.developer];
        let others: Vec<&RecentScan> = recent
            .iter()
            .filter(|r| !fixed.iter().any(|f| f.as_ref() == Some(&r.path)))
            .collect();
        if !others.is_empty() {
            ui.add_space(20.0);
            section_label(ui, side, "Recent");
            for scan in others {
                ui.horizontal(|ui| {
                    indent(ui);
                    let row = places::recent_row(
                        ui,
                        &super::file_name(&scan.path),
                        &scan.path.display().to_string(),
                        &format::bytes(scan.junk),
                        &format::ago(now.saturating_sub(scan.scanned_at)),
                        width,
                    );
                    if row.clicked() {
                        actions.push(Action::Scan(scan.path.clone()));
                    }
                });
            }
        }
        ui.add_space(24.0);
    });
}

fn places_to_scan(places: &Places, recent: &[RecentScan], now: u64) -> Vec<(PlaceRow, PathBuf)> {
    let last = |path: &Path| last_scan(recent.iter().find(|r| r.path == path), now);
    let mut list = Vec::new();
    let mut add = |icon, name: &str, kind: String, path: &PathBuf| {
        list.push((
            PlaceRow {
                icon,
                name: name.into(),
                kind,
                gauge: None,
                note: last(path),
            },
            path.clone(),
        ));
    };
    if let Some(home) = &places.home {
        add(
            Icon::Home,
            "Home",
            format!("All your files, {}", super::file_name(home)),
            home,
        );
    }
    if let Some(developer) = &places.developer {
        add(
            Icon::Folder,
            "Developer",
            "Your projects folder".into(),
            developer,
        );
    }
    list
}

/// What the right side of a place says: what there was to clear last time, or that it is new.
fn last_scan(scan: Option<&RecentScan>, now: u64) -> String {
    scan.map_or_else(
        || "Not scanned yet".into(),
        |r| {
            let when = match now.saturating_sub(r.scanned_at) {
                s if s < 86_400 => "today".to_string(),
                s => format::ago(s),
            };
            format!("{} to clear · {when}", format::bytes(r.junk))
        },
    )
}
