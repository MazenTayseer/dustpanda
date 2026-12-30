//! Removing items of the scan: to the Trash, or permanently.
//! Both refuse protected places, and the UI always asks the user to confirm first.
//!
//! Removing a big folder takes a while, so the apps check items on the UI thread
//! (`plan`), remove them on a `Worker` thread (`remove_path`), and then take out of the
//! scan only what is really gone from the disk.

use crate::scan::tree::{NodeId, Tree};
use crate::system::platform;
use crate::system::protection::{self, Context, Protection};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Removal {
    /// To the Trash, where it can be put back.
    Trash,
    /// Gone for good.
    Delete,
}

/// Why an item was not removed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoveError {
    pub message: String,
    /// True when the item is fine to remove but could not go to the Trash (some external
    /// and network drives have none). Deleting it permanently may still work.
    pub trash_failed: bool,
}

impl RemoveError {
    /// The item may not be removed at all (protected, gone, mid-scan...).
    pub fn refused(message: impl Into<String>) -> Self {
        RemoveError {
            message: message.into(),
            trash_failed: false,
        }
    }
}

/// Removes an item, to the Trash or permanently (folders with everything inside), and
/// takes it out of the scan. A symlink is removed itself; what it points to is never
/// touched.
pub fn remove_node(tree: &mut Tree, id: NodeId, how: Removal) -> Result<(), RemoveError> {
    let path = plan(tree, id, &Context::here()).map_err(RemoveError::refused)?;
    remove_path(&path, how)?;
    tree.remove(id);
    Ok(())
}

/// Removes what `plan` said may go: the slow part, which touches only the disk, so it
/// can run on another thread. A symlink is removed itself, never what it points to.
pub fn remove_path(path: &Path, how: Removal) -> Result<(), RemoveError> {
    match how {
        Removal::Trash => platform::move_to_trash(path).map_err(|e| RemoveError {
            message: format!("Could not move {} to the Trash: {e}", path.display()),
            trash_failed: true,
        }),
        Removal::Delete => delete_path(path).map_err(|e| {
            // A folder may be half gone by then: the apps measure it again.
            let halfway = if path.is_dir() {
                ". Some of it may be gone already; its size is now what is left"
            } else {
                ""
            };
            RemoveError::refused(format!("Could not delete {}: {e}{halfway}", path.display()))
        }),
    }
}

const NOT_A_FOLDER: &str = "Hidden space is not a folder, so there is nothing to remove.";

/// Whether an item of `tree` may be removed: `protection::check_with` for its path, and
/// never the hidden space, which has none.
pub fn protection_of(tree: &Tree, id: NodeId, context: &Context) -> Protection {
    if tree.node(id).flags.hidden_space {
        Protection::Blocked(NOT_A_FOLDER.into())
    } else {
        protection::check_with(&tree.path(id), context)
    }
}

/// The item's path, after checking it may be removed and is still there. `context`
/// holds the home folder and disks, read once for a whole batch.
pub fn plan(tree: &Tree, id: NodeId, context: &Context) -> Result<PathBuf, String> {
    if !tree.contains(id) {
        return Err("That item is no longer part of the scan.".into());
    }
    if id == Tree::ROOT {
        return Err("The scanned folder itself can’t be removed from here.".into());
    }
    if tree.node(id).flags.hidden_space {
        return Err(NOT_A_FOLDER.into());
    }
    let path = tree.path(id);
    // Something a probe reported (see `Session::start_scan_with_probe`) has no place on
    // disk; a relative path would point into whatever the current folder is.
    if !path.is_absolute() {
        return Err("That item is not a file, so it can’t be removed from here.".into());
    }
    if let Protection::Blocked(reason) = protection::check_with(&path, context) {
        return Err(format!("{} can’t be removed. {reason}", path.display()));
    }
    // It may have been moved or deleted since the scan.
    fs::symlink_metadata(&path).map_err(|_| format!("{} no longer exists.", path.display()))?;
    Ok(path)
}

fn delete_path(path: &Path) -> std::io::Result<()> {
    // `symlink_metadata` describes a symlink itself, so a link to a folder is removed as a file.
    if fs::symlink_metadata(path)?.is_dir() {
        folder::delete(path)
    } else {
        fs::remove_file(path)
    }
}

/// Deleting a folder with everything inside, a little slower than it could be.
#[cfg(unix)]
mod folder {
    use rustix::fs::{AtFlags, CWD, Dev, Dir, FileType, Mode, OFlags};
    use rustix::io::Errno;
    use std::ffi::CStr;
    use std::io;
    use std::os::fd::OwnedFd;
    use std::path::Path;

    /// Files deleted between short pauses, and how long each pause is. Every deleted file is
    /// news macOS sends to every app that watches the disk (Spotlight, Time Machine, editors).
    /// Deleting 150,000 files at full speed kept its `fseventsd` service above 100% CPU and
    /// made the whole Mac stutter; these pauses lower that by about a third, for a delete
    /// about 1.5 times as long.
    const FILES_PER_PAUSE: usize = 500;
    const PAUSE: std::time::Duration = std::time::Duration::from_millis(10);

