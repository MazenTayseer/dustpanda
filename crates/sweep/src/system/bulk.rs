//! Lists a folder with macOS's bulk call, `getattrlistbulk`: one system call tells the
//! names, sizes and dates of many files at once, instead of one call per file.
//!
//! Only used on APFS (see `supported`): on other file systems the call is less tried,
//! and there are reports of it listing files over and over on network drives.
//!
//! One known difference with asking about each file: macOS lays small disk images over a
//! few folders in /System/Library/AssetsV2 ("grafts"). For those this gives the date of
//! the folder underneath, and nothing in the answer tells them apart. What is inside, and
//! its size, is the same.

use crate::scan::tree::NodeKind;
use crate::system::listing::{Listed, Listing};
use crate::system::platform::EntryInfo;
use std::cell::RefCell;
use std::ffi::{CString, OsString};
use std::fs::{self, File};
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

// From <sys/attr.h> and <sys/stat.h>; `libc` doesn't have these.
const ATTR_CMN_ERROR: u32 = 0x2000_0000;
const SF_FIRMLINK: u32 = 0x0080_0000;
// Kinds of entries, from <sys/vnode.h>.
const VREG: u32 = 1;
const VDIR: u32 = 2;
const VLNK: u32 = 5;

/// What we ask about every entry. The answers come in the order `parse` reads them.
const COMMON: u32 = libc::ATTR_CMN_NAME
    | libc::ATTR_CMN_DEVID
    | libc::ATTR_CMN_OBJTYPE
    | libc::ATTR_CMN_MODTIME
    | libc::ATTR_CMN_FLAGS
    | libc::ATTR_CMN_FILEID;
const DIR: u32 = libc::ATTR_DIR_MOUNTSTATUS | libc::ATTR_DIR_ALLOCSIZE;
const FILE: u32 = libc::ATTR_FILE_LINKCOUNT | libc::ATTR_FILE_ALLOCSIZE;

const BUFFER_SIZE: usize = 128 * 1024;

thread_local! {
    /// Kept between folders, as making a new one for each takes time.
    static BUFFER: RefCell<Vec<u8>> = RefCell::new(vec![0; BUFFER_SIZE]);
}

/// Whether the folder at `path` is on a file system to use the bulk call on.
pub fn supported(path: &Path) -> bool {
    let Ok(path) = CString::new(path.as_os_str().as_bytes()) else {
        return false;
    };
    let mut stats = std::mem::MaybeUninit::<libc::statfs>::uninit();
    // SAFETY: `path` ends with a zero, and the call fills in `stats` when it returns 0,
    // with a name that ends with a zero.
    let name = unsafe {
        if libc::statfs(path.as_ptr(), stats.as_mut_ptr()) != 0 {
            return false;
        }
        std::ffi::CStr::from_ptr(stats.assume_init_ref().f_fstypename.as_ptr())
    };
    name == c"apfs"
}

/// Lists the folder at `path`. When this fails, nothing of the folder is handed back.
/// Stops early, with what it has so far, once `cancel` is set.
pub fn list(path: &Path, cancel: &AtomicBool) -> io::Result<Listing> {
    BUFFER.with_borrow_mut(|buffer| list_with(path, cancel, buffer))
}

/// `list`, with the answers of each call written to `buffer`.
pub fn list_with(path: &Path, cancel: &AtomicBool, buffer: &mut [u8]) -> io::Result<Listing> {
    let dir = File::open(path)?;
    let mut ask = libc::attrlist {
        bitmapcount: libc::ATTR_BIT_MAP_COUNT,
        reserved: 0,
        commonattr: libc::ATTR_CMN_RETURNED_ATTRS | ATTR_CMN_ERROR | COMMON,
        volattr: 0,
        dirattr: DIR,
        fileattr: FILE,
        forkattr: 0,
    };
    let mut listing = Listing::default();
    while !cancel.load(Ordering::Relaxed) {
        // SAFETY: `dir` is open; the call reads `ask` and writes at most `buffer.len()`
        // bytes to `buffer`. Any bytes are valid there.
        let count = unsafe {
            libc::getattrlistbulk(
                dir.as_raw_fd(),
                (&raw mut ask).cast(),
                buffer.as_mut_ptr().cast(),
                buffer.len(),
                0,
            )
        };
        let Ok(count) = usize::try_from(count) else {
            return Err(io::Error::last_os_error());
        };
        if count == 0 {
            break;
        }
        let mut rest: &[u8] = buffer;
        for _ in 0..count {
            // Each answer starts with its own length.
            let length = Reader(rest).u32().ok_or_else(garbled)? as usize;
            let (answer, after) = rest.split_at_checked(length).ok_or_else(garbled)?;
            rest = after;
            match parse(answer).ok_or_else(garbled)? {
                Answer::Complete(entry) => listing.entries.push(entry),
                Answer::LookAgain(name) => match fs::symlink_metadata(path.join(&name)) {
                    Ok(meta) => listing.entries.push(Listed::new(name, &meta)),
                    Err(_) => listing.errors += 1,
                },
            }
        }
    }
    Ok(listing)
}

fn garbled() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "unexpected folder listing")
}

enum Answer {
    Complete(Listed),
    /// The answer isn't enough: it failed, something is missing, or it is about a folder
    /// that another one is laid over (a mounted disk, or a firmlink such as /Users) and
    /// describes the one underneath.
    LookAgain(OsString),
}

