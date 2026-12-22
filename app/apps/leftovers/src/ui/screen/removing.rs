//! Removing apps: everything each keeps but what is left out, with what needs the
//! password removed in one go, and only what is really gone counted.
//!
//! The pieces are checked here, then removed on another thread (big folders take a
//! while, and the password prompt waits for the person), so the window keeps drawing.

use super::{AdminRemoval, Screen, Selected};
use crate::find::{Domain, Places};
use crate::inventory::measure;
use crate::system;
use kit::format;
use std::collections::HashSet;
use std::path::PathBuf;
use sweep::scan::NodeId;
use sweep::scan::scanner::ScannedEntry;
use sweep::system::protection::Context;
use sweep::system::removal::{self, Polled, Removal, Worker};

/// Apps being removed on another thread.
pub(in crate::ui) struct Removing {
    how: Removal,
    /// (its app, the piece, its path) for every piece that is to go.
    pieces: Vec<(NodeId, NodeId, PathBuf)>,
    /// Why some apps or pieces were not even tried.
    failures: Vec<String>,
    /// Whether some pieces need the password: the last step waits for it.
    needs_password: bool,
    worker: Worker<Done>,
}

/// What the thread has to say: why things failed, and which paths went to the
/// administrator's step.
#[derive(Default)]
struct Done {
    failures: Vec<String>,
    admin: Vec<PathBuf>,
    /// Folders still there after deleting them failed, measured again: some of each may
    /// be gone.
    left: Vec<(PathBuf, ScannedEntry)>,
}

impl Removing {
    /// What the progress pill says.
    pub(in crate::ui) fn message(&self) -> String {
        let (done, total) = self.worker.progress();
        if self.needs_password && done + 1 >= total {
            "Waiting for your password…".into()
        } else {
            flows::removal_message(self.how, done, total)
        }
    }
}

impl Screen {
    /// Starts removing apps with everything they keep (but the pieces left out). A
    /// running app is skipped; pieces only an administrator may change are removed
    /// together, asking for the password once. `finish_removing` takes what was done.
    pub(super) fn remove(&mut self, anchors: &[NodeId], how: Removal) {
        self.review = None;
        if self.removing.is_some() {
            self.error = Some("Still removing the last apps. Try again once that is done.".into());
            return;
        }
        let Some(inventory) = &self.inventory else {
            return;
        };
        let context = Context::here();
        let (mut pieces, mut failures) = (Vec::new(), Vec::new());
        // The paths the thread removes itself, and those that need the password.
        let (mut own, mut admin) = (Vec::new(), Vec::new());
        for &anchor in anchors {
            let Some(entry) = inventory.find(anchor).map(|at| inventory.entry(at)) else {
                continue;
            };
            let running = entry
                .bundle()
                .is_some_and(|b| system::is_running(&inventory.tree.path(b), &self.running));
            if running {
                failures.push(format!("{} is open. Quit it, then remove it.", entry.name));
                continue;
            }
            for piece in entry.to_remove(&self.left_out) {
                let path = inventory.tree.path(piece.id);
                if piece.domain == Domain::System {
                    admin.push(path.clone());
                } else {
                    match removal::plan(&inventory.tree, piece.id, &context) {
                        Ok(_) => own.push(path.clone()),
                        Err(message) => {
                            failures.push(message);
                            continue;
                        }
                    }
                }
                pieces.push((anchor, piece.id, path));
            }
        }
        if pieces.is_empty() {
            if !failures.is_empty() {
                self.error = Some(failures.join("\n"));
            }
            return;
        }
        let needs_password = !admin.is_empty();
        let places = self.places.clone();
        let remove_as_admin = self.remove_as_admin;
        let total = own.len() + 1;
        let worker = Worker::start(total, move |steps| {
            let mut done = Done {
                admin,
                ..Done::default()
            };
            let mut failed = Vec::new();
            for path in own {
                match removal::remove_path(&path, how) {
                    Ok(()) => {}
                    // Not ours to change (an app installed by another user): ask for the password.
                    Err(err) if path.symlink_metadata().is_ok() && needs_admin(&err.message) => {
                        done.admin.push(path);
                    }
                    Err(err) => {
                        done.failures.push(err.message);
                        failed.push(path);
                    }
                }
                steps.step();
            }
            if !done.admin.is_empty() {
                if let Err(err) = remove_with_password(&done.admin, how, places, remove_as_admin) {
                    done.failures.push(err);
                } else if done.admin.iter().any(|p| p.symlink_metadata().is_ok()) {
                    done.failures
                        .push("Some items that need your password are still there.".into());
                }
            }
            if how == Removal::Delete {
                failed.extend(done.admin.iter().cloned());
                failed.retain(|p| p.symlink_metadata().is_ok_and(|meta| meta.is_dir()));
                done.left = failed
                    .into_iter()
                    .map(|p| (p.clone(), measure(&p)))
                    .collect();
            }
            steps.step();
            done
        });
        match worker {
            Ok(worker) => {
                self.removing = Some(Removing {
                    how,
                    pieces,
                    failures,
                    needs_password,
                    worker,
                })
            }
            Err(err) => self.error = Some(err),
        }
    }

