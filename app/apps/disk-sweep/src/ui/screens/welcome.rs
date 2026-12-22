//! The first screen: the folder panel on the left to browse to any folder, and on the
//! right the disks, the home folder and recent scans, each a click from a scan.

use crate::ui::widgets::icons::Icon;
use crate::ui::widgets::places::{self, PlaceRow, RecentRow, Welcome, WelcomeClick};
use crate::ui::{Action, Places, RecentScan, file_name, format};
use eframe::egui::Ui;
use std::path::PathBuf;

pub use flows::Browser;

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
    let (rows, paths): (Vec<PlaceRow>, Vec<PathBuf>) = places_to_scan(places, recent)
        .into_iter()
        .map(|place| (place.row, place.path))
        .unzip();
    let recent_rows: Vec<RecentRow> = recent
        .iter()
        .map(|scan| RecentRow {
            name: file_name(&scan.path),
            path: scan.path.display().to_string(),
            value: format::bytes(scan.total_size),
            when: format::ago(now.saturating_sub(scan.scanned_at)),
        })
        .collect();
    let welcome = Welcome {
        id: "disk",
        title: "See what’s using your space",
        blurb: "Pick a disk or folder. Tidybara Disk only reads while it scans; nothing changes until you choose to move something to the Trash.",
        blurb_width: 700.0,
        places_label: "Disks",
        places: &rows,
        recent: &recent_rows,
        drop_hint: "You can also drop a folder onto this window.",
        protected_link: "How to scan protected folders",
    };
    match places::welcome(ui, &welcome) {
        Some(WelcomeClick::Place(i)) => actions.push(Action::Scan(paths[i].clone())),
        Some(WelcomeClick::Recent(i)) => actions.push(Action::Scan(recent[i].path.clone())),
        Some(WelcomeClick::ProtectedFolders) => actions.push(Action::ShowFullDiskAccess),
        None => {}
    }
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
