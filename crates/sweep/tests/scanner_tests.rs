//! Tests for the scanner. Each test builds a small folder inside a fresh
//! temporary directory (deleted automatically afterwards) and scans it.

use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::AtomicBool;
use sweep::scan::scanner::{Progress, ScanError, ScanOptions, ScannedEntry, scan};
use sweep::scan::tree::{NodeId, NodeKind, Tree};

fn scan_tree(path: &Path) -> Tree {
    let progress = Progress::default();
    let cancel = AtomicBool::new(false);
    let scanned = scan(path, &ScanOptions::default(), &progress, &cancel).expect("scan failed");
    Tree::from_scan(path.to_path_buf(), scanned)
}

fn find(tree: &Tree, name: &str) -> NodeId {
    (0..tree.nodes.len() as NodeId)
        .find(|&id| tree.contains(id) && tree.name(id) == name)
        .unwrap_or_else(|| panic!("{name} not found"))
}

fn write_file(path: &Path, bytes: usize) {
    let mut file = fs::File::create(path).unwrap();
    file.write_all(&vec![b'x'; bytes]).unwrap();
}

/// What the operating system says a path uses on disk.
#[cfg(unix)]
fn allocated(path: &Path) -> u64 {
    use std::os::unix::fs::MetadataExt;
    fs::symlink_metadata(path).unwrap().blocks() * 512
}

#[test]
fn file_sizes_are_space_used_on_disk() {
    let dir = tempfile::tempdir().unwrap();
    let small = dir.path().join("one-byte.txt");
    write_file(&small, 1);
    let tree = scan_tree(dir.path());

    let node = tree.node(find(&tree, "one-byte.txt"));
    assert_eq!(node.size, allocated(&small));
    // A 1-byte file still occupies a whole disk block.
    assert!(
        node.size >= 512,
        "expected at least one block, got {}",
        node.size
    );
}

#[test]
fn sparse_files_count_only_what_is_stored() {
    let dir = tempfile::tempdir().unwrap();
    let sparse = dir.path().join("sparse.bin");
    // 100 MB long, but nothing written, so (almost) no disk space is used.
    fs::File::create(&sparse)
        .unwrap()
        .set_len(100 * 1024 * 1024)
        .unwrap();
    let tree = scan_tree(dir.path());

    let size = tree.node(find(&tree, "sparse.bin")).size;
    assert_eq!(size, allocated(&sparse));
    assert!(size < 1024 * 1024, "sparse file counted as {size} bytes");
}

#[test]
fn folder_totals_and_file_counts_add_up() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("a/b")).unwrap();
    write_file(&dir.path().join("top.txt"), 10_000);
    write_file(&dir.path().join("a/mid.txt"), 20_000);
    write_file(&dir.path().join("a/b/deep.txt"), 30_000);
    let tree = scan_tree(dir.path());

    let root = tree.node(Tree::ROOT);
    assert_eq!(root.file_count, 3);
    let a = tree.node(find(&tree, "a"));
    assert_eq!(a.file_count, 2);
    let expected_a = allocated(&dir.path().join("a"))
        + allocated(&dir.path().join("a/b"))
        + allocated(&dir.path().join("a/mid.txt"))
        + allocated(&dir.path().join("a/b/deep.txt"));
    assert_eq!(a.size, expected_a);
}

#[test]
fn hard_links_are_counted_once() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("first")).unwrap();
    fs::create_dir(dir.path().join("second")).unwrap();
    let original = dir.path().join("first/data.bin");
    write_file(&original, 200_000);
    fs::hard_link(&original, dir.path().join("second/link.bin")).unwrap();
    let tree = scan_tree(dir.path());

    let file_size = allocated(&original);
    let a = tree.node(find(&tree, "data.bin"));
    let b = tree.node(find(&tree, "link.bin"));
    // Exactly one of the two carries the size; the other is marked as a duplicate.
    assert_eq!(a.size + b.size, file_size);
    assert!(a.flags.hard_link_duplicate != b.flags.hard_link_duplicate);
    assert!(tree.node(Tree::ROOT).size < 2 * file_size);
}

