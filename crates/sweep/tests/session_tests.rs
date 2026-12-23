//! The scan session: scans run in the background and the UI polls for the result.

use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};
use sweep::scan::session::Session;
use sweep::scan::tree::Tree;

fn write(path: &Path, bytes: usize) {
    fs::write(path, vec![7u8; bytes]).unwrap();
}

/// Polls until the running scan is done (like the UI does every frame).
fn wait(session: &mut Session) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while session.is_scanning() {
        session.poll();
        assert!(Instant::now() < deadline, "scan did not finish");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_new_scan_runs_in_the_background_and_its_result_is_kept() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("photos")).unwrap();
    write(&dir.path().join("photos/a.jpg"), 50_000);
    write(&dir.path().join("notes.txt"), 10);

    let mut session = Session::default();
    session.start_scan(dir.path().to_path_buf()).unwrap();
    assert!(session.is_scanning());
    assert!(session.status().unwrap().is_new_scan);
    wait(&mut session);

    let tree = session.tree().expect("the result is kept");
    assert_eq!(tree.node(Tree::ROOT).file_count, 2);
    assert_eq!(session.scan_count(), 1);
    assert!(session.last_duration().is_some());
    assert!(session.error().is_none());
}

#[test]
fn only_one_scan_runs_at_a_time() {
    let dir = tempfile::tempdir().unwrap();
    let mut session = Session::default();
    session.start_scan(dir.path().to_path_buf()).unwrap();
    assert!(session.start_scan(dir.path().to_path_buf()).is_err());
    wait(&mut session);
}

#[test]
fn scanning_a_missing_folder_reports_an_error() {
    let mut session = Session::default();
    session
        .start_scan("/this/folder/does/not/exist".into())
        .unwrap();
    wait(&mut session);
    assert!(session.tree().is_none());
    assert!(session.error().is_some());
}

#[test]
fn rescanning_a_folder_updates_it_in_place() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("downloads")).unwrap();
    write(&dir.path().join("downloads/one.zip"), 20_000);

    let mut session = Session::default();
    session.start_scan(dir.path().to_path_buf()).unwrap();
    wait(&mut session);
    let downloads = session.tree().unwrap().node(Tree::ROOT).children[0];
    let version = session.version();

    write(&dir.path().join("downloads/two.zip"), 20_000);
    session.rescan(downloads).unwrap();
    assert!(!session.status().unwrap().is_new_scan);
    wait(&mut session);

    let tree = session.tree().unwrap();
    assert_eq!(tree.node(downloads).file_count, 2, "same id, new contents");
    assert_eq!(tree.node(Tree::ROOT).file_count, 2);
    assert!(session.version() > version);
    assert_eq!(session.scan_count(), 1, "a rescan is not a new scan");
}

#[test]
fn the_summary_counts_files_and_folders() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("a/b")).unwrap();
    write(&dir.path().join("a/b/c.txt"), 100);
    write(&dir.path().join("a/d.txt"), 100);

    let mut session = Session::default();
    session.start_scan(dir.path().to_path_buf()).unwrap();
    wait(&mut session);

    let summary = session.summary().unwrap();
    assert_eq!(summary.file_count, 2);
    assert_eq!(summary.dir_count, 3, "the root, a and a/b");
    assert_eq!(summary.unreadable_count, 0);
    assert_eq!(summary.root_path, dir.path());
}

#[test]
fn cancelling_stops_at_once_and_keeps_the_previous_result() {
    let dir = tempfile::tempdir().unwrap();
    write(&dir.path().join("a.txt"), 10);
    let mut session = Session::default();
    session.start_scan(dir.path().to_path_buf()).unwrap();
    wait(&mut session);
    assert_eq!(session.scan_count(), 1);

    // Cancel right after starting: the scan may well finish on its own before it
    // sees the request, and its result must still be thrown away.
    session.start_scan(dir.path().to_path_buf()).unwrap();
    session.cancel();
    assert!(
        !session.is_scanning(),
        "cancelling takes effect straight away"
    );
    std::thread::sleep(Duration::from_millis(50));
    assert!(!session.poll());
    assert_eq!(session.scan_count(), 1);
    assert!(session.tree().is_some());
    assert!(session.error().is_none());

    // A new scan can start right after.
    session.start_scan(dir.path().to_path_buf()).unwrap();
    wait(&mut session);
    assert_eq!(session.scan_count(), 2);
}