    /// Picks up a finished removal. Trusts the disk, not what the removal said: only
    /// what is gone is taken out of the list and counted as freed.
    pub(super) fn finish_removing(&mut self) {
        let Some(removing) = &self.removing else {
            return;
        };
        let done = match removing.worker.poll() {
            Polled::Working => return,
            Polled::Done(done) => done,
            Polled::Lost => Done {
                failures: vec!["Removing stopped unexpectedly.".into()],
                ..Done::default()
            },
        };
        let removing = self.removing.take().expect("checked above");
        let mut failures = removing.failures;
        failures.extend(done.failures);
        let Some(inventory) = &mut self.inventory else {
            return;
        };
        let admin: HashSet<PathBuf> = done.admin.into_iter().collect();
        let (mut freed, mut gone_from, mut kept) = (0u64, HashSet::new(), HashSet::new());
        for (anchor, id, path) in &removing.pieces {
            if !inventory.tree.contains(*id) {
                continue;
            }
            if path.symlink_metadata().is_err() {
                freed += inventory.tree.node(*id).size;
                inventory.tree.remove(*id);
                gone_from.insert(*anchor);
            } else if admin.contains(path) {
                // An app counts as removed only once what needed the password is gone too.
                kept.insert(*anchor);
            }
        }
        for (path, left) in done.left {
            let id = removing.pieces.iter().find(|(_, _, p)| *p == path);
            if let Some(&(_, id, _)) = id
                && inventory.tree.contains(id)
            {
                inventory.tree.replace_contents(id, left);
            }
        }
        let apps = gone_from.difference(&kept).count() as u64;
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
            self.show_message(&match removing.how {
                Removal::Trash => format!("Moved {what} to the Trash · {}", format::bytes(freed)),
                Removal::Delete => format!("Deleted {what} · {} freed", format::bytes(freed)),
            });
        }
        if !failures.is_empty() {
            self.error = Some(failures.join("\n"));
        }
    }
}

/// The administrator's step, on the removal's thread: it waits for the password.
fn remove_with_password(
    paths: &[PathBuf],
    how: Removal,
    places: Option<Places>,
    remove_as_admin: AdminRemoval,
) -> Result<(), String> {
    match places {
        Some(places) => (remove_as_admin.0)(paths, how, &places),
        None => Err("Tidybara Apps doesn't know where your Library is.".into()),
    }
}

/// Whether a removal failed only because the item belongs to another user (root).
fn needs_admin(message: &str) -> bool {
    let message = message.to_lowercase();
    message.contains("permission") || message.contains("not permitted")
}
