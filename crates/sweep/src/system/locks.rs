//! Why a folder could not be opened, and who or what could open it.
//!
//! macOS keeps apps out of folders in three ways, and only one has a switch:
//! - private folders (Mail, Messages, ...), which Full Disk Access opens;
//! - folders that belong to the system or to somebody else, which need an administrator;
//! - folders macOS locks for every app, which nothing opens.
//!
//! The first and the last fail with the same error, so until the app has Full Disk Access
//! they can only be told apart by where they are.

use crate::system::platform;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Lock {
    /// Private: Full Disk Access opens it.
    NeedsAccess,
    /// Private or locked by macOS: only turning Full Disk Access on would tell.
    MayNeedAccess,
    /// It belongs to the system or to somebody else on this computer.
    Administrator,
    /// macOS locks it for every app, whatever is turned on.
    System,
}

/// Folders in a home folder that Full Disk Access opens, and what they hold.
const PRIVATE: &[(&str, &str)] = &[
    ("Library/Mail", "Your mail"),
    ("Library/Messages", "Your messages"),
    ("Library/Safari", "Your browsing"),
    ("Library/Caches/com.apple.Safari", "Your browsing"),
    ("Library/Cookies", "Your browsing"),
    ("Library/Calendars", "Your calendars"),
    ("Library/Reminders", "Your reminders"),
    ("Library/Application Support/AddressBook", "Your contacts"),
    ("Library/Application Support/CallHistoryDB", "Your calls"),
    ("Library/HomeKit", "Your home"),
    ("Library/Suggestions", "Your suggestions"),
    ("Library/Metadata/CoreSpotlight", "Your searches"),
    ("Library/Containers", "Another app’s data"),
    ("Library/Group Containers", "Another app’s data"),
    (
        "Library/Application Support/com.apple.TCC",
        "Privacy settings",
    ),
];

/// Folders macOS keeps to itself even from apps with Full Disk Access.
const MACOS_ONLY: &[&str] = &[
    "/private/var/protected",
    "/private/var/folders",
    "/private/var/db/oah",
    "/private/var/db/KernelExtensionManagement",
];

/// Tells what keeps the folders of one scan closed.
pub struct Locks {
    home: Option<PathBuf>,
    /// Whether the app has Full Disk Access (see `platform::full_disk_access`).
    access: Option<bool>,
}

impl Locks {
    /// For this computer, as things are now.
    pub fn here() -> Self {
        Locks::new(
            std::env::var_os("HOME").map(PathBuf::from),
            platform::full_disk_access(),
        )
    }

    pub fn new(home: Option<PathBuf>, access: Option<bool>) -> Self {
        Locks { home, access }
    }

    /// What keeps the folder at `path` closed, going by the error opening it gave. `None`
    /// when it is something else, such as a folder of your own that you closed yourself.
    pub fn why(&self, path: &Path, err: &io::Error) -> Option<Lock> {
        if platform::is_privacy_block(err) {
            return Some(if self.access == Some(true) {
                // What Full Disk Access opens is open by now.
                Lock::System
            } else if self.private_place(path).is_some() {
                Lock::NeedsAccess
            } else if MACOS_ONLY.iter().any(|place| path.starts_with(place)) {
                Lock::System
            } else {
                Lock::MayNeedAccess
            });
        }
        let denied = err.kind() == io::ErrorKind::PermissionDenied;
        (denied && platform::owner(path) != Some(Owner::You)).then_some(Lock::Administrator)
    }

    /// What a private folder holds ("Your mail"), when `path` is one or inside one.
    pub fn private_place(&self, path: &Path) -> Option<&'static str> {
        let inside = path.strip_prefix(self.home.as_ref()?).ok()?;
        PRIVATE
            .iter()
            .find(|(place, _)| inside.starts_with(place))
            .map(|(_, holds)| *holds)
    }
}

/// Whose a folder is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Owner {
    You,
    System,
    /// Somebody else with an account here, by their short name.
    Person(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn why(access: Option<bool>, path: &str, code: i32) -> Option<Lock> {
        let locks = Locks::new(Some("/Users/sam".into()), access);
        locks.why(Path::new(path), &io::Error::from_raw_os_error(code))
    }

    #[cfg(target_os = "macos")]
    const EPERM: i32 = 1;
    const EACCES: i32 = 13;

    #[cfg(target_os = "macos")]
    #[test]
    fn only_known_private_folders_are_said_to_need_access() {
        for path in ["/Users/sam/Library/Mail", "/Users/sam/Library/Containers/x"] {
            assert_eq!(why(Some(false), path, EPERM), Some(Lock::NeedsAccess));
            assert_eq!(why(None, path, EPERM), Some(Lock::NeedsAccess));
        }
        for path in [
            "/private/var/protected/trustd/private",
            "/private/var/db/oah",
        ] {
            assert_eq!(why(Some(false), path, EPERM), Some(Lock::System));
        }
        let unknown = "/private/var/db/CoreDuet";
        assert_eq!(why(Some(false), unknown, EPERM), Some(Lock::MayNeedAccess));
        // A folder that only starts with the same letters is not a private one.
        let lookalike = "/Users/sam/Library/Mailbox";
        assert_eq!(
            why(Some(false), lookalike, EPERM),
            Some(Lock::MayNeedAccess)
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn with_access_on_what_is_still_closed_is_locked_by_macos() {
        for path in ["/Users/sam/Library/Mail", "/private/var/db/CoreDuet"] {
            assert_eq!(why(Some(true), path, EPERM), Some(Lock::System));
        }
    }

    #[cfg(unix)]
    #[test]
    fn folders_of_others_need_an_administrator_and_never_access() {
        // The system's own, whoever runs the test.
        for access in [Some(true), Some(false), None] {
            assert_eq!(why(access, "/usr", EACCES), Some(Lock::Administrator));
        }
        // A folder of your own is closed by its own permissions.
        let own = tempfile::tempdir().unwrap();
        assert_eq!(why(Some(false), own.path().to_str().unwrap(), EACCES), None);
        // Nothing to do with permissions.
        assert_eq!(why(Some(false), "/usr", 5), None);
    }
}
