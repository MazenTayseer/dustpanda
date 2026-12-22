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

/// Folders in the home folder's Library that the account itself depends on, or that hold
/// synced files (iCloud, cloud drives): blocked themselves, their contents fine.
const LIBRARY_FOLDERS: &[&str] = &[
    "Application Support",
    "Caches",
    "Containers",
    "Group Containers",
    "Preferences",
    "Keychains",
    "Mobile Documents",
    "CloudStorage",
    "Mail",
    "Messages",
];

/// Hidden folders in the home folder that hold keys: blocked with everything inside.
const KEY_FOLDERS: &[&str] = &[".ssh", ".gnupg"];

/// Decides whether `path` may be moved to the Trash.
/// `home` is the user's home folder and `mounts` the mount points of every disk.
pub fn check(path: &Path, home: Option<&Path>, mounts: &[PathBuf]) -> Protection {
    let blocked = |why: &str| Protection::Blocked(why.to_string());

    if path.parent().is_none() || mounts.iter().any(|m| m == path) {
        return blocked("This is a whole disk.");
    }
    if mounts.iter().any(|m| m.starts_with(path)) {
        return blocked("Another disk is mounted inside it. Eject that disk first.");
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
        if path.parent() == Some(home.join("Library").as_path())
            && let Some(name) = path.file_name().and_then(|n| n.to_str())
            && LIBRARY_FOLDERS.contains(&name)
        {
            return blocked(
                "Your account depends on this folder. You can remove what is inside it.",
            );
        }
        if KEY_FOLDERS.iter().any(|k| path.starts_with(home.join(k))) {
            return blocked("This holds your keys.");
        }
    }
    #[cfg(unix)]
    if path.parent() == Some(Path::new("/Users")) {
        return blocked("This is a home folder.");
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

/// This computer's home folder and disks, read once and used for many checks: listing
/// the disks is slow, so a batch of items shares one `Context`.
#[derive(Clone, Debug, Default)]
pub struct Context {
    pub home: Option<PathBuf>,
    pub mounts: Vec<PathBuf>,
}

impl Context {
    /// Reads this computer's home folder (as it really is) and the disks' mount points.
    pub fn here() -> Self {
        let home = std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(PathBuf::from)
            .map(|h| std::fs::canonicalize(&h).unwrap_or(h));
        let mounts = crate::system::volumes::mount_points();
        Context { home, mounts }
    }
}

/// `check` with this computer's home folder and disks (see `check_with`). Reads the
/// disks every time: for many items, make one `Context` and use `check_with`.
pub fn check_here(path: &Path) -> Protection {
    check_with(path, &Context::here())
}

/// `check` with `context`'s home folder and disks. The path is checked as written and
/// as it really is (its folder's symlinks and `..` resolved), and the stricter answer
/// wins, so `~/Projects/../Downloads` is as protected as `~/Downloads`.
pub fn check_with(path: &Path, context: &Context) -> Protection {
    let home = context.home.as_deref();
    let mounts = &context.mounts;
    let written = check(path, home, mounts);
    let real = path
        .parent()
        .and_then(|p| std::fs::canonicalize(p).ok())
        .zip(path.file_name())
        .map(|(folder, name)| folder.join(name));
    match real {
        Some(real) if real != path => stricter(written, check(&real, home, mounts)),
        _ => written,
    }
}

/// Of two answers, the one that protects more.
fn stricter(a: Protection, b: Protection) -> Protection {
    let rank = |p: &Protection| match p {
        Protection::Allowed => 0,
        Protection::Caution(_) => 1,
        Protection::Blocked(_) => 2,
    };
    if rank(&b) > rank(&a) { b } else { a }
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
        // Inside the folders the account depends on: a warning, not a block.
        assert!(matches!(
            level("/Users/me/Library/Application Support/com.old.app"),
            Protection::Caution(_)
        ));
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

    /// Deleting a folder would erase a disk mounted in it, which the scan never entered.
    #[test]
    fn a_folder_holding_a_mounted_disk_is_blocked() {
        let mounts = [PathBuf::from("/x/project/mnt")];
        let check = |p: &str| check(Path::new(p), None, &mounts);
        assert!(matches!(check("/x/project"), Protection::Blocked(_)));
        assert_eq!(check("/x/project/src"), Protection::Allowed);
        assert_eq!(check("/x/proj"), Protection::Allowed);
        assert_eq!(check("/x/project/mnt/old"), Protection::Allowed);
    }

    /// Every listed place stays blocked: a table, so dropping an entry fails a test.
    #[test]
    fn every_listed_place_is_blocked() {
        let mut paths: Vec<String> = BLOCKED_EXACT.iter().map(|p| p.to_string()).collect();
        for tree in BLOCKED_TREES {
            paths.push(tree.to_string());
            paths.push(format!("{tree}/inside/deeper"));
        }
        for folder in HOME_FOLDERS {
            paths.push(format!("/Users/me/{folder}"));
        }
        paths.extend(["/usr/localx", "/private/etc/hosts", "/usr/local"].map(String::from));
        for path in &paths {
            assert!(
                matches!(level(path), Protection::Blocked(_)),
                "{path} should be blocked"
            );
        }
    }

    #[test]
    fn without_a_home_folder_the_system_is_still_blocked() {
        let check = |p: &str| check(Path::new(p), None, &[]);
        assert!(matches!(check("/"), Protection::Blocked(_)));
        assert!(matches!(check("/System/Library"), Protection::Blocked(_)));
        assert_eq!(check("/Users/me/Downloads/old.zip"), Protection::Allowed);
    }

    /// A path that reaches a protected place through `..` or a symlink is protected too.
    #[test]
    fn a_path_is_checked_as_it_really_is() {
        let dir = tempfile::tempdir().unwrap();
        let real = std::fs::canonicalize(dir.path()).unwrap();
        std::fs::create_dir(real.join("projects")).unwrap();
        std::os::unix::fs::symlink("/System", real.join("sys")).unwrap();
        assert!(matches!(
            check_here(&real.join("sys/Library")),
            Protection::Blocked(_)
        ));
        assert!(matches!(
            check_here(&real.join("projects/../sys/Library")),
            Protection::Blocked(_)
        ));
        assert_eq!(
            check_here(&real.join("projects/old.zip")),
            Protection::Allowed
        );
    }

    /// One context serves many checks with the same answers as reading it each time.
    #[test]
    fn a_shared_context_answers_like_check_here() {
        let context = Context::here();
        let dir = tempfile::tempdir().unwrap();
        for path in [
            Path::new("/"),
            Path::new("/System/Library"),
            Path::new("/Applications/Old.app"),
            dir.path(),
            &dir.path().join("old.zip"),
        ] {
            assert_eq!(
                check_with(path, &context),
                check_here(path),
                "{}",
                path.display()
            );
        }
        // A disk named in the context is blocked, whatever is mounted here.
        let context = Context {
            home: Some(PathBuf::from("/Users/me")),
            mounts: vec![PathBuf::from("/Volumes/Backup")],
        };
        assert!(matches!(
            check_with(Path::new("/Volumes/Backup"), &context),
            Protection::Blocked(_)
        ));
        assert!(matches!(
            check_with(Path::new("/Users/me/Downloads"), &context),
            Protection::Blocked(_)
        ));
    }
}
