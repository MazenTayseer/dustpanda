//! Finding everything at once, off the UI thread: the installed apps and their
//! leftovers, the removed apps' leftovers, each measured.

use crate::find::{self, Claim, Places};
use crate::inventory::{FoundApp, Inventory};
use crate::system;
use rayon::prelude::*;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::time::Instant;

/// Finds and measures everything on the computer `places` describes. Spotlight answers
/// for the real computer only, so a made-up one (`spotlight: false`) goes without it.
pub fn gather(places: &Places, spotlight: bool) -> Inventory {
    let apps = find::installed(places);
    let ids: HashSet<String> = apps.iter().filter_map(|a| a.bundle_id.clone()).collect();
    let paths: Vec<_> = apps.iter().map(|a| a.path.clone()).collect();
    let opened = if spotlight {
        system::last_opened(&paths)
    } else {
        vec![None; apps.len()]
    };
    let found: Vec<_> = apps
        .into_par_iter()
        .zip(opened)
        .map(|(app, opened)| {
            let mut others = ids.clone();
            if let Some(id) = &app.bundle_id {
                others.remove(id);
            }
            let leftovers = find::leftovers_of(places, &app, &others);
            (app, opened, leftovers)
        })
        .collect();
    let found = settle_shared(found);
    // Without Spotlight's list, an app installed outside the Applications folders would
    // look removed, and its data would be offered as leftovers: show no orphans then.
    let known = if spotlight {
        system::known_bundle_ids()
    } else {
        Some(HashSet::new())
    };
    let orphans = match known {
        Some(mut known) => {
            known.extend(ids);
            find::orphans(places, &known)
        }
        None => Vec::new(),
    };
    Inventory::new(found, orphans)
}

/// A file several apps match goes to the surest match; when two are equally sure, to
/// none, since it can't be told whose it is.
fn settle_shared(mut found: Vec<FoundApp>) -> Vec<FoundApp> {
    let mut best: HashMap<PathBuf, (Claim, usize)> = HashMap::new();
    for (_, _, leftovers) in &found {
        for leftover in leftovers {
            let entry = best
                .entry(leftover.path.clone())
                .or_insert((leftover.claim, 0));
            match leftover.claim.cmp(&entry.0) {
                Ordering::Greater => *entry = (leftover.claim, 1),
                Ordering::Equal => entry.1 += 1,
                Ordering::Less => {}
            }
        }
    }
    for (_, _, leftovers) in &mut found {
        leftovers.retain(|l| best.get(&l.path) == Some(&(l.claim, 1)));
    }
    found
}

/// A search running in the background.
pub struct Search {
    pub started: Instant,
    result: Receiver<Inventory>,
}

impl Search {
    pub fn start(places: Places, spotlight: bool) -> Search {
        let (send, result) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = send.send(gather(&places, spotlight));
        });
        Search {
            started: Instant::now(),
            result,
        }
    }

    /// A search begun at `started` that never finishes.
    #[cfg(test)]
    pub(crate) fn stuck(started: Instant) -> Search {
        let (_, result) = mpsc::channel();
        Search { started, result }
    }

    /// The inventory, once the search is done.
    pub fn poll(&self) -> Option<Inventory> {
        self.result.try_recv().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::Path;

    fn install(places: &Places, file: &str, id: &str, bundle_name: &str) {
        let app = places
            .root
            .join(format!("Applications/{file}.app/Contents"));
        fs::create_dir_all(&app).unwrap();
        let plist = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>{id}</string>
<key>CFBundleName</key><string>{bundle_name}</string>
</dict></plist>"#
        );
        fs::write(app.join("Info.plist"), plist).unwrap();
    }

    fn folder(places: &Places, path: &str) -> std::path::PathBuf {
        let path = places.home.join("Library").join(path);
        fs::create_dir_all(&path).unwrap();
        fs::write(path.join("data"), vec![0u8; 2_000]).unwrap();
        path
    }

    fn computer() -> (tempfile::TempDir, Places) {
        let dir = tempfile::tempdir().unwrap();
        let places = Places {
            home: dir.path().join("home"),
            root: dir.path().join("root"),
        };
        fs::create_dir_all(&places.home).unwrap();
        (dir, places)
    }

    fn owners(inventory: &Inventory, path: &Path) -> Vec<String> {
        inventory
            .installed
            .iter()
            .filter(|e| e.pieces.iter().any(|p| inventory.tree.path(p.id) == path))
            .map(|e| e.name.clone())
            .collect()
    }

    #[test]
    fn a_folder_two_apps_match_goes_to_the_surer_match() {
        let (_dir, places) = computer();
        install(
            &places,
            "Claude",
            "com.anthropic.claudefordesktop",
            "Claude",
        );
        install(
            &places,
            "Claude Code URL Handler",
            "com.anthropic.claude-code-url-handler",
            "Claude",
        );
        let support = folder(&places, "Application Support/Claude");
        let inventory = gather(&places, false);
        assert_eq!(owners(&inventory, &support), ["Claude"]);
    }

    #[test]
    fn a_folder_two_apps_match_equally_goes_to_neither() {
        let (_dir, places) = computer();
        install(&places, "Studio One", "com.one.studio", "Studio");
        install(&places, "Studio Two", "com.two.studio", "Studio");
        let support = folder(&places, "Application Support/Studio");
        let inventory = gather(&places, false);
        assert!(owners(&inventory, &support).is_empty());
    }
}
