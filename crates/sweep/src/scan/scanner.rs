//! The disk scanner: walks a folder in parallel and measures everything inside.
//!
//! Size rules:
//! - Sizes are the space used on disk (allocated size), like `du` reports.
//! - A file with several hard links is counted once (the first place we see it).
//! - Symbolic links are listed but never followed.
//! - Other volumes are not entered unless `ScanOptions::cross_volumes` is set.
//! - Folders we cannot read are kept, marked `unreadable` and counted. The few macOS
//!   won't even describe are only counted.

use crate::scan::tree::{Flags, NodeKind};
use crate::system::listing::{self, Listed, Method};
use crate::system::locks::Locks;
use crate::system::platform;
use rayon::prelude::*;
use std::collections::HashSet;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

#[derive(Clone, Debug, Default)]
pub struct ScanOptions {
    /// Also scan other disks that are mounted inside the folder.
    pub cross_volumes: bool,
    /// Ask about each file on its own, also where macOS can tell about many at once.
    /// Slower with the same result, so only of use to compare the two.
    pub one_by_one: bool,
}

/// One scanned file or folder, before it is stored in the final `Tree`.
pub struct ScannedEntry {
    pub name: OsString,
    pub kind: NodeKind,
    /// Bytes on disk, including everything inside (for folders).
    pub size: u64,
    pub file_count: u64,
    /// When it was last changed, in seconds since 1970 (0 when unknown).
    pub modified: u64,
    pub flags: Flags,
    pub children: Vec<ScannedEntry>,
}

/// Entries made by hand, to build a tree without scanning (tests, examples).
impl ScannedEntry {
    /// A file of `size` bytes.
    pub fn file(name: &str, size: u64) -> Self {
        ScannedEntry {
            name: name.into(),
            kind: NodeKind::File,
            size,
            file_count: 1,
            modified: 0,
            flags: Flags::default(),
            children: Vec::new(),
        }
    }

    /// A folder holding `children`, as big as they are together.
    pub fn dir(name: &str, children: Vec<ScannedEntry>) -> Self {
        ScannedEntry {
            name: name.into(),
            kind: NodeKind::Dir,
            size: children.iter().map(|c| c.size).sum(),
            file_count: children.iter().map(|c| c.file_count).sum(),
            modified: 0,
            flags: Flags::default(),
            children,
        }
    }
}

/// Live counters the UI can show while a scan runs. Safe to read from any thread.
#[derive(Default)]
pub struct Progress {
    pub files: AtomicU64,
    pub dirs: AtomicU64,
    pub bytes: AtomicU64,
    pub errors: AtomicU64,
}

#[derive(Debug)]
pub enum ScanError {
    Cancelled,
    /// The folder to scan could not be opened at all.
    CannotRead(PathBuf, io::Error),
    /// ...because of macOS privacy protection, which Full Disk Access lifts.
    NeedsFullDiskAccess(PathBuf),
    NotAFolder(PathBuf),
    /// The scanner's worker threads could not be started.
    Threads(rayon::ThreadPoolBuildError),
}

impl std::fmt::Display for ScanError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ScanError::Cancelled => write!(f, "The scan was cancelled."),
            ScanError::NeedsFullDiskAccess(path) => write!(
                f,
                "macOS blocked access to {}. Give the app Full Disk Access to scan it.",
                path.display()
            ),
            ScanError::CannotRead(path, err) => {
                let path = path.display();
                match err.kind() {
                    io::ErrorKind::NotFound => write!(
                        f,
                        "{path} is no longer there. If it is on another disk, connect it and scan again, or choose another folder."
                    ),
                    io::ErrorKind::PermissionDenied => write!(
                        f,
                        "Your account isn’t allowed to open {path}. Choose a folder inside it that is yours, or ask an administrator for access."
                    ),
                    _ => write!(
                        f,
                        "{path} couldn’t be read. If it is on another disk, check that it is still connected, then scan again. ({err})"
                    ),
                }
            }
            ScanError::NotAFolder(path) => write!(
                f,
                "{} is a file, not a folder. Choose the folder it is in.",
                path.display()
            ),
            ScanError::Threads(err) => write!(
                f,
                "The scan couldn’t start. Quit a few other apps, then scan again. ({err})"
            ),
        }
    }
}

/// The space one file takes on disk and when it last changed (seconds since 1970), as
/// a scan counts them.
pub fn measure_file(path: &Path) -> io::Result<(u64, u64)> {
    let meta = fs::metadata(path)?;
    let info = platform::entry_info(&meta);
    Ok((info.allocated, info.modified))
}

