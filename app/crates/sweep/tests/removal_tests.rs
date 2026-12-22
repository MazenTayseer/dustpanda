//! Deleting permanently: only in temporary folders, so these tests are safe to run.
//! (Moving to the Trash is tested in scanner_tests, behind --ignored.)

use std::fs;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use sweep::scan::scanner::{Progress, ScanOptions, scan};
use sweep::scan::{NodeId, Tree};
use sweep::system::removal::{Removal, remove_node};

fn scan_tree(root: &Path) -> Tree {
    let scanned = scan(
        root,
        &ScanOptions::default(),
        &Progress::default(),
        &AtomicBool::new(false),
    )
    .unwrap();
    Tree::from_scan(root.to_path_buf(), scanned)
}

fn id_of(tree: &Tree, name: &str) -> NodeId {
    (0..tree.nodes.len() as NodeId)
        .find(|&id| tree.contains(id) && tree.name(id) == name)
        .unwrap()
}

#[test]
fn deleting_a_file_removes_it_from_disk_and_from_the_scan() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("old.zip"), vec![1u8; 50_000]).unwrap();
    fs::write(dir.path().join("keep.txt"), b"keep").unwrap();
    let mut tree = scan_tree(dir.path());
    let before = tree.node(Tree::ROOT).size;

    let id = id_of(&tree, "old.zip");
    let size = tree.node(id).size;
    remove_node(&mut tree, id, Removal::Delete).unwrap();

    assert!(!dir.path().join("old.zip").exists());
    assert!(dir.path().join("keep.txt").exists());
    assert!(!tree.contains(id));
    assert_eq!(tree.node(Tree::ROOT).size, before - size);
}

#[test]
fn deleting_a_folder_removes_everything_inside_it() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("cache/nested")).unwrap();
    fs::write(dir.path().join("cache/nested/a.bin"), vec![1u8; 10_000]).unwrap();
    fs::write(dir.path().join("cache/b.bin"), vec![1u8; 10_000]).unwrap();
    let mut tree = scan_tree(dir.path());

    let id = id_of(&tree, "cache");
    remove_node(&mut tree, id, Removal::Delete).unwrap();

    assert!(!dir.path().join("cache").exists());
    assert_eq!(tree.node(Tree::ROOT).file_count, 0);
}

#[cfg(unix)]
#[test]
fn deleting_a_symlink_never_touches_what_it_points_to() {
    let dir = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("precious.txt"), b"precious").unwrap();
    std::os::unix::fs::symlink(outside.path(), dir.path().join("link")).unwrap();
    let mut tree = scan_tree(dir.path());

    let id = id_of(&tree, "link");
    remove_node(&mut tree, id, Removal::Delete).unwrap();

    assert!(!dir.path().join("link").exists());
    assert!(outside.path().join("precious.txt").exists());
}

#[test]
fn the_scanned_folder_itself_is_never_deleted() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.txt"), b"a").unwrap();
    let mut tree = scan_tree(dir.path());

    assert!(remove_node(&mut tree, Tree::ROOT, Removal::Delete).is_err());
    assert!(dir.path().join("a.txt").exists());
}

#[test]
fn an_item_already_gone_from_disk_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("gone.txt"), b"gone").unwrap();
    let mut tree = scan_tree(dir.path());
    fs::remove_file(dir.path().join("gone.txt")).unwrap();

    let id = id_of(&tree, "gone.txt");
    let error = remove_node(&mut tree, id, Removal::Delete).unwrap_err();
    assert!(
        error.message.contains("no longer exists"),
        "{}",
        error.message
    );
}
