//! Removing apps: everything each keeps but what is left out, with what needs the
//! password removed in one go, and only what is really gone counted.

use super::{Screen, Selected};
use crate::find::Domain;
use crate::system;
use kit::format;
use std::collections::HashSet;
use std::path::PathBuf;
use sweep::scan::NodeId;
use sweep::system::removal::{self, Removal};

impl Screen {
    /// Removes apps with everything they keep (but the pieces left out). A running app is
    /// skipped; pieces only an administrator may change are removed together, asking
    /// for the password once.
    pub(super) fn remove(&mut self, anchors: &[NodeId], how: Removal) {
        self.review = None;
        let Some(inventory) = &mut self.inventory else {
            return;
        };
        let (mut apps, mut freed, mut failures) = (0u64, 0u64, Vec::new());
        // (its app, the item, its path, its size) for what needs the password.
        let mut admin: Vec<(NodeId, NodeId, PathBuf, u64)> = Vec::new();
        for &anchor in anchors {
            let Some(entry) = inventory.find(anchor).map(|at| inventory.entry(at).clone()) else {
                continue;
            };
            let running = entry
                .bundle()
                .is_some_and(|b| system::is_running(&inventory.tree.path(b), &self.running));
            if running {
                failures.push(format!("{} is open. Quit it, then remove it.", entry.name));
                continue;
            }
            let mut removed_any = false;
            for piece in entry.to_remove(&self.left_out) {
                let path = inventory.tree.path(piece.id);
                let size = inventory.tree.node(piece.id).size;
                if piece.domain == Domain::System {
                    admin.push((anchor, piece.id, path, size));
                    continue;
                }
                match removal::remove_node(&mut inventory.tree, piece.id, how) {
                    Ok(()) => {
                        freed += size;
                        removed_any = true;
                    }
                    // Not ours to change (an app installed by another user): ask for the password.
                    Err(err) if path.symlink_metadata().is_ok() && needs_admin(&err.message) => {
                        admin.push((anchor, piece.id, path, size));
                    }
                    Err(err) => failures.push(err.message),
                }
            }
            if removed_any && !admin.iter().any(|(a, ..)| *a == anchor) {
                apps += 1;
            }
        }
        if !admin.is_empty() {
            let paths: Vec<PathBuf> = admin.iter().map(|(_, _, p, _)| p.clone()).collect();
            let result = match &self.places {
                Some(places) => (self.remove_as_admin.0)(&paths, how, places),
                None => Err("Tidybara Apps doesn't know where your Library is.".into()),
            };
            // Trust the disk, not the script: only what is gone counts as removed.
            let mut kept: HashSet<NodeId> = HashSet::new();
            for (anchor, id, path, size) in &admin {
                if path.symlink_metadata().is_err() {
                    inventory.tree.remove(*id);
                    freed += size;
                } else {
                    kept.insert(*anchor);
                }
            }
            match result {
                Err(err) => failures.push(err),
                Ok(()) if !kept.is_empty() => {
                    failures.push("Some items that need your password are still there.".into())
                }
                Ok(()) => {}
            }
            let anchors: HashSet<NodeId> = admin.iter().map(|(a, ..)| *a).collect();
            apps += anchors.difference(&kept).count() as u64;
        }
        inventory.prune();
        self.collector.prune(&inventory.tree);
        let tree = &inventory.tree;
        self.left_out.retain(|&id| tree.contains(id));
        let gone = |id: &NodeId| inventory.find(*id).is_none();
        if self.view.opened.as_ref().is_some_and(gone) {
            self.view.opened = None;
        }
        if self.view.forward.as_ref().is_some_and(gone) {
            self.view.forward = None;
        }
        match self.view.selected {
            Some(Selected::App(id)) if gone(&id) => self.view.selected = None,
            Some(Selected::Piece(id)) if !tree.contains(id) => self.view.selected = None,
            _ => {}
        }
        if apps > 0 {
            let what = format::plural(apps, "app");
            self.show_message(&match how {
                Removal::Trash => format!("Moved {what} to the Trash · {}", format::bytes(freed)),
                Removal::Delete => format!("Deleted {what} · {} freed", format::bytes(freed)),
            });
        }
        if !failures.is_empty() {
            self.error = Some(failures.join("\n"));
        }
    }
}

/// Whether a removal failed only because the item belongs to another user (root).
fn needs_admin(message: &str) -> bool {
    let message = message.to_lowercase();
    message.contains("permission") || message.contains("not permitted")
}