/// Scans `root` and everything inside it.
///
/// Runs on several threads at once. Check `progress` from another thread to
/// follow along, and set `cancel` to true to stop early.
pub fn scan(
    root: &Path,
    options: &ScanOptions,
    progress: &Progress,
    cancel: &AtomicBool,
) -> Result<ScannedEntry, ScanError> {
    // A privacy block is only worth explaining when Full Disk Access would lift it.
    // With access granted, what macOS still refuses is locked for every app.
    let privacy_fixable = platform::full_disk_access() != Some(true);
    let cannot_read = |err: io::Error| {
        if privacy_fixable && platform::is_privacy_block(&err) {
            ScanError::NeedsFullDiskAccess(root.to_path_buf())
        } else {
            ScanError::CannotRead(root.to_path_buf(), err)
        }
    };
    // For the starting folder we do follow a symlink, because the user picked it on purpose.
    let meta = fs::metadata(root).map_err(cannot_read)?;
    if !meta.is_dir() {
        return Err(ScanError::NotAFolder(root.to_path_buf()));
    }
    // Fail early with a clear message if the starting folder itself is unreadable.
    fs::read_dir(root).map_err(cannot_read)?;

    let info = platform::entry_info(&meta);
    let device = info.device;
    let rules = platform::volume_rules(root);
    let mut allowed_devices = rules.extra_devices;
    allowed_devices.push(device);

    let scanner = Scanner {
        options,
        progress,
        cancel,
        locks: Locks::here(),
        allowed_devices,
        skip_paths: rules.skip_paths,
        seen_hard_links: Mutex::new(HashSet::new()),
    };
    let root_entry = ScannedEntry {
        name: root.as_os_str().to_owned(),
        kind: NodeKind::Dir,
        size: info.allocated,
        file_count: 0,
        modified: info.modified,
        flags: Flags::default(),
        children: Vec::new(),
    };

    // Our own thread pool, with dustpanda stacks because each folder level uses a bit of stack.
    let threads = std::thread::available_parallelism()
        .map_or(4, |n| n.get())
        .max(4);
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .stack_size(16 * 1024 * 1024)
        .build()
        .map_err(ScanError::Threads)?;
    let result = pool.install(|| scanner.scan_dir(root, root_entry, scanner.volume(root, device)));

    if cancel.load(Ordering::Relaxed) {
        return Err(ScanError::Cancelled);
    }
    Ok(result)
}

/// The volume a folder is on.
#[derive(Clone, Copy)]
struct Volume {
    device: u64,
    /// How to list the folders on it.
    method: Method,
}

struct Scanner<'a> {
    options: &'a ScanOptions,
    progress: &'a Progress,
    cancel: &'a AtomicBool,
    /// Tells what keeps a folder closed.
    locks: Locks,
    allowed_devices: Vec<u64>,
    skip_paths: Vec<PathBuf>,
    /// (device, inode) of every hard-linked file seen so far.
    seen_hard_links: Mutex<HashSet<(u64, u64)>>,
}