#[cfg(unix)]
#[test]
fn symlinks_are_not_followed() {
    let outside = tempfile::tempdir().unwrap();
    let big = outside.path().join("big.bin");
    write_file(&big, 1_000_000);
    fs::create_dir(outside.path().join("folder")).unwrap();
    write_file(&outside.path().join("folder/inner.bin"), 1_000_000);

    let dir = tempfile::tempdir().unwrap();
    std::os::unix::fs::symlink(&big, dir.path().join("link-to-file")).unwrap();
    std::os::unix::fs::symlink(
        outside.path().join("folder"),
        dir.path().join("link-to-folder"),
    )
    .unwrap();
    let tree = scan_tree(dir.path());

    let file_link = tree.node(find(&tree, "link-to-file"));
    let folder_link = tree.node(find(&tree, "link-to-folder"));
    assert_eq!(file_link.kind, NodeKind::Symlink);
    assert_eq!(folder_link.kind, NodeKind::Symlink);
    assert!(folder_link.children.is_empty(), "followed a folder symlink");
    assert!(
        tree.node(Tree::ROOT).size < 100_000,
        "symlink targets were counted"
    );
}

#[cfg(unix)]
#[test]
fn unreadable_folders_are_skipped_and_reported() {
    use std::os::unix::fs::PermissionsExt;
    if is_root() {
        return; // the superuser can read everything, so there is nothing to test
    }
    let dir = tempfile::tempdir().unwrap();
    let locked = dir.path().join("locked");
    fs::create_dir(&locked).unwrap();
    write_file(&locked.join("secret.bin"), 50_000);
    write_file(&dir.path().join("visible.txt"), 1_000);
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();

    let progress = Progress::default();
    let cancel = AtomicBool::new(false);
    let scanned = scan(dir.path(), &ScanOptions::default(), &progress, &cancel);
    // Unlock again first, so the temporary folder can be cleaned up even if an assert fails.
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();

    let tree = Tree::from_scan(dir.path().to_path_buf(), scanned.unwrap());
    let locked_id = find(&tree, "locked");
    assert!(tree.node(locked_id).flags.unreadable);
    // Your own folder, closed by its own permissions: no setting would open it.
    assert_eq!(tree.node(locked_id).flags.lock, None);
    assert_eq!(tree.unreadable(), vec![locked_id]);
    assert_eq!(
        progress.errors.load(std::sync::atomic::Ordering::Relaxed),
        1
    );
    assert_eq!(tree.node(Tree::ROOT).file_count, 1); // only visible.txt
}

#[cfg(unix)]
fn is_root() -> bool {
    let output = Command::new("id").arg("-u").output().unwrap();
    String::from_utf8_lossy(&output.stdout).trim() == "0"
}

/// Builds a folder with known contents and checks that our total matches `du`.
#[cfg(unix)]
#[test]
fn total_matches_du() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join("photos/2024")).unwrap();
    fs::create_dir_all(root.join("code/src")).unwrap();
    fs::create_dir_all(root.join("empty")).unwrap();
    for (name, bytes) in [
        ("photos/a.jpg", 1_500_000),
        ("photos/2024/b.jpg", 2_345_678),
        ("photos/2024/c.png", 777),
        ("code/src/main.rs", 4_096),
        ("code/src/lib.rs", 4_097),
        ("code/README.md", 12),
        ("notes.txt", 0),
        ("video.mov", 10_000_000),
    ] {
        write_file(&root.join(name), bytes);
    }
    fs::hard_link(root.join("video.mov"), root.join("photos/video-link.mov")).unwrap();
    std::os::unix::fs::symlink(root.join("video.mov"), root.join("code/video-symlink")).unwrap();

    let tree = scan_tree(root);
    let ours_bytes = tree.node(Tree::ROOT).size;

    // `du -sk` prints kilobytes used, counting hard links once and not following symlinks.
    let output = Command::new("du").arg("-sk").arg(root).output().unwrap();
    let du_kb: u64 = String::from_utf8_lossy(&output.stdout)
        .split_whitespace()
        .next()
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(
        ours_bytes.div_ceil(1024),
        du_kb,
        "ours: {ours_bytes} bytes, du: {du_kb} KB"
    );
    assert_eq!(tree.node(Tree::ROOT).file_count, 10); // 8 files + hard link + symlink
}

