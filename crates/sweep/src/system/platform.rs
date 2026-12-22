//! Everything that works differently on macOS, Linux and Windows lives here,
//! so the rest of the code can stay the same on every system.

use crate::system::locks::Owner;
use std::fs::Metadata;
use std::io;
use std::path::{Path, PathBuf};

/// The facts about one file or folder that the scanner needs.
pub struct EntryInfo {
    /// Space the entry really uses on disk, in bytes ("allocated size").
    pub allocated: u64,
    /// Which volume (disk) the entry lives on.
    pub device: u64,
    /// The file's number on its volume. `device` + `inode` identify a file uniquely.
    pub inode: u64,
    /// How many folder entries point at this same file (more than 1 = hard links).
    pub link_count: u64,
    /// When it was last changed, in seconds since 1970 (0 when unknown).
    pub modified: u64,
}

/// `meta`'s modification time in seconds since 1970, or 0 when the system has none.
fn modified_secs(meta: &Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs())
}

#[cfg(unix)]
pub fn entry_info(meta: &Metadata) -> EntryInfo {
    use std::os::unix::fs::MetadataExt;
    EntryInfo {
        // `blocks` is always counted in 512-byte units, whatever the disk uses.
        allocated: meta.blocks() * 512,
        device: meta.dev(),
        inode: meta.ino(),
        link_count: meta.nlink(),
        modified: modified_secs(meta),
    }
}

#[cfg(not(unix))]
pub fn entry_info(meta: &Metadata) -> EntryInfo {
    // TODO(windows): use GetCompressedFileSizeW for the true allocated size, and the
    // volume serial number + file index for `device` / `inode` (hard links).
    // Until then: round the length up to a typical 4 KiB cluster.
    const CLUSTER: u64 = 4096;
    EntryInfo {
        allocated: meta.len().div_ceil(CLUSTER) * CLUSTER,
        device: 0,
        inode: 0,
        link_count: 1,
        modified: modified_secs(meta),
    }
}

/// Extra rules for staying on "the same disk" while scanning.
pub struct VolumeRules {
    /// Volumes besides the starting folder's own volume that we may enter.
    pub extra_devices: Vec<u64>,
    /// Folders we never enter (used to avoid counting things twice).
    pub skip_paths: Vec<PathBuf>,
}

/// On macOS, "/" is a read-only system volume. Your own files live on a second
/// "Data" volume that macOS stitches into "/" (/Users, /Applications, ...).
/// To show the whole "Macintosh HD", we allow that Data volume, and skip the
/// place where it is mounted a second time (/System/Volumes/Data) so nothing
/// is counted twice. (Recent macOS versions report the same device number for
/// both, so the skip is what really prevents double counting.)
pub fn volume_rules(root: &Path) -> VolumeRules {
    let mut rules = VolumeRules {
        extra_devices: Vec::new(),
        skip_paths: Vec::new(),
    };
    let data = PathBuf::from("/System/Volumes/Data");
    // Scanning inside the Data mount itself is fine: then nothing is seen twice.
    // Anywhere else (/, /System, ...) we must not walk into it.
    if cfg!(target_os = "macos")
        && !root.starts_with(&data)
        && let Ok(meta) = std::fs::symlink_metadata(&data)
    {
        if root == Path::new("/") {
            rules.extra_devices.push(entry_info(&meta).device);
        }
        rules.skip_paths.push(data);
    }
    rules
}

/// True when an error means macOS itself blocked this: a private folder, which Full Disk
/// Access opens, or one it locks for every app (`locks` tells them apart).
pub fn is_privacy_block(err: &io::Error) -> bool {
    // macOS reports privacy blocks as EPERM (1); ordinary permission problems are EACCES (13).
    cfg!(target_os = "macos") && err.raw_os_error() == Some(1)
}

/// Whether the app has Full Disk Access: `Some(true)` or `Some(false)` on macOS,
/// `None` where there is no such setting or it could not be told.
///
/// Opens macOS's own privacy database, which only apps with Full Disk Access may read.
/// With access granted, the folders macOS still refuses are locked for every app
/// (System Integrity Protection), so no setting can make them readable.
pub fn full_disk_access() -> Option<bool> {
    #[cfg(target_os = "macos")]
    {
        const TCC_DB: &str = "Library/Application Support/com.apple.TCC/TCC.db";
        let home = std::env::var_os("HOME").map(|h| PathBuf::from(h).join(TCC_DB));
        let system = Path::new("/").join(TCC_DB);
        for path in home.into_iter().chain([system]) {
            match std::fs::File::open(&path) {
                Ok(_) => return Some(true),
                Err(err) if is_privacy_block(&err) => return Some(false),
                Err(_) => {} // missing: try the next one
            }
        }
        None
    }
    #[cfg(not(target_os = "macos"))]
    {
        None
    }
}

