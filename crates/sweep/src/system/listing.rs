//! Lists one folder: every entry in it, with the facts the scanner needs.

use crate::scan::tree::NodeKind;
#[cfg(target_os = "macos")]
use crate::system::bulk;
use crate::system::platform::{self, EntryInfo};
use std::ffi::OsString;
use std::fs::{self, Metadata};
use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

/// One entry of a folder. Links are described themselves, never what they point to.
pub struct Listed {
    pub name: OsString,
    pub kind: NodeKind,
    pub info: EntryInfo,
}

impl Listed {
    pub fn new(name: OsString, meta: &Metadata) -> Self {
        let file_type = meta.file_type();
        let kind = if file_type.is_symlink() {
            NodeKind::Symlink
        } else if file_type.is_dir() {
            NodeKind::Dir
        } else if file_type.is_file() {
            NodeKind::File
        } else {
            NodeKind::Other
        };
        Listed {
            name,
            kind,
            info: platform::entry_info(meta),
        }
    }
}

/// What is in a folder.
#[derive(Default)]
pub struct Listing {
    pub entries: Vec<Listed>,
    /// How many entries could not be read. They are not in `entries`.
    pub errors: u64,
}

/// How to list the folders of one volume. Both ways give the same result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    /// One system call for many files. Much less work, but only for some file systems.
    #[cfg(target_os = "macos")]
    Bulk,
    /// Bulk, with so little room for the answers that a long name makes it fail.
    #[cfg(all(test, target_os = "macos"))]
    BulkWithRoomFor(usize),
    /// One system call for each file.
    Portable,
}

impl Method {
    /// The fastest way that works for the volume the folder at `path` is on.
    pub fn for_volume_of(path: &Path) -> Self {
        #[cfg(target_os = "macos")]
        if bulk::supported(path) {
            return Method::Bulk;
        }
        let _ = path;
        Method::Portable
    }
}

/// Lists the folder at `path`. Fails only when it can't be opened.
/// Stops early, with what it has so far, once `cancel` is set.
pub fn list(path: &Path, method: Method, cancel: &AtomicBool) -> io::Result<Listing> {
    match method {
        // Whatever goes wrong, the portable way has the last word: a folder it can't open
        // either is reported with its error. Nothing is counted before a listing is
        // complete, so starting over counts nothing twice.
        #[cfg(target_os = "macos")]
        Method::Bulk => bulk::list(path, cancel).or_else(|_| portable(path, cancel)),
        #[cfg(all(test, target_os = "macos"))]
        Method::BulkWithRoomFor(bytes) => {
            bulk::list_with(path, cancel, &mut vec![0; bytes]).or_else(|_| portable(path, cancel))
        }
        Method::Portable => portable(path, cancel),
    }
}

/// Asks for the names first, then about each entry in turn. Works everywhere.
fn portable(path: &Path, cancel: &AtomicBool) -> io::Result<Listing> {
    let mut listing = Listing::default();
    for entry in fs::read_dir(path)? {
        // A folder can hold a huge number of items; stop reading it when cancelled.
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        // An entry can vanish or fail between listing and reading; skip it.
        // `DirEntry::metadata` does not follow symlinks, which is what we want.
        match entry.and_then(|entry| Ok((entry.metadata()?, entry.file_name()))) {
            Ok((meta, name)) => listing.entries.push(Listed::new(name, &meta)),
            Err(_) => listing.errors += 1,
        }
    }
    Ok(listing)
}
