//! Places that must never be moved to the Trash, and places that deserve a warning.
//!
//! "Blocked" covers disks, the home folder and its standard folders, and the
//! folders the operating system itself depends on. "Caution" covers things that
//! are fine to remove but easy to regret, like an app's settings in ~/Library.

use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Protection {
    Allowed,
    Caution(String),
    Blocked(String),
}

/// Folders that are blocked themselves (their contents are fine).
#[cfg(unix)]
const BLOCKED_EXACT: &[&str] = &[
    "/",
    "/Applications",
    "/Library",
    "/Users",
    "/Volumes",
    "/private",
    "/private/var",
    "/private/tmp",
    "/var",
    "/tmp",
    "/opt",
    "/cores",
    "/usr/local",
    "/home",
    "/root",
    "/mnt",
    "/media",
    "/srv",
];
#[cfg(windows)]
const BLOCKED_EXACT: &[&str] = &[
    "C:\\Users",
    "C:\\ProgramData",
    "C:\\Program Files",
    "C:\\Program Files (x86)",
];

/// Folders whose contents are blocked too: the operating system lives there.
#[cfg(unix)]
const BLOCKED_TREES: &[&str] = &[
    "/System",
    "/bin",
    "/sbin",
    "/usr",
    "/etc",
    "/private/etc",
    "/dev",
    "/boot",
    "/proc",
    "/sys",
    "/lib",
    "/lib64",
];
#[cfg(windows)]
const BLOCKED_TREES: &[&str] = &["C:\\Windows"];

/// Inside these, `/usr/local` is fine even though `/usr` is blocked.
#[cfg(unix)]
const ALLOWED_TREES: &[&str] = &["/usr/local"];
#[cfg(windows)]
const ALLOWED_TREES: &[&str] = &[];

/// The standard folders in a home folder (blocked themselves, contents fine).
const HOME_FOLDERS: &[&str] = &[
    "Desktop",
    "Documents",
    "Downloads",
    "Library",
    "Movies",
    "Music",
    "Pictures",
    "Public",
    "Applications",
    "Videos",
    "AppData",
];

/// Decides whether `path` may be moved to the Trash.
/// `home` is the user's home folder and `mounts` the mount points of every disk.
pub fn check(path: &Path, home: Option<&Path>, mounts: &[PathBuf]) -> Protection {
    let blocked = |why: &str| Protection::Blocked(why.to_string());

    if path.parent().is_none() || mounts.iter().any(|m| m == path) {
        return blocked("This is a whole disk.");
    }
    if let Some(home) = home {
        if path == home {
            return blocked("This is your home folder.");
        }
        if path.parent() == Some(home)
            && let Some(name) = path.file_name().and_then(|n| n.to_str())
            && HOME_FOLDERS.contains(&name)
        {
            return blocked(
                "This is one of your standard folders. You can remove what is inside it.",
            );
        }
    }
    if BLOCKED_EXACT.iter().any(|b| path == Path::new(b)) {
        return blocked("The system needs this folder.");
    }
    let allowed_tree = ALLOWED_TREES.iter().any(|a| path.starts_with(a));
    if !allowed_tree && BLOCKED_TREES.iter().any(|b| path.starts_with(b)) {
        return blocked("This is part of the operating system.");
    }

    if let Some(home) = home {
        if path.starts_with(home.join("Library")) {
            return Protection::Caution("Apps keep settings and data here. Quit the app first, and only remove what you recognise.".into());
        }
        if path.parent() == Some(home)
            && path
                .file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with('.'))
        {
            return Protection::Caution(
                "A hidden settings folder. Tools you use may rely on it.".into(),
            );
        }
    }
    if path.starts_with("/Library") {
        return Protection::Caution(
            "Apps and the system share data here. Only remove what you recognise.".into(),
        );
    }
    Protection::Allowed
}

/// `check` with this computer's home folder and disks.
pub fn check_here(path: &Path) -> Protection {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from);
    let mounts: Vec<PathBuf> = crate::system::volumes::list()
        .into_iter()
        .map(|v| PathBuf::from(v.mount_point))
        .collect();
    check(path, home.as_deref(), &mounts)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn level(path: &str) -> Protection {
        check(
            Path::new(path),
            Some(Path::new("/Users/me")),
            &[PathBuf::from("/Volumes/Backup")],
        )
    }

    #[test]
    fn disks_home_and_system_are_blocked() {
        for path in [
            "/",
            "/Volumes/Backup",
            "/Users/me",
            "/Users/me/Downloads",
            "/Users/me/Library",
            "/System/Library/Fonts",
            "/usr/bin",
            "/Applications",
        ] {
            assert!(
                matches!(level(path), Protection::Blocked(_)),
                "{path} should be blocked"
            );
        }
    }

    #[test]
    fn app_data_gets_a_warning() {
        assert!(matches!(
            level("/Users/me/Library/Caches/com.example"),
            Protection::Caution(_)
        ));
        assert!(matches!(level("/Users/me/.config"), Protection::Caution(_)));
    }

    #[test]
    fn ordinary_items_are_allowed() {
        for path in [
            "/Users/me/Downloads/old.zip",
            "/Users/me/Movies/trip",
            "/Applications/Old.app",
            "/usr/local/lib/thing",
            "/Volumes/Backup/2019",
        ] {
            assert_eq!(level(path), Protection::Allowed, "{path}");
        }
    }
}