impl Scanner<'_> {
    /// The volume the folder at `path` is on, whose number is `device`.
    fn volume(&self, path: &Path, device: u64) -> Volume {
        let method = if self.options.one_by_one {
            Method::Portable
        } else {
            Method::for_volume_of(path)
        };
        Volume { device, method }
    }

    /// Reads one folder, then scans its subfolders in parallel.
    fn scan_dir(&self, path: &Path, mut dir: ScannedEntry, volume: Volume) -> ScannedEntry {
        if self.cancel.load(Ordering::Relaxed) {
            return dir;
        }
        self.progress.dirs.fetch_add(1, Ordering::Relaxed);

        let listing = match listing::list(path, volume.method, self.cancel) {
            Ok(listing) => listing,
            Err(err) => {
                dir.flags.unreadable = true;
                dir.flags.lock = self.locks.why(path, &err);
                self.progress.errors.fetch_add(1, Ordering::Relaxed);
                return dir;
            }
        };
        self.progress
            .errors
            .fetch_add(listing.errors, Ordering::Relaxed);

        let mut subdirs = Vec::new();
        for entry in listing.entries {
            // A folder can hold a huge number of items; stop measuring it when cancelled.
            if self.cancel.load(Ordering::Relaxed) {
                return dir;
            }
            let device = entry.info.device;
            let child = self.measure(entry, path);
            if child.kind == NodeKind::Dir && !child.flags.other_volume {
                let child_path = path.join(&child.name);
                // Another volume can have another file system.
                let volume = if device == volume.device {
                    volume
                } else {
                    self.volume(&child_path, device)
                };
                subdirs.push((child_path, child, volume));
            } else {
                dir.children.push(child);
            }
        }

        // Scan subfolders on whichever threads are free (rayon shares the work).
        let scanned: Vec<ScannedEntry> = subdirs
            .into_par_iter()
            .filter_map(|(child_path, child, volume)| {
                let child = self.scan_dir(&child_path, child, volume);
                let left_out = child.flags.unreadable && is_off_limits(&child_path);
                (!left_out).then_some(child)
            })
            .collect();
        dir.children.extend(scanned);

        dir.size += dir.children.iter().map(|c| c.size).sum::<u64>();
        dir.file_count += dir.children.iter().map(|c| c.file_count).sum::<u64>();
        dir
    }

    /// Measures one entry of the folder at `parent` (without looking inside folders yet).
    fn measure(&self, entry: Listed, parent: &Path) -> ScannedEntry {
        let Listed { name, kind, info } = entry;
        let mut entry = ScannedEntry {
            name,
            kind,
            size: info.allocated,
            file_count: if kind == NodeKind::Dir { 0 } else { 1 },
            modified: info.modified,
            flags: Flags::default(),
            children: Vec::new(),
        };

        if kind == NodeKind::Dir {
            let skipped = self
                .skip_paths
                .iter()
                .any(|skip| skip.file_name() == Some(&entry.name) && skip.parent() == Some(parent));
            let other_volume = !self.allowed_devices.contains(&info.device);
            if skipped || (other_volume && !self.options.cross_volumes) {
                // Its space belongs to another volume, so it adds nothing here.
                entry.flags.other_volume = true;
                entry.size = 0;
            }
        } else {
            if info.link_count > 1 && !self.first_time_seen(info.device, info.inode) {
                entry.flags.hard_link_duplicate = true;
                entry.size = 0;
            }
            self.progress.files.fetch_add(1, Ordering::Relaxed);
            self.progress.bytes.fetch_add(entry.size, Ordering::Relaxed);
        }
        entry
    }

    /// Remembers a hard-linked file. Returns false if we had already seen it.
    fn first_time_seen(&self, device: u64, inode: u64) -> bool {
        self.seen_hard_links.lock().unwrap().insert((device, inode))
    }
}

/// Whether macOS refuses to tell anything at all about the item at `path`, as for some
/// folders of its own services. They count as an error and are left out: asking about
/// each file never finds them, but asking about many at once does.
fn is_off_limits(path: &Path) -> bool {
    fs::symlink_metadata(path).is_err_and(|err| platform::is_privacy_block(&err))
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    use crate::system::bulk;

    /// When reading a folder fails halfway it is read again, and nothing counts twice.
    #[test]
    fn starting_a_folder_over_counts_nothing_twice() {
        const ROOM: usize = 300;
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for n in 0..200 {
            fs::write(root.join(format!("{n}")), [1; 100]).unwrap();
        }
        fs::hard_link(root.join("0"), root.join("link")).unwrap();
        let cancel = AtomicBool::new(false);
        let in_bulk = || bulk::list_with(root, &cancel, &mut [0; ROOM]);
        // There is room for the short names, but not for a long one.
        assert_eq!(in_bulk().unwrap().entries.len(), 201);
        fs::write(root.join("x".repeat(250)), [1; 100]).unwrap();
        assert!(in_bulk().is_err());

        let scan_with = |method| {
            let progress = Progress::default();
            let scanner = Scanner {
                options: &ScanOptions::default(),
                progress: &progress,
                cancel: &cancel,
                locks: Locks::here(),
                allowed_devices: vec![platform::entry_info(&fs::metadata(root).unwrap()).device],
                skip_paths: Vec::new(),
                seen_hard_links: Mutex::new(HashSet::new()),
            };
            let device = scanner.allowed_devices[0];
            let top = ScannedEntry::dir("top", Vec::new());
            let found = scanner.scan_dir(root, top, Volume { device, method });
            let duplicates = found
                .children
                .iter()
                .filter(|c| c.flags.hard_link_duplicate);
            let counted = [&progress.files, &progress.bytes, &progress.errors]
                .map(|count| count.load(Ordering::Relaxed));
            (found.size, found.file_count, duplicates.count(), counted)
        };
        let found = scan_with(Method::BulkWithRoomFor(ROOM));
        assert_eq!(found, scan_with(Method::Portable));
        let (size, files, duplicates, counted) = found;
        assert_eq!((files, duplicates), (202, 1));
        assert_eq!(counted, [202, size, 0]);
    }
}