#[test]
fn cancelling_stops_the_scan() {
    let dir = tempfile::tempdir().unwrap();
    write_file(&dir.path().join("file.txt"), 10);
    let progress = Progress::default();
    let cancel = AtomicBool::new(true);
    let result = scan(dir.path(), &ScanOptions::default(), &progress, &cancel);
    assert!(matches!(result, Err(ScanError::Cancelled)));
}

#[test]
fn scanning_a_file_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("file.txt");
    write_file(&file, 10);
    let progress = Progress::default();
    let cancel = AtomicBool::new(false);
    let result = scan(&file, &ScanOptions::default(), &progress, &cancel);
    assert!(matches!(result, Err(ScanError::NotAFolder(_))));
}

/// Ejects the test's disk however the test ends.
#[cfg(target_os = "macos")]
struct Eject<'a>(&'a Path);

#[cfg(target_os = "macos")]
impl Drop for Eject<'_> {
    fn drop(&mut self) {
        let _ = Command::new("hdiutil")
            .args(["detach", "-quiet", "-force"])
            .arg(self.0)
            .status();
    }
}

/// Mounts a tiny disk image inside the scanned folder: a real second volume.
#[cfg(target_os = "macos")]
#[test]
fn other_volumes_are_not_entered() {
    use sweep::system::removal::{Removal, remove_path};
    let dir = tempfile::tempdir().unwrap();
    let image = dir.path().join("disk.dmg");
    let mount_point = dir.path().join("scan-me/mounted");
    fs::create_dir_all(&mount_point).unwrap();
    write_file(&dir.path().join("scan-me/local.bin"), 10_000);

    let created = Command::new("hdiutil")
        .args([
            "create",
            "-quiet",
            "-size",
            "2m",
            "-fs",
            "HFS+",
            "-volname",
            "DiskSweepTest",
        ])
        .arg(&image)
        .status()
        .unwrap();
    assert!(created.success());
    let attached = Command::new("hdiutil")
        .args(["attach", "-quiet", "-nobrowse", "-mountpoint"])
        .arg(&mount_point)
        .arg(&image)
        .status()
        .unwrap();
    assert!(attached.success());
    write_file(&mount_point.join("on-other-volume.bin"), 500_000);

    let _eject = Eject(&mount_point);

    // Deleting the folder for good must leave the disk mounted in it alone, both when
    // the check sees the disk and when it is mounted after the check.
    let folder = dir.path().join("scan-me");
    assert!(matches!(
        sweep::system::protection::check_here(&folder),
        sweep::system::protection::Protection::Blocked(_)
    ));
    let tree = scan_tree(&folder);
    let nested = dir.path().join("scan-me/mounted").canonicalize().unwrap();
    remove_path(nested.parent().unwrap(), Removal::Delete).unwrap_err();
    assert!(mount_point.join("on-other-volume.bin").exists());

    let mounted = tree.node(find(&tree, "mounted"));
    assert!(mounted.flags.other_volume);
    assert!(mounted.children.is_empty());
    assert_eq!(mounted.size, 0);
    assert_eq!(tree.node(Tree::ROOT).file_count, 1);
}