#[test]
fn a_probe_adds_entries_that_are_not_files_and_they_can_be_forgotten() {
    use sweep::scan::scanner::ScannedEntry;
    use sweep::scan::tree::NodeKind;
    use sweep::system::removal::Removal;

    let dir = tempfile::tempdir().unwrap();
    write(&dir.path().join("a.txt"), 100);
    let mut session = Session::default();
    session
        .start_scan_with_probe(dir.path().to_path_buf(), Vec::new(), |_cancel| {
            vec![(
                "tool/docker/images".into(),
                ScannedEntry {
                    name: "images".into(),
                    kind: NodeKind::Other,
                    size: 500_000,
                    file_count: 0,
                    modified: 42,
                    flags: Default::default(),
                    children: Vec::new(),
                },
            )]
        })
        .unwrap();
    wait(&mut session);
    let tree = session.tree().unwrap();
    let id = tree
        .find(Path::new("tool/docker/images"))
        .expect("attached");
    assert_eq!(tree.node(id).size, 500_000);
    // Its size is not part of the scanned folder.
    assert!(tree.node(Tree::ROOT).size < 500_000);

    // Such an entry is never moved to the Trash or deleted: it has no place on disk.
    assert!(session.remove(id, Removal::Trash).is_err());
    assert!(session.remove(id, Removal::Delete).is_err());

    let version = session.version();
    session.forget(id);
    assert!(session.version() > version);
    assert!(!session.tree().unwrap().contains(id));
}

/// Removal runs on another thread; only what is gone from the disk leaves the scan, and
/// an item inside another one is counted once.
#[test]
fn removal_runs_in_the_background_and_trusts_the_disk() {
    use sweep::system::removal::Removal;
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("build/inner")).unwrap();
    write(&dir.path().join("build/inner/a.o"), 4_000);
    write(&dir.path().join("build/b.o"), 1_000);
    write(&dir.path().join("keep.txt"), 10);

    let mut session = Session::default();
    session.start_scan(dir.path().to_path_buf()).unwrap();
    wait(&mut session);
    let tree = session.tree().unwrap();
    let root = tree.path(Tree::ROOT);
    let build = tree.find(&root.join("build")).unwrap();
    let inner = tree.find(&root.join("build/inner")).unwrap();
    let (build_size, root_size) = (tree.node(build).size, tree.node(Tree::ROOT).size);

    session
        .start_removal(&[inner, build, Tree::ROOT], Removal::Delete)
        .unwrap();
    assert!(session.is_removing());
    // No new scan, and no second removal, while this one runs.
    assert!(session.start_scan(root.clone()).is_err());
    assert!(session.start_removal(&[build], Removal::Delete).is_err());
    let deadline = Instant::now() + Duration::from_secs(20);
    let removed = loop {
        if let Some(removed) = session.poll_removal() {
            break removed;
        }
        assert!(session.removal_status().is_some());
        assert!(Instant::now() < deadline, "removal did not finish");
        std::thread::sleep(Duration::from_millis(5));
    };
    assert!(!session.is_removing());
    assert!(!root.join("build").exists() && root.join("keep.txt").exists());
    assert_eq!(removed.freed, build_size);
    assert_eq!(removed.gone.len(), 2);
    // The scanned folder itself is refused before anything is touched.
    assert_eq!(removed.failures.len(), 1, "{:?}", removed.failures);
    let tree = session.tree().unwrap();
    assert!(!tree.contains(build) && !tree.contains(inner));
    assert_eq!(tree.node(Tree::ROOT).size, root_size - build_size);
}

/// A folder whose delete stops halfway shows what is left of it, not its old size, also
/// when it holds another item of the same removal.
#[cfg(unix)]
#[test]
fn a_folder_deleted_halfway_shows_what_is_left() {
    use std::os::unix::fs::PermissionsExt;
    use sweep::system::removal::Removal;
    let dir = tempfile::tempdir().unwrap();
    // Nothing can leave `locked`, but what is in `locked/inner` can go.
    let locked = dir.path().join("build/locked");
    fs::create_dir_all(locked.join("inner")).unwrap();
    write(&locked.join("inner/big.o"), 400_000);
    write(&dir.path().join("keep.txt"), 10);

    let mut session = Session::default();
    session.start_scan(dir.path().to_path_buf()).unwrap();
    wait(&mut session);
    let tree = session.tree().unwrap();
    let root = tree.path(Tree::ROOT);
    let build = tree.find(&root.join("build")).unwrap();
    let inner = tree.find(&root.join("build/locked/inner")).unwrap();
    let (build_size, root_size) = (tree.node(build).size, tree.node(Tree::ROOT).size);
    let version = session.version();

    fs::set_permissions(&locked, fs::Permissions::from_mode(0o555)).unwrap();
    session
        .start_removal(&[build, inner], Removal::Delete)
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(20);
    let removed = loop {
        if let Some(removed) = session.poll_removal() {
            break removed;
        }
        assert!(Instant::now() < deadline, "removal did not finish");
        std::thread::sleep(Duration::from_millis(5));
    };
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();

    assert!(removed.gone.is_empty());
    assert_eq!(removed.failures.len(), 2, "{:?}", removed.failures);
    assert!(!root.join("build/locked/inner/big.o").exists());
    let tree = session.tree().unwrap();
    assert!(tree.contains(build), "it keeps its id");
    let freed = build_size - tree.node(build).size;
    assert!(freed >= 400_000, "still shows the old size");
    assert_eq!(tree.node(build).file_count, 0);
    assert_eq!(tree.node(Tree::ROOT).size, root_size - freed);
    assert_eq!(session.summary().unwrap().total_size, root_size - freed);
    assert!(session.version() > version, "the views refresh");
}
