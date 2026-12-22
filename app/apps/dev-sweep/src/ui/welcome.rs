//! The first screen: the folder panel on the left to browse to any folder, and on the
//! right the places build folders usually are and recent scans, each a click from a scan.

use super::screen::{Action, Places, RecentScan};
use eframe::egui::Ui;
use kit::format;
use kit::widgets::icons::Icon;
use kit::widgets::places::{self, PlaceRow, RecentRow, Welcome, WelcomeClick};
use std::path::{Path, PathBuf};

pub use flows::Browser;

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
    let (rows, paths): (Vec<PlaceRow>, Vec<PathBuf>) =
        places_to_scan(places, recent, now).into_iter().unzip();
    // Home and Developer already have their own rows.
    let fixed = [&places.home, &places.developer];
    let others: Vec<&RecentScan> = recent
        .iter()
        .filter(|r| !fixed.iter().any(|f| f.as_ref() == Some(&r.path)))
        .collect();
    let recent_rows: Vec<RecentRow> = others
        .iter()
        .map(|scan| RecentRow {
            name: super::file_name(&scan.path),
            path: scan.path.display().to_string(),
            value: format::bytes(scan.junk),
            when: format::ago(now.saturating_sub(scan.scanned_at)),
        })
        .collect();
    let welcome = Welcome {
        id: "dev",
        title: "Clear what your build tools rebuild",
        blurb: "Tidybara Dev finds dependency and build folders (node_modules, target, .venv, DerivedData…) and groups them by project, so you can clear the ones you no longer work on. They come back the next time you build.",
        blurb_width: 800.0,
        places_label: "Places to look",
        places: &rows,
        recent: &recent_rows,
        drop_hint: "You can also drop your projects folder onto this window.",
        protected_link: "How to look in protected folders",
    };
    match places::welcome(ui, &welcome) {
        Some(WelcomeClick::Place(i)) => actions.push(Action::Scan(paths[i].clone())),
        Some(WelcomeClick::Recent(i)) => actions.push(Action::Scan(others[i].path.clone())),
        Some(WelcomeClick::ProtectedFolders) => actions.push(Action::ShowFullDiskAccess),
        None => {}
    }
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