/// Moves items this test created to the real Trash, so it is skipped by default.
/// Run it with: cargo test -- --ignored
#[test]
#[ignore]
fn trashing_moves_the_file_and_updates_totals() {
    use sweep::system::removal::{Removal, remove_node, remove_path};
    let dir = tempfile::tempdir().unwrap();
    let doomed = dir.path().join("disksweep-test-file-to-trash.bin");
    write_file(&doomed, 300_000);
    write_file(&dir.path().join("keep.txt"), 10);
    let mut tree = scan_tree(dir.path());
    let before = tree.node(Tree::ROOT).size;
    let id = find(&tree, "disksweep-test-file-to-trash.bin");
    let freed = tree.node(id).size;

    // The scanned folder itself is refused.
    assert!(remove_node(&mut tree, Tree::ROOT, Removal::Trash).is_err());

    remove_node(&mut tree, id, Removal::Trash).unwrap();
    assert!(!doomed.exists(), "file is still there");
    assert!(!tree.contains(id));
    assert_eq!(tree.node(Tree::ROOT).size, before - freed);
    assert_eq!(tree.node(Tree::ROOT).file_count, 1);
    // Trashing it again fails cleanly.
    assert!(remove_node(&mut tree, id, Removal::Trash).is_err());

    // A folder goes with what is inside, and a link goes itself, not what it points to.
    let folder = dir.path().join("disksweep-test-folder é “to” trash");
    fs::create_dir(&folder).unwrap();
    write_file(&folder.join("inside.txt"), 10);
    let link = dir.path().join("disksweep-test-link-to-trash");
    std::os::unix::fs::symlink(&folder, &link).unwrap();
    remove_path(&link, Removal::Trash).unwrap();
    assert!(link.symlink_metadata().is_err());
    assert!(folder.join("inside.txt").exists());
    remove_path(&folder, Removal::Trash).unwrap();
    assert!(!folder.exists());
    // What is not there says so.
    let gone = remove_path(&folder, Removal::Trash).unwrap_err();
    assert!(gone.trash_failed && gone.message.contains("to the Trash: "));
}

/// A scan that can't start says what is wrong and what to do about it.
#[test]
fn a_scan_that_cannot_start_says_how_to_go_on() {
    let missing = ScanError::CannotRead(
        "/Volumes/Backup".into(),
        std::io::Error::from(std::io::ErrorKind::NotFound),
    )
    .to_string();
    assert!(
        missing.contains("/Volumes/Backup is no longer there"),
        "{missing}"
    );
    assert!(missing.contains("choose another folder"), "{missing}");
    // The system's own wording ("os error 2") stays out of it.
    assert!(!missing.contains("os error"), "{missing}");
    let file = ScanError::NotAFolder("/tmp/notes.txt".into()).to_string();
    assert!(file.contains("Choose the folder it is in"), "{file}");
}

fn scan_both_ways(path: &Path) -> [ScannedEntry; 2] {
    scan_both_ways_counting(path).map(|(entry, _)| entry)
}

/// Scans the fast way, then one file at a time. Gives the number of errors too.
fn scan_both_ways_counting(path: &Path) -> [(ScannedEntry, u64); 2] {
    [false, true].map(|one_by_one| {
        let options = ScanOptions {
            one_by_one,
            ..ScanOptions::default()
        };
        let (progress, cancel) = (Progress::default(), AtomicBool::new(false));
        let found = scan(path, &options, &progress, &cancel).expect("scan failed");
        (found, progress.errors.into_inner())
    })
}

/// Everything known about each entry, one line each, in the same order for equal folders.
fn describe(entry: &ScannedEntry, inside: &str, lines: &mut Vec<String>) {
    let path = format!("{inside}/{}", entry.name.to_string_lossy());
    lines.push(format!(
        "{path} {:?} {} bytes, {} files, changed {}, {:?}",
        entry.kind, entry.size, entry.file_count, entry.modified, entry.flags
    ));
    for child in &entry.children {
        describe(child, &path, lines);
    }
    if inside.is_empty() {
        lines.sort();
    }
}

