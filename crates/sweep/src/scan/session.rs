//! The current scan result and the scan running in the background, if any.
//!
//! Scans run on their own thread. The UI calls `poll` every frame: it picks up
//! a finished result and reads live progress without waiting.

use crate::scan::scanner::{self, Progress, ScanError, ScanOptions, ScannedEntry};
use crate::scan::tree::{NodeId, NodeKind, Tree};
use crate::system::removal::{self, Removal, RemoveError};
use std::path::PathBuf;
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
    pub privacy_blocked_count: u64,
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
    Folder(NodeId, ScannedEntry),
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

#[derive(Default)]
pub struct Session {
    tree: Option<Tree>,
    summary: Option<Summary>,
    job: Option<Job>,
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

    /// Starts scanning a folder. The previous result stays until the new one is ready.
    pub fn start_scan(&mut self, path: PathBuf) -> Result<(), String> {
        self.start_scan_with(path, Vec::new())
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
        self.spawn(path, Some(id), move |scanned, _, _| {
            Outcome::Folder(id, scanned)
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
            Ok(Outcome::Folder(id, scanned)) => match self.tree.as_mut() {
                // Only update it if the folder is still part of the scan.
                Some(tree) if tree.contains(id) => tree.replace_contents(id, scanned),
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

    /// Moves an item to the Trash or deletes it. Returns how many bytes it used.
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

fn summarize(tree: &Tree) -> Summary {
    let root = tree.node(Tree::ROOT);
    let mut summary = Summary {
        root_path: tree.root_path.clone(),
        total_size: root.size,
        file_count: root.file_count,
        dir_count: 0,
        unreadable_count: 0,
        privacy_blocked_count: 0,
    };
    tree.walk(Tree::ROOT, |_, node| {
        summary.dir_count += u64::from(node.kind == NodeKind::Dir);
        summary.unreadable_count += u64::from(node.flags.unreadable);
        summary.privacy_blocked_count += u64::from(node.flags.privacy_blocked);
    });
    summary
}
