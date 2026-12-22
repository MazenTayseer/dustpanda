//! The current scan result and the scan running in the background, if any.
//!
//! Scans run on their own thread. The UI calls `poll` every frame: it picks up
//! a finished result and reads live progress without waiting.

use crate::scan::scanner::{self, Progress, ScanError, ScanOptions, ScannedEntry};
use crate::scan::tree::{HiddenSpace, NodeId, NodeKind, Tree};
use crate::system::locks::Lock;
use crate::system::protection::Context;
use crate::system::removal::{self, Polled, Removal, RemoveError, Worker};
use crate::system::volumes::{self, DiskUse};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

/// Totals for the whole scan.
#[derive(Clone, Debug)]
pub struct Summary {
    pub root_path: PathBuf,
    pub total_size: u64,
    pub file_count: u64,
    pub dir_count: u64,
    pub unreadable_count: u64,
    /// Those of them that Full Disk Access would open.
    pub needs_access_count: u64,
    /// For a scan of the whole disk: what is in use there but in no folder.
    pub hidden: Option<HiddenSpace>,
}

/// Live numbers from the scan that is running.
#[derive(Clone, Debug)]
pub struct ScanStatus {
    pub path: PathBuf,
    /// True for a whole new scan, false when one folder is being rescanned.
    pub is_new_scan: bool,
    pub files: u64,
    pub dirs: u64,
    pub bytes: u64,
    pub errors: u64,
    pub elapsed: Duration,
}

/// What a finished scan thread hands back.
enum Outcome {
    NewTree(Tree),
    /// A folder's new contents, and what the disk uses when it is the whole disk.
    Folder(NodeId, ScannedEntry, Option<DiskUse>),
}

struct Job {
    path: PathBuf,
    /// The folder being rescanned, or `None` for a new scan.
    folder: Option<NodeId>,
    started: Instant,
    progress: Arc<Progress>,
    cancel: Arc<AtomicBool>,
    result: Receiver<Result<Outcome, ScanError>>,
}

/// Items being removed on another thread (see `Session::start_removal`).
struct Removing {
    how: Removal,
    /// The items and their paths, checked before the thread started.
    items: Vec<(NodeId, PathBuf)>,
    /// Items that were refused before anything was touched.
    refused: Vec<String>,
    worker: Worker<Vec<Tried>>,
}

/// What became of one item of a removal.
struct Tried {
    error: Option<RemoveError>,
    /// A folder that is still there after deleting it failed, scanned again: some of it
    /// may be gone.
    left: Option<ScannedEntry>,
}

/// How a removal is getting on, for the window to show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RemovalStatus {
    pub how: Removal,
    pub done: usize,
    pub total: usize,
}

/// What a finished removal did, counted from the disk rather than from what the
/// removal said: only what is really gone is taken out of the scan.
#[derive(Debug)]
pub struct Removed {
    pub how: Removal,
    /// The items that are gone, and how many bytes they used together.
    pub gone: Vec<NodeId>,
    pub freed: u64,
    /// Folders whose delete stopped halfway. The scan shows what is left of them; items
    /// that were inside have new ids or are gone.
    pub halfway: Vec<NodeId>,
    /// Items that are fine to remove but could not go to the Trash, and why.
    pub untrashable: Vec<NodeId>,
    pub trash_error: Option<String>,
    /// Why the other items are still there.
    pub failures: Vec<String>,
}

#[derive(Default)]
pub struct Session {
    tree: Option<Tree>,
    summary: Option<Summary>,
    job: Option<Job>,
    removing: Option<Removing>,
    error: Option<String>,
    last_duration: Option<Duration>,
    /// Goes up whenever the scan data changes, so views know to refresh.
    version: u64,
    /// Goes up when a whole new scan finishes (every item id is new then).
    scan_count: u64,
}

impl Session {
    pub fn tree(&self) -> Option<&Tree> {
        self.tree.as_ref()
    }

    pub fn summary(&self) -> Option<&Summary> {
        self.summary.as_ref()
    }

    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub fn clear_error(&mut self) {
        self.error = None;
    }