/// Whose the item at `path` is; `None` when that can't be told.
pub fn owner(path: &Path) -> Option<Owner> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let uid = std::fs::symlink_metadata(path).ok()?.uid();
        if uid == rustix::process::getuid().as_raw() {
            return Some(Owner::You);
        }
        // People's accounts start at 501 on macOS and at 1000 on Linux.
        if uid < if cfg!(target_os = "macos") { 501 } else { 1000 } {
            return Some(Owner::System);
        }
        user_name(uid).map(Owner::Person)
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        None
    }
}

/// The short name of the account `uid`.
#[cfg(target_os = "macos")]
fn user_name(uid: u32) -> Option<String> {
    let mut buffer = vec![0; 4096];
    let mut entry = std::mem::MaybeUninit::<libc::passwd>::uninit();
    let mut found = std::ptr::null_mut();
    // SAFETY: the call fills in `entry`, whose texts point into `buffer`; both outlive it.
    // `found` stays null unless it did.
    unsafe {
        let failed = libc::getpwuid_r(
            uid,
            entry.as_mut_ptr(),
            buffer.as_mut_ptr(),
            buffer.len(),
            &mut found,
        );
        if failed != 0 || found.is_null() {
            return None;
        }
        let name = std::ffi::CStr::from_ptr((*found).pw_name);
        Some(name.to_string_lossy().into_owned())
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
fn user_name(_uid: u32) -> Option<String> {
    None
}

/// Moves a file or folder to the Trash. Never deletes permanently. A symlink is moved
/// itself, never what it points to.
pub fn move_to_trash(path: &Path) -> io::Result<()> {
    #[cfg(target_os = "macos")]
    {
        use objc2_foundation::{NSFileManager, NSURL};
        // Unlike asking Finder with AppleScript, this needs no "Automation" permission.
        // The pool frees what it makes: this runs on a thread that has none.
        objc2::rc::autoreleasepool(|_| {
            let url = NSURL::from_file_path(path)
                .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidFilename))?;
            NSFileManager::defaultManager()
                .trashItemAtURL_resultingItemURL_error(&url, None)
                .map_err(|err| io::Error::other(err.localizedDescription().to_string()))
        })
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = path;
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "moving to the Trash only works on macOS",
        ))
    }
}

/// Shows an item in Finder / Explorer / the file manager.
pub fn reveal_in_file_manager(path: &Path) -> io::Result<()> {
    let mut command = if cfg!(target_os = "macos") {
        let mut c = std::process::Command::new("/usr/bin/open");
        c.arg("-R").arg(path);
        c
    } else if cfg!(windows) {
        let mut c = std::process::Command::new("explorer");
        c.arg(format!("/select,{}", path.display()));
        c
    } else {
        // Most Linux file managers can't select an item, so open the folder it is in.
        let mut c = std::process::Command::new("xdg-open");
        c.arg(path.parent().unwrap_or(path));
        c
    };
    command.spawn().map(|_| ())
}

/// Opens the system settings page where the user can grant Full Disk Access.
pub fn open_full_disk_access_settings() -> io::Result<()> {
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("/usr/bin/open")
            .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles")
            .spawn()?;
        Ok(())
    }
    #[cfg(not(target_os = "macos"))]
    {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "Full Disk Access is a macOS setting",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "macos")]
    #[test]
    fn scanning_macintosh_hd_skips_the_second_data_mount() {
        let data = vec![PathBuf::from("/System/Volumes/Data")];
        assert_eq!(volume_rules(Path::new("/")).skip_paths, data);
        // Also when scanning (or rescanning) /System on its own.
        assert_eq!(volume_rules(Path::new("/System")).skip_paths, data);
        // Scanning inside the Data volume needs no skip.
        let inside = volume_rules(Path::new("/System/Volumes/Data/Users"));
        assert!(inside.skip_paths.is_empty());
    }
}
