//! Dustpanda Dev's first page: what the last scan of each folder found to clear, for the
//! page every app that scans shares (`flows::first_page`).

use super::screen::{Places, RecentScan};
use eframe::egui::Ui;
use flows::first_page::{self, Click, Page, Place, Recent, Start};
use flows::helper::Offer;
use kit::format;
use kit::frame::Surface;
use kit::widgets::icons::Icon;
use std::path::Path;
use sweep::scan::session::ScanStatus;

/// What the page shows.
pub struct Welcome<'a> {
    pub places: &'a Places,
    pub recent: &'a [RecentScan],
    /// Seconds since 1970.
    pub now: u64,
    pub offer: Offer,
    /// What the page is drawn on.
    pub surface: Surface,
    /// The scan that runs.
    pub scan: Option<&'a ScanStatus>,
}

pub fn show(ui: &mut Ui, welcome: &Welcome, start: &mut Start) -> Option<Click> {
    let Welcome {
        places,
        recent,
        now,
        ..
    } = *welcome;
    let ago = |scan: &RecentScan| format::ago(now.saturating_sub(scan.scanned_at));
    let folder = |icon, name: String, path: &Path| {
        let last = recent.iter().find(|scan| scan.path == path);
        let (title, detail, chosen_detail) = match last {
            Some(last) => (
                match last.junk {
                    0 => format!("{name} has nothing to clear"),
                    junk => format!("{name} has {} to clear", format::bytes(junk)),
                },
                format!("{}, {}", to_clear(last.junk), ago(last)),
                format!("Scanned {}", ago(last)),
            ),
            None => (
                format!("What can you clear in {name}?"),
                "Not scanned yet".into(),
                "Not scanned yet".into(),
            ),
        };
        Place {
            icon,
            name,
            path: path.into(),
            title,
            detail,
            chosen_detail,
        }
    };
    let home = places.home.iter().map(|path| (Icon::Home, "Home", path));
    let developer = places.developer.iter();
    let developer = developer.map(|path| (Icon::Folder, "Developer", path));
    let page = Page {
        places: home
            .chain(developer)
            .map(|(icon, name, path)| folder(icon, name.into(), path))
            .collect(),
        place_of: &|path| folder(Icon::Folder, places.name_of(path), path),
        recent: recent
            .iter()
            .map(|scan| Recent {
                path: scan.path.clone(),
                name: places.name_of(&scan.path),
                value: to_clear(scan.junk),
                when: ago(scan),
            })
            .collect(),
        title: "What can you clear?",
        lede: "Finds what your tools can make or download again. You choose what goes.",
        // What can go is only known once everything is scanned.
        so_far: "checked",
        questions: [
            "What’s safe to clear?",
            "Which projects are old?",
            "Which caches can go?",
        ],
        offer: welcome.offer,
        surface: welcome.surface,
        scan: welcome.scan,
    };
    first_page::show(ui, &page, start)
}

/// "12.4 GB to clear", or "Nothing to clear".
fn to_clear(junk: u64) -> String {
    match junk {
        0 => "Nothing to clear".into(),
        junk => format!("{} to clear", format::bytes(junk)),
    }
}