    pub fn last_duration(&self) -> Option<Duration> {
        self.last_duration
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    pub fn scan_count(&self) -> u64 {
        self.scan_count
    }

    pub fn is_scanning(&self) -> bool {
        self.job.is_some()
    }

    /// Shows a tree made by hand instead of a scan's (tests, examples).
    pub fn show(&mut self, tree: Tree) {
        self.tree = Some(tree);
        self.scan_count += 1;
        self.changed();
    }

    /// Starts scanning a folder. The previous result stays until the new one is ready.
    /// Scanning the whole disk also measures what is in use outside its folders (see
    /// `Tree::hidden_space`).
    pub fn start_scan(&mut self, path: PathBuf) -> Result<(), String> {
        let root = path.clone();
        self.spawn(path, None, move |scanned, _, _| {
            let disk = volumes::disk_use(&root);
            let found = scanned.size;
            let mut tree = Tree::from_scan(root, scanned);
            tree.set_hidden_space(disk.and_then(|disk| HiddenSpace::beside(found, disk)));
            Outcome::NewTree(tree)
        })
    }

    /// Starts scanning a folder, and with it the folders `extras` from elsewhere on the
    /// disk, which the tree holds as attached folders (see `Tree::attach`). An extra
    /// that is missing or unreadable is left out; one inside the folder, or holding it,
    /// is already part of the scan and is left out too.
    pub fn start_scan_with(&mut self, path: PathBuf, extras: Vec<PathBuf>) -> Result<(), String> {
        self.start_scan_with_probe(path, extras, |_| Vec::new())
    }

    /// Like `start_scan_with`, and once the folders are scanned, runs `probe` on the scan
    /// thread. What it returns is attached too: entries that stand for things that are
    /// not files, such as what a tool reports (a Docker image), each under a made-up
    /// path that is not absolute. Such an entry can't be moved to the Trash or deleted;
    /// `forget` drops it.
    pub fn start_scan_with_probe(
        &mut self,
        path: PathBuf,
        extras: Vec<PathBuf>,
        probe: impl FnOnce(&AtomicBool) -> Vec<(PathBuf, ScannedEntry)> + Send + 'static,
    ) -> Result<(), String> {
        let root = path.clone();
        let mut extras: Vec<PathBuf> = extras
            .into_iter()
            .filter(|e| !e.starts_with(&path) && !path.starts_with(e))
            .collect();
        extras.sort();
        extras.dedup();
        self.spawn(path, None, move |scanned, progress, cancel| {
            let mut tree = Tree::from_scan(root, scanned);
            for extra in extras {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                if !extra.is_dir() {
                    continue;
                }
                if let Ok(entry) = scanner::scan(&extra, &ScanOptions::default(), progress, cancel)
                {
                    tree.attach(extra, entry);
                }
            }
            if !cancel.load(Ordering::Relaxed) {
                for (key, entry) in probe(cancel) {
                    debug_assert!(!key.is_absolute(), "a probe entry is not a file");
                    tree.attach(key, entry);
                }
            }
            Outcome::NewTree(tree)
        })
    }

    /// Drops an item from the result without touching the disk: something a probe
    /// reported that has been cleared some other way (by the tool's own command).
    pub fn forget(&mut self, id: NodeId) {
        if let Some(tree) = self.tree.as_mut()
            && tree.contains(id)
            && id != Tree::ROOT
        {
            tree.remove(id);
            self.changed();
        }
    }

    /// Scans one folder of the current result again.
    pub fn rescan(&mut self, id: NodeId) -> Result<(), String> {
        let tree = self.tree.as_ref().ok_or("No scan has finished yet.")?;
        if !tree.contains(id) || tree.node(id).kind != NodeKind::Dir {
            return Err("Only folders that are part of the scan can be rescanned.".into());
        }
        if tree.node(id).flags.other_volume {
            return Err(
                "This folder is a different volume. Scan it on its own from the Scan Folder menu."
                    .into(),
            );
        }
        let path = tree.path(id);
        // The hidden space goes with the contents of the whole disk: measure it again.
        let whole_disk = (id == Tree::ROOT && tree.hidden_space().is_some()).then(|| path.clone());
        self.spawn(path, Some(id), move |scanned, _, _| {
            let disk = whole_disk.and_then(|root| volumes::disk_use(&root));
            Outcome::Folder(id, scanned, disk)
        })
    }

    /// Stops the running scan. The previous result (if any) is kept.
    ///
    /// The scan counts as stopped straight away: its thread is told to stop and
    /// left to wind down on its own, and whatever it still sends back is ignored.
    /// (Waiting for it made Cancel look broken: a scan that had already finished
    /// reading the disk still built and showed its result, and a slow folder or
    /// freeing a large partial result kept the scanning screen up.)
    pub fn cancel(&mut self) {
        if let Some(job) = self.job.take() {
            job.cancel.store(true, Ordering::Relaxed);
        }
    }

    pub fn status(&self) -> Option<ScanStatus> {
        let job = self.job.as_ref()?;
        let p = &job.progress;
        Some(ScanStatus {
            path: job.path.clone(),
            is_new_scan: job.folder.is_none(),
            files: p.files.load(Ordering::Relaxed),
            dirs: p.dirs.load(Ordering::Relaxed),
            bytes: p.bytes.load(Ordering::Relaxed),
            errors: p.errors.load(Ordering::Relaxed),
            elapsed: job.started.elapsed(),
        })
    }

    /// Picks up the result of a finished scan. Returns true when the data changed.
    pub fn poll(&mut self) -> bool {
        let Some(job) = &self.job else { return false };
        let result = match job.result.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => {
                self.job = None;
                self.error = Some("The scan stopped unexpectedly.".into());
                return false;
            }
        };
        let job = self.job.take().unwrap();
        match result {
            Ok(Outcome::NewTree(tree)) => {
                self.tree = Some(tree);
                self.scan_count += 1;
            }
            Ok(Outcome::Folder(id, scanned, disk)) => match self.tree.as_mut() {
                // Only update it if the folder is still part of the scan.
                Some(tree) if tree.contains(id) => {
                    let found = scanned.size;
                    tree.replace_contents(id, scanned);
                    if let Some(disk) = disk {
                        tree.set_hidden_space(HiddenSpace::beside(found, disk));
                    }
                }
                _ => return false,
            },
            Err(ScanError::Cancelled) => return false,
            Err(err) => {
                self.error = Some(err.to_string());
                return false;
            }
        }
        self.last_duration = Some(job.started.elapsed());
        self.changed();
        true
    }