fn assert_same(ways: &[ScannedEntry; 2]) -> usize {
    let [fast, slow] = ways.each_ref().map(|entry| {
        let mut lines = Vec::new();
        describe(entry, "", &mut lines);
        lines
    });
    assert_eq!(fast, slow);
    fast.len()
}

/// Reading many files at once (macOS) finds the same as asking about each.
#[cfg(unix)]
#[test]
fn both_ways_of_listing_find_the_same() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join("a/b c/ünï “cödé” 🐹")).unwrap();
    fs::create_dir(root.join("empty")).unwrap();
    write_file(&root.join("a/b c/ünï “cödé” 🐹/日本.txt"), 70_000);
    write_file(&root.join("nothing"), 0);
    write_file(&root.join("a/new\nline"), 5_000);
    write_file(&root.join("a/linked"), 200_000);
    // In the same folder, so that whichever comes first, only one of the two counts.
    fs::hard_link(root.join("a/linked"), root.join("a/linked again")).unwrap();
    std::os::unix::fs::symlink("/usr", root.join("to a folder")).unwrap();
    std::os::unix::fs::symlink("nowhere", root.join("to nothing")).unwrap();
    let sparse = fs::File::create(root.join("sparse")).unwrap();
    sparse.set_len(50_000_000).unwrap();
    let old = fs::File::create(root.join("old")).unwrap();
    let long_ago = std::time::UNIX_EPOCH + std::time::Duration::from_secs(86_400);
    old.set_modified(long_ago).unwrap();
    let _socket = std::os::unix::net::UnixListener::bind(root.join("socket")).unwrap();

    let ways = scan_both_ways(root);
    let expected = 1 + 4 + 10; // the folder itself, the folders and the rest
    assert_eq!(assert_same(&ways), expected);
    assert_eq!(ways[0].file_count, 10);
}

/// Folders that are closed in different ways are reported the same both ways.
#[cfg(unix)]
#[test]
fn both_ways_of_listing_report_closed_folders_the_same() {
    use std::os::unix::fs::PermissionsExt;
    if is_root() {
        return; // the superuser can read everything, so there is nothing to test
    }
    let dir = tempfile::tempdir().unwrap();
    // Closed; names can be read but nothing about them; the other way around.
    let closed = [
        ("closed", 0o000),
        ("names only", 0o444),
        ("no names", 0o111),
    ];
    let set = |name: &str, mode| {
        fs::set_permissions(dir.path().join(name), fs::Permissions::from_mode(mode)).unwrap();
    };
    for (name, mode) in closed {
        fs::create_dir(dir.path().join(name)).unwrap();
        write_file(&dir.path().join(name).join("one"), 1_000);
        write_file(&dir.path().join(name).join("two"), 1_000);
        set(name, mode);
    }
    let ways = scan_both_ways_counting(dir.path());
    // Open them again first, so the folder can be cleaned up even if an assert fails.
    for (name, _) in closed {
        set(name, 0o755);
    }
    let [(fast, fast_errors), (slow, slow_errors)] = ways;
    assert_same(&[fast, slow]);
    // One for each folder that didn't open, and one for each of the two names.
    assert_eq!((fast_errors, slow_errors), (4, 4));
}

/// What one scan says about an entry. Folder totals are left out: they change with
/// anything inside.
#[cfg(target_os = "macos")]
#[derive(Clone, Copy, Debug)]
struct Facts {
    kind: NodeKind,
    size: u64,
    modified: u64,
    /// Unreadable, on another volume.
    closed: (bool, bool),
    hard_link_duplicate: bool,
}

#[cfg(target_os = "macos")]
impl Facts {
    /// Of a hard-linked file any one link can carry the size: whichever is found first.
    fn same(&self, other: &Facts) -> bool {
        let one_is_duplicate = self.hard_link_duplicate || other.hard_link_duplicate;
        self.kind == other.kind
            && self.modified == other.modified
            && self.closed == other.closed
            && (one_is_duplicate || self.size == other.size)
    }
}