    /// Deletes `folder` with everything inside. Works on open folders, never on paths, so
    /// a folder swapped for a link meanwhile leads nowhere else: links are removed
    /// themselves, never followed. What something else deletes first is fine.
    pub fn delete(folder: &Path) -> io::Result<()> {
        let dir = open(CWD, folder)?;
        let disk = rustix::fs::fstat(&dir)?.st_dev;
        empty(&dir, disk, &mut 0)?;
        gone(rustix::fs::unlinkat(CWD, folder, AtFlags::REMOVEDIR))
    }

    fn open(at: impl std::os::fd::AsFd, name: impl rustix::path::Arg) -> Result<OwnedFd, Errno> {
        let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        rustix::fs::openat(at, name, flags, Mode::empty())
    }

    /// Deletes everything in `dir`, pausing every `FILES_PER_PAUSE` files. `deleted` counts
    /// across the whole folder.
    fn empty(dir: &OwnedFd, disk: Dev, deleted: &mut usize) -> io::Result<()> {
        // Listed first: deleting while reading a folder can skip some of it.
        let entries = Dir::read_from(dir)?.collect::<Result<Vec<_>, _>>()?;
        for entry in entries {
            let name = entry.file_name();
            if name == c"." || name == c".." {
                continue;
            }
            let is_folder = match entry.file_type() {
                FileType::Directory => true,
                // Some disks don't say: opening it as a folder tells.
                FileType::Unknown => true,
                _ => false,
            };
            remove(dir, name, is_folder, disk, deleted)?;
            *deleted += 1;
            if (*deleted).is_multiple_of(FILES_PER_PAUSE) {
                std::thread::sleep(PAUSE);
            }
        }
        Ok(())
    }

    /// Deletes one entry of `dir`, listed as a folder or not. A folder on another disk than
    /// `disk` stops it: `plan` refuses a folder with a disk mounted in it, but one can be
    /// mounted after that check.
    pub(super) fn remove(
        dir: &OwnedFd,
        name: &CStr,
        is_folder: bool,
        disk: Dev,
        deleted: &mut usize,
    ) -> io::Result<()> {
        if is_folder {
            match open(dir, name) {
                Ok(child) => {
                    if rustix::fs::fstat(&child)?.st_dev != disk {
                        return Err(io::Error::other(format!(
                            "another disk is mounted at {}",
                            name.to_string_lossy()
                        )));
                    }
                    empty(&child, disk, deleted)?;
                    return gone(rustix::fs::unlinkat(dir, name, AtFlags::REMOVEDIR));
                }
                Err(Errno::NOENT) => return Ok(()),
                // Not a folder (any more): a link or a file, removed as such.
                Err(Errno::NOTDIR | Errno::LOOP) => {}
                Err(err) => return Err(err.into()),
            }
        }
        gone(rustix::fs::unlinkat(dir, name, AtFlags::empty()))
    }

    /// Something that is gone already counts as deleted.
    fn gone(result: Result<(), Errno>) -> io::Result<()> {
        match result {
            Ok(()) | Err(Errno::NOENT) => Ok(()),
            Err(err) => Err(err.into()),
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::fs;

        /// While a folder is deleted, another program swaps a folder in it for a link:
        /// the link goes, what it points to stays.
        #[test]
        fn a_folder_swapped_for_a_link_is_not_followed() {
            let temp = tempfile::tempdir().unwrap();
            let (doomed, precious) = (temp.path().join("doomed"), temp.path().join("precious"));
            fs::create_dir(&doomed).unwrap();
            fs::create_dir(&precious).unwrap();
            fs::write(precious.join("work.txt"), "work").unwrap();
            let dir = open(CWD, &doomed).unwrap();
            let disk = rustix::fs::fstat(&dir).unwrap().st_dev;

            // Listed as a folder, a link by the time it is its turn.
            std::os::unix::fs::symlink(&precious, doomed.join("package")).unwrap();
            remove(&dir, c"package", true, disk, &mut 0).unwrap();
            assert!(doomed.join("package").symlink_metadata().is_err());
            assert!(precious.join("work.txt").exists());

            // The folder itself, swapped after it was checked: refused.
            fs::remove_dir(&doomed).unwrap();
            std::os::unix::fs::symlink(&precious, &doomed).unwrap();
            assert!(delete(&doomed).is_err());
            assert!(precious.join("work.txt").exists());
        }

        #[test]
        fn what_is_already_gone_does_not_stop_the_delete() {
            let temp = tempfile::tempdir().unwrap();
            let dir = open(CWD, temp.path()).unwrap();
            let disk = rustix::fs::fstat(&dir).unwrap().st_dev;
            for is_folder in [true, false] {
                remove(&dir, c"gone", is_folder, disk, &mut 0).unwrap();
            }
        }

        #[test]
        fn a_folder_on_another_disk_is_not_entered() {
            let temp = tempfile::tempdir().unwrap();
            fs::create_dir(temp.path().join("mounted")).unwrap();
            fs::write(temp.path().join("mounted/file"), "").unwrap();
            let dir = open(CWD, temp.path()).unwrap();
            let elsewhere = rustix::fs::fstat(&dir).unwrap().st_dev + 1;
            assert!(remove(&dir, c"mounted", true, elsewhere, &mut 0).is_err());
            assert!(temp.path().join("mounted/file").exists());
        }
    }
}

#[cfg(not(unix))]
mod folder {
    /// Deletes a folder with everything inside; links are removed themselves.
    pub fn delete(folder: &std::path::Path) -> std::io::Result<()> {
        std::fs::remove_dir_all(folder)
    }
}

/// How far a `Worker` has got: steps done of how many.
#[derive(Debug, Default)]
pub struct Steps {
    done: AtomicUsize,
    total: AtomicUsize,
}

impl Steps {
    /// One more step is done.
    pub fn step(&self) {
        self.done.fetch_add(1, Ordering::Relaxed);
    }