    pub fn is_removing(&self) -> bool {
        self.removing.is_some()
    }

    /// Starts moving `ids` to the Trash or deleting them, on another thread, so a big
    /// folder doesn't freeze the window. Each item is checked first, with the disks read
    /// once for all of them. `poll_removal` hands back what was done.
    pub fn start_removal(&mut self, ids: &[NodeId], how: Removal) -> Result<(), String> {
        if self.is_scanning() {
            return Err("Please wait until the scan has finished.".into());
        }
        if self.is_removing() {
            return Err("Still removing the last items. Try again once that is done.".into());
        }
        let tree = self.tree.as_ref().ok_or("No scan has finished yet.")?;
        let context = Context::here();
        let (mut items, mut refused) = (Vec::new(), Vec::new());
        for &id in ids {
            match removal::plan(tree, id, &context) {
                Ok(path) => items.push((id, path)),
                Err(message) => refused.push(message),
            }
        }
        let paths: Vec<PathBuf> = items.iter().map(|(_, path)| path.clone()).collect();
        let worker = Worker::start(paths.len(), move |steps| {
            let errors: Vec<_> = paths
                .iter()
                .map(|path| {
                    let result = removal::remove_path(path, how).err();
                    steps.step();
                    result
                })
                .collect();
            // Only once all are tried: one may be inside another.
            paths
                .iter()
                .zip(errors)
                .map(|(path, error)| Tried {
                    left: match how {
                        Removal::Delete if error.is_some() => scan_again(path),
                        _ => None,
                    },
                    error,
                })
                .collect()
        })?;
        self.removing = Some(Removing {
            how,
            items,
            refused,
            worker,
        });
        Ok(())
    }

    /// How the removal is getting on, while there is one.
    pub fn removal_status(&self) -> Option<RemovalStatus> {
        let removing = self.removing.as_ref()?;
        let (done, total) = removing.worker.progress();
        Some(RemovalStatus {
            how: removing.how,
            done,
            total,
        })
    }

    /// Picks up a finished removal: takes out of the scan what is gone from the disk.
    pub fn poll_removal(&mut self) -> Option<Removed> {
        let results = match self.removing.as_ref()?.worker.poll() {
            Polled::Working => return None,
            Polled::Done(results) => results,
            Polled::Lost => Vec::new(),
        };
        let removing = self.removing.take().expect("checked above");
        let mut removed = Removed {
            how: removing.how,
            gone: Vec::new(),
            freed: 0,
            halfway: Vec::new(),
            untrashable: Vec::new(),
            trash_error: None,
            failures: removing.refused,
        };
        let Some(tree) = self.tree.as_mut() else {
            return Some(removed);
        };
        let mut results = results.into_iter();
        let mut halfway = Vec::new();
        for (id, path) in removing.items {
            let (error, left) = results.next().map_or((None, None), |t| (t.error, t.left));
            // Gone with a folder it was in: counted with that folder.
            if !tree.contains(id) {
                continue;
            }
            // Trust the disk, not the answer.
            if path.symlink_metadata().is_err() {
                // Its size now, so an item inside another one is not counted twice.
                removed.freed += tree.node(id).size;
                tree.remove(id);
                removed.gone.push(id);
                continue;
            }
            match error {
                Some(err) if err.trash_failed => {
                    removed.untrashable.push(id);
                    removed.trash_error.get_or_insert(err.message);
                }
                Some(err) => removed.failures.push(err.message),
                None => removed
                    .failures
                    .push(format!("{} is still there.", path.display())),
            }
            halfway.extend(left.map(|left| (id, left)));
        }
        // After the loop, which needs the ids of what is inside these folders.
        for (id, left) in halfway {
            // Not part of the scan any more: inside a folder that was just updated.
            if tree.contains(id) {
                tree.replace_contents(id, left);
                removed.halfway.push(id);
            }
        }
        if !removed.gone.is_empty() || !removed.halfway.is_empty() {
            self.changed();
        }
        Some(removed)
    }