#[cfg(target_os = "macos")]
fn collect_facts(
    entry: &ScannedEntry,
    path: &Path,
    all: &mut std::collections::HashMap<std::path::PathBuf, Facts>,
) {
    let facts = Facts {
        kind: entry.kind,
        size: if entry.kind == NodeKind::Dir {
            0
        } else {
            entry.size
        },
        modified: entry.modified,
        closed: (entry.flags.unreadable, entry.flags.other_volume),
        hard_link_duplicate: entry.flags.hard_link_duplicate,
    };
    assert!(
        all.insert(path.to_path_buf(), facts).is_none(),
        "found twice: {}",
        path.display()
    );
    for child in &entry.children {
        collect_facts(child, &path.join(&child.name), all);
    }
}

/// Where macOS keeps the files it downloads for itself.
#[cfg(target_os = "macos")]
const ASSETS: &str = "/System/Library/AssetsV2";

/// Scans the whole startup disk both ways. Reads the real machine and takes minutes, so it
/// is skipped by default. Run it from a terminal with Full Disk Access (macOS may ask
/// about private folders otherwise), and only this one, as others use the real Trash:
///
///     cargo test --release -p cleaning-kits-sweep --test scanner_tests -- --ignored --nocapture whole_disk
#[cfg(target_os = "macos")]
#[test]
#[ignore]
fn whole_disk_is_the_same_both_ways() {
    // Files change meanwhile. So scan fast, slow and fast again: what the fast scans agree
    // on, but the slow one does not, is a real difference.
    let [before, slow, after] = [false, true, false].map(|one_by_one| {
        let options = ScanOptions {
            one_by_one,
            ..ScanOptions::default()
        };
        let (progress, cancel) = (Progress::default(), AtomicBool::new(false));
        let found = scan(Path::new("/"), &options, &progress, &cancel).expect("scan failed");
        let mut all = std::collections::HashMap::new();
        collect_facts(&found, Path::new("/"), &mut all);
        println!(
            "one by one: {one_by_one}, {} entries, {} bytes, {} errors",
            all.len(),
            found.size,
            progress.errors.into_inner()
        );
        all
    });

    let mut differences = Vec::new();
    for (path, facts) in &before {
        let Some(again) = after.get(path) else {
            continue;
        };
        let slow = slow.get(path);
        // macOS lays small disk images over some folders of its own, and reading many
        // entries at once gives the date of the folder underneath. See `system::bulk`.
        let only_date = slow.is_some_and(|slow| {
            let modified = facts.modified;
            Facts { modified, ..*slow }.same(facts)
        });
        if only_date && facts.kind == NodeKind::Dir && path.starts_with(ASSETS) {
            continue;
        }
        if facts.same(again) && slow.is_none_or(|slow| !slow.same(facts)) {
            differences.push(format!(
                "{}: {facts:?}, one by one: {slow:?}",
                path.display()
            ));
        }
    }
    for path in slow.keys() {
        // Something that came and went during the slow scan is not there any more.
        let missed = !before.contains_key(path) && !after.contains_key(path);
        if missed && path.symlink_metadata().is_ok() {
            differences.push(format!("{}: only found one by one", path.display()));
        }
    }
    assert!(differences.is_empty(), "{}", differences.join("\n"));

    let inside = |top: &str| {
        let is_inside = |path: &&std::path::PathBuf| path.parent() == Some(Path::new(top));
        before.keys().filter(is_inside).count()
    };
    assert!(inside("/Users") > 0 && inside("/Applications") > 0);
    // The same files again, and what is not a disk at all.
    for closed in ["/System/Volumes/Data", "/dev"] {
        assert!(before[Path::new(closed)].closed.1, "{closed} was entered");
        assert_eq!(inside(closed), 0, "{closed} was entered");
    }
}