/// Reads the answer about one entry. `None` when it makes no sense.
fn parse(answer: &[u8]) -> Option<Answer> {
    let mut fields = Reader(answer);
    fields.u32()?; // the length
    // Which of the things we asked for follow.
    let common = fields.u32()?;
    let _volume = fields.u32()?;
    let dir = fields.u32()?;
    let file = fields.u32()?;
    let _fork = fields.u32()?;

    let failed = common & ATTR_CMN_ERROR != 0 && fields.u32()? != 0;
    if common & libc::ATTR_CMN_NAME == 0 {
        return None;
    }
    // Where the name is, counted from here, and its length with the zero at its end.
    let from_name = fields.0;
    let start = usize::try_from(fields.i32()?).ok()?;
    let length = fields.u32()? as usize;
    let name = from_name.get(start..start.checked_add(length)?)?;
    let name = OsString::from_vec(name.strip_suffix(&[0])?.to_vec());

    if failed || common & COMMON != COMMON {
        return Some(Answer::LookAgain(name));
    }
    let device = fields.i32()?;
    let object_type = fields.u32()?;
    let modified = fields.i64()?;
    fields.i64()?; // the nanoseconds
    let flags = fields.u32()?;
    let inode = fields.u64()?;

    let (allocated, link_count) = if object_type == VDIR {
        if dir & DIR != DIR {
            return Some(Answer::LookAgain(name));
        }
        let mounted_on = fields.u32()? & libc::DIR_MNTSTATUS_MNTPOINT != 0;
        if mounted_on || flags & SF_FIRMLINK != 0 {
            return Some(Answer::LookAgain(name));
        }
        // Only files are looked up by their links.
        (fields.u64()?, 1)
    } else {
        if file & FILE != FILE {
            return Some(Answer::LookAgain(name));
        }
        let link_count = fields.u32()?;
        (fields.u64()?, link_count.into())
    };
    Some(Answer::Complete(Listed {
        name,
        kind: match object_type {
            VREG => NodeKind::File,
            VDIR => NodeKind::Dir,
            VLNK => NodeKind::Symlink,
            _ => NodeKind::Other,
        },
        info: EntryInfo {
            allocated,
            // The same number `lstat` gives, so the two can be compared.
            device: device as u64,
            inode,
            link_count,
            modified: u64::try_from(modified).unwrap_or(0),
        },
    }))
}

/// Takes numbers off the front of some bytes; `None` once they run out.
struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (taken, rest) = self.0.split_first_chunk::<N>()?;
        self.0 = rest;
        Some(*taken)
    }
    fn u32(&mut self) -> Option<u32> {
        self.take().map(u32::from_ne_bytes)
    }
    fn i32(&mut self) -> Option<i32> {
        self.take().map(i32::from_ne_bytes)
    }
    fn u64(&mut self) -> Option<u64> {
        self.take().map(u64::from_ne_bytes)
    }
    fn i64(&mut self) -> Option<i64> {
        self.take().map(i64::from_ne_bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::MetadataExt;

    /// The top of the disk has both kinds of folders the bulk call gets wrong: mounted
    /// disks (/dev) and firmlinks (/Users). Only lists it; goes into nothing.
    #[test]
    fn mounts_and_firmlinks_are_described_as_they_are_seen() {
        for folder in ["/", "/System/Volumes"] {
            let folder = Path::new(folder);
            let listing = list(folder, &AtomicBool::new(false)).unwrap();
            assert_eq!(listing.errors, 0);
            assert_eq!(listing.entries.len(), fs::read_dir(folder).unwrap().count());
            for entry in listing.entries {
                let path = folder.join(&entry.name);
                let meta = fs::symlink_metadata(&path).unwrap();
                let expected = Listed::new(entry.name, &meta);
                assert_eq!(entry.kind, expected.kind, "{}", path.display());
                assert_eq!(entry.info.device, meta.dev(), "{}", path.display());
                assert_eq!(entry.info.inode, meta.ino(), "{}", path.display());
            }
        }
    }

    #[test]
    fn only_apfs_is_listed_in_bulk() {
        assert!(supported(Path::new("/")));
        assert!(!supported(Path::new("/dev")));
        assert!(!supported(Path::new("/no/such/folder")));
    }

    #[test]
    fn a_cut_off_answer_is_refused() {
        assert!(parse(&[]).is_none());
        assert!(parse(&[0xff; 23]).is_none());
        // Says everything follows, but the name is said to be far outside.
        assert!(parse(&[0x7f; 200]).is_none());
    }

    /// A folder too big for one call: every file is there once, however the calls fall.
    #[test]
    fn big_folders_take_several_calls() {
        let dir = tempfile::tempdir().unwrap();
        let mut expected: Vec<OsString> = (0..3000)
            .map(|n| format!("{n:04} {}", "long name ".repeat(12)).into())
            .collect();
        for name in &expected {
            File::create(dir.path().join(name)).unwrap();
        }
        expected.sort();
        // 3000 names of 125 bytes don't fit in the usual room either.
        for room in [512, 4096, BUFFER_SIZE] {
            let listing =
                list_with(dir.path(), &AtomicBool::new(false), &mut vec![0; room]).unwrap();
            let mut names: Vec<_> = listing.entries.into_iter().map(|e| e.name).collect();
            names.sort();
            assert!(names == expected, "{} names in {room} bytes", names.len());
        }
    }
}