    /// Moves an item to the Trash or deletes it, here and now. Returns how many bytes it
    /// used. For anything that may be big, use `start_removal`.
    pub fn remove(&mut self, id: NodeId, how: Removal) -> Result<u64, RemoveError> {
        if self.is_scanning() {
            return Err(RemoveError::refused(
                "Please wait until the scan has finished.",
            ));
        }
        let tree = self
            .tree
            .as_mut()
            .ok_or_else(|| RemoveError::refused("No scan has finished yet."))?;
        let size = if tree.contains(id) {
            tree.node(id).size
        } else {
            0
        };
        removal::remove_node(tree, id, how)?;
        self.changed();
        Ok(size)
    }

    fn spawn(
        &mut self,
        path: PathBuf,
        folder: Option<NodeId>,
        finish: impl FnOnce(ScannedEntry, &Progress, &AtomicBool) -> Outcome + Send + 'static,
    ) -> Result<(), String> {
        if self.job.is_some() {
            return Err("A scan is already running.".into());
        }
        // A new scan would give the items being removed new ids.
        if self.removing.is_some() {
            return Err("Please wait until the removal has finished.".into());
        }
        let progress = Arc::new(Progress::default());
        let cancel = Arc::new(AtomicBool::new(false));
        let (send, result) = mpsc::channel();
        let (thread_path, thread_progress, thread_cancel) =
            (path.clone(), progress.clone(), cancel.clone());
        std::thread::Builder::new()
            .name("scan".into())
            // Building the tree goes one level deeper per folder level, so give it room.
            .stack_size(64 * 1024 * 1024)
            .spawn(move || {
                let scanned = scanner::scan(
                    &thread_path,
                    &ScanOptions::default(),
                    &thread_progress,
                    &thread_cancel,
                );
                let outcome = scanned.map(|s| finish(s, &thread_progress, &thread_cancel));
                // Cancelled while the extras were scanned: nothing to hand back.
                if thread_cancel.load(Ordering::Relaxed) {
                    let _ = send.send(Err(ScanError::Cancelled));
                } else {
                    let _ = send.send(outcome);
                }
            })
            .map_err(|err| format!("Could not start the scan: {err}"))?;
        self.error = None;
        self.job = Some(Job {
            path,
            folder,
            started: Instant::now(),
            progress,
            cancel,
            result,
        });
        Ok(())
    }

    /// The data changed: recount the totals and tell the views.
    fn changed(&mut self) {
        self.summary = self.tree.as_ref().map(summarize);
        self.version += 1;
    }
}

/// What is in the folder at `path` now; `None` when it is not a folder (any more) or
/// can't be read.
fn scan_again(path: &Path) -> Option<ScannedEntry> {
    if !path.symlink_metadata().is_ok_and(|meta| meta.is_dir()) {
        return None;
    }
    let (progress, cancel) = (Progress::default(), AtomicBool::new(false));
    scanner::scan(path, &ScanOptions::default(), &progress, &cancel).ok()
}

fn summarize(tree: &Tree) -> Summary {
    let root = tree.node(Tree::ROOT);
    let mut summary = Summary {
        root_path: tree.root_path.clone(),
        total_size: root.size,
        file_count: root.file_count,
        dir_count: 0,
        unreadable_count: 0,
        needs_access_count: 0,
        hidden: tree.hidden_space().map(|(_, space)| space),
    };
    tree.walk(Tree::ROOT, |_, node| {
        summary.dir_count += u64::from(node.kind == NodeKind::Dir);
        summary.unreadable_count += u64::from(node.flags.unreadable);
        summary.needs_access_count += u64::from(node.flags.lock == Some(Lock::NeedsAccess));
    });
    summary
}
