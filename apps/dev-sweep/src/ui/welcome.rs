//! The first screen: the places build folders usually are, any other folder and recent
//! scans, each a click from a scan.

use super::screen::{Action, Places, RecentScan};
use eframe::egui::Ui;
use kit::format;
use kit::frame::Surface;
use kit::widgets::icons::Icon;
use kit::widgets::places::{self, PlaceRow, RecentRow, Welcome, WelcomeClick};
use std::path::{Path, PathBuf};

pub fn show(
    ui: &mut Ui,
    surface: Surface,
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
            name: places.name_of(&scan.path),
            path: scan.path.display().to_string(),
            value: format::bytes(scan.junk),
            when: format::ago(now.saturating_sub(scan.scanned_at)),
        })
        .collect();
    let welcome = Welcome {
        title: "Clear what your build tools rebuild",
        blurb: "Tidybara finds dependency and build folders (node_modules, target, .venv, DerivedData…) and groups them by project, so you can clear the ones you no longer work on. They come back the next time you build.",
        places_label: "Places to look",
        places: &rows,
        recent: &recent_rows,
    };
    match places::welcome(ui, surface, &welcome) {
        Some(WelcomeClick::Place(i)) => actions.push(Action::Scan(paths[i].clone())),
        Some(WelcomeClick::AnotherFolder) => actions.push(Action::ChooseFolder),
        Some(WelcomeClick::Recent(i)) => actions.push(Action::Scan(others[i].path.clone())),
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