    /// Sets how many steps there are, when the work finds out on its own thread.
    pub fn set_total(&self, total: usize) {
        self.total.store(total, Ordering::Relaxed);
    }
}

/// What a `Worker` has to say this frame.
#[derive(Debug, PartialEq, Eq)]
pub enum Polled<R> {
    Working,
    Done(R),
    /// The thread stopped without an answer (it panicked): trust the disk.
    Lost,
}

/// Work that touches the disk (removing, or an administrator's step that waits for the
/// password), on a thread of its own so the window keeps drawing.
pub struct Worker<R> {
    steps: Arc<Steps>,
    result: Receiver<R>,
}

impl<R: Send + 'static> Worker<R> {
    /// Starts `work` on its own thread. It tells `Steps` how far it has got, out of
    /// `total` to begin with.
    pub fn start(
        total: usize,
        work: impl FnOnce(&Steps) -> R + Send + 'static,
    ) -> Result<Self, String> {
        let steps = Arc::new(Steps::default());
        steps.set_total(total);
        let (send, result) = mpsc::channel();
        let thread_steps = steps.clone();
        std::thread::Builder::new()
            .name("removal".into())
            .spawn(move || {
                let _ = send.send(work(&thread_steps));
            })
            .map_err(|err| format!("Could not start removing: {err}"))?;
        Ok(Worker { steps, result })
    }

    /// Steps done, and of how many.
    pub fn progress(&self) -> (usize, usize) {
        let total = self.steps.total.load(Ordering::Relaxed);
        (self.steps.done.load(Ordering::Relaxed).min(total), total)
    }

    /// The answer, once the work is done.
    pub fn poll(&self) -> Polled<R> {
        match self.result.try_recv() {
            Ok(result) => Polled::Done(result),
            Err(TryRecvError::Empty) => Polled::Working,
            Err(TryRecvError::Disconnected) => Polled::Lost,
        }
    }

    /// Waits for the answer (for tests and command-line tools).
    pub fn wait(self) -> Option<R> {
        self.result.recv().ok()
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::scan::scanner::ScannedEntry;

    /// Removal itself checks protected places, not only the UI. The paths here can't
    /// exist, so if the check ever broke, the test fails on "no longer exists" instead
    /// of deleting anything.
    #[test]
    fn protected_places_are_refused_before_anything_is_touched() {
        for root in ["/System", "/usr/bin", "/private/etc"] {
            let mut tree = Tree::from_scan(
                PathBuf::from(root),
                ScannedEntry::dir(
                    root,
                    vec![ScannedEntry::dir("dustpanda-test-never-exists", vec![])],
                ),
            );
            let id = tree.node(Tree::ROOT).children[0];
            for how in [Removal::Delete, Removal::Trash] {
                let error = remove_node(&mut tree, id, how).unwrap_err();
                assert!(
                    error.message.contains("can’t be removed") && !error.trash_failed,
                    "{root}: {}",
                    error.message
                );
                assert!(tree.contains(id));
            }
        }
    }

    #[test]
    fn a_worker_reports_its_steps_and_its_answer() {
        let (go, wait) = mpsc::channel::<()>();
        let worker = Worker::start(3, move |steps| {
            steps.step();
            wait.recv().unwrap();
            steps.step();
            7
        })
        .unwrap();
        // Still waiting: the window keeps going.
        assert_eq!(worker.poll(), Polled::Working);
        go.send(()).unwrap();
        while worker.progress().0 < 2 {
            std::thread::yield_now();
        }
        assert_eq!(worker.progress(), (2, 3));
        assert_eq!(worker.wait(), Some(7));

        let lost = Worker::<()>::start(1, |_| panic!("lost")).unwrap();
        let answer = loop {
            match lost.poll() {
                Polled::Working => std::thread::yield_now(),
                answer => break answer,
            }
        };
        assert_eq!(answer, Polled::Lost);
    }
}
