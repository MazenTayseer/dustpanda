//! Dustpanda Disk's first page: what it knows of each disk and folder, for the page every
//! app that scans shares (`flows::first_page`).

use crate::ui::widgets::icons::Icon;
use crate::ui::{Places, RecentScan, format};
use eframe::egui::Ui;
use flows::first_page::{self, Click, Page, Place, Recent, Start};
use flows::helper::Offer;
use kit::frame::Surface;
use std::path::Path;
use sweep::scan::session::ScanStatus;
use sweep::system::volumes::Volume;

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
            Some(last) => {
                let (size, when) = (format::bytes(last.total_size), ago(last));
                (
                    format!("{name} takes up {size}"),
                    format!("{size}, {when}"),
                    format!("Scanned {when}"),
                )
            }
            None => (
                format!("What’s filling {name}?"),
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
    // The startup disk, Home, then the other disks.
    let mut list: Vec<Place> = places.volumes.iter().map(disk).collect();
    if let Some(home) = &places.home {
        let home = folder(Icon::Home, "Home".into(), home);
        list.insert(1.min(list.len()), home);
    }
    let page = Page {
        places: list,
        place_of: &|path| folder(Icon::Folder, places.name_of(path), path),
        recent: recent
            .iter()
            .map(|scan| Recent {
                path: scan.path.clone(),
                name: places.name_of(&scan.path),
                value: format::bytes(scan.total_size),
                when: ago(scan),
            })
            .collect(),
        title: "What’s filling your disk?",
        lede: "Pick a place to look at. You choose what moves to the Trash.",
        so_far: "found",
        questions: [
            "What’s safe to clear?",
            "Find big files I forgot about",
            "My disk is almost full",
        ],
        offer: welcome.offer,
        surface: welcome.surface,
        scan: welcome.scan,
    };
    first_page::show(ui, &page, start)
}

/// A disk: how full it is, and what is free on it.
fn disk(volume: &Volume) -> Place {
    let name = volume.name.clone();
    let title = if volume.total_bytes > 0 {
        let used = volume.total_bytes.saturating_sub(volume.available_bytes);
        let share = used as f64 / volume.total_bytes as f64 * 100.0;
        format!("{name} is {share:.0}% full")
    } else {
        format!("What’s filling {name}?")
    };
    let free = format!("{} free", format::bytes(volume.available_bytes));
    Place {
        icon: Icon::Disk,
        name,
        path: volume.mount_point.clone().into(),
        title,
        detail: free.clone(),
        chosen_detail: free,
    }
}
