//! Tests for what counts as junk. Each test builds a small folder inside a fresh
//! temporary directory (deleted afterwards), scans it and checks what was found.

use devsweep::rules::{Ecosystem, find_junk};
use disksweep::scan::scanner::{Progress, ScanOptions, scan};
use disksweep::scan::tree::Tree;
use std::fs;
use std::path::Path;
use std::sync::atomic::AtomicBool;

fn scan_tree(path: &Path) -> Tree {
    let scanned = scan(
        path,
        &ScanOptions::default(),
        &Progress::default(),
        &AtomicBool::new(false),
    )
    .expect("scan failed");
    Tree::from_scan(path.to_path_buf(), scanned)
}

/// Makes the files (with some content) and folders in `paths` under `root`.
/// A path ending in `/` is an empty folder.
fn make(root: &Path, paths: &[&str]) {
    for path in paths {
        let full = root.join(path);
        if path.ends_with('/') {
            fs::create_dir_all(full).unwrap();
        } else {
            fs::create_dir_all(full.parent().unwrap()).unwrap();
            fs::write(full, vec![b'x'; 5000]).unwrap();
        }
    }
}

/// What was found, as (path inside the scanned folder, ecosystem), sorted by path.
fn found(root: &Path) -> Vec<(String, Ecosystem)> {
    let tree = scan_tree(root);
    let mut list: Vec<_> = find_junk(&tree)
        .into_iter()
        .map(|f| {
            let path = tree.path(f.id);
            let inside = path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .into_owned();
            (inside, f.rule.ecosystem)
        })
        .collect();
    list.sort();
    list
}

#[test]
fn a_folder_counts_when_its_project_file_is_beside_it() {
    let dir = tempfile::tempdir().unwrap();
    make(
        dir.path(),
        &[
            "web/package.json",
            "web/node_modules/react/index.js",
            "tool/Cargo.toml",
            "tool/target/debug/tool",
            "api/pyproject.toml",
            "api/.venv/lib/site.py",
            "app/build.gradle.kts",
            "app/build/out.class",
            "ios/Podfile",
            "ios/Pods/Lib/lib.a",
            "site/package.json",
            "site/.next/cache.bin",
        ],
    );
    assert_eq!(
        found(dir.path()),
        vec![
            ("api/.venv".into(), Ecosystem::Python),
            ("app/build".into(), Ecosystem::Gradle),
            ("ios/Pods".into(), Ecosystem::Apple),
            ("site/.next".into(), Ecosystem::WebBuild),
            ("tool/target".into(), Ecosystem::Rust),
            ("web/node_modules".into(), Ecosystem::Node),
        ]
    );
}

#[test]
fn the_same_name_without_a_project_file_is_left_alone() {
    let dir = tempfile::tempdir().unwrap();
    make(
        dir.path(),
        &[
            "photos/build/holiday.jpg",
            "notes/target/plan.md",
            "old/node_modules/thing.js",
            // A project file somewhere else does not count.
            "old/sub/package.json",
            // The wrong project file: a Cargo project's `build` folder.
            "rusty/Cargo.toml",
            "rusty/build/notes.txt",
        ],
    );
    assert_eq!(found(dir.path()), vec![]);
}

#[test]
fn nested_node_modules_count_once_as_part_of_the_outer_one() {
    let dir = tempfile::tempdir().unwrap();
    make(
        dir.path(),
        &[
            "web/package.json",
            "web/node_modules/a/package.json",
            "web/node_modules/a/node_modules/b/index.js",
            // Caches inside junk are part of it, not counted again.
            "web/node_modules/py/__pycache__/x.pyc",
        ],
    );
    let tree = scan_tree(dir.path());
    let findings = find_junk(&tree);
    assert_eq!(findings.len(), 1);
    let outer = tree.path(findings[0].id);
    assert_eq!(outer, dir.path().join("web/node_modules"));
    // Its size is everything inside, nested folders included.
    assert_eq!(findings[0].size, tree.node(findings[0].id).size);
    assert!(findings[0].size >= 3 * 5000);
}

#[test]
fn caches_need_no_project_file() {
    let dir = tempfile::tempdir().unwrap();
    make(
        dir.path(),
        &["scripts/__pycache__/a.pyc", "lib/.pytest_cache/v/cache"],
    );
    assert_eq!(
        found(dir.path()),
        vec![
            ("lib/.pytest_cache".into(), Ecosystem::PythonCache),
            ("scripts/__pycache__".into(), Ecosystem::PythonCache),
        ]
    );
}

#[test]
fn every_folder_in_xcode_derived_data_counts() {
    let dir = tempfile::tempdir().unwrap();
    make(
        dir.path(),
        &[
            "Library/Developer/Xcode/DerivedData/App-abc/Build/app.o",
            "Library/Developer/Xcode/DerivedData/Tool-def/Index/x.idx",
            // A folder called DerivedData somewhere else is not Xcode's.
            "Documents/DerivedData/Mine/keep.txt",
        ],
    );
    assert_eq!(
        found(dir.path()),
        vec![
            (
                "Library/Developer/Xcode/DerivedData/App-abc".into(),
                Ecosystem::Apple
            ),
            (
                "Library/Developer/Xcode/DerivedData/Tool-def".into(),
                Ecosystem::Apple
            ),
        ]
    );
}

#[test]
fn derived_data_counts_when_the_scan_starts_inside_xcode() {
    let dir = tempfile::tempdir().unwrap();
    let derived = dir.path().join("Developer/Xcode/DerivedData");
    make(&derived, &["App-abc/Build/app.o"]);
    let tree = scan_tree(&derived);
    let findings = find_junk(&tree);
    assert_eq!(findings.len(), 1);
    assert_eq!(tree.path(findings[0].id), derived.join("App-abc"));
}

#[cfg(unix)]
#[test]
fn a_linked_node_modules_is_never_counted() {
    let dir = tempfile::tempdir().unwrap();
    make(dir.path(), &["shared/modules/lib.js", "web/package.json"]);
    std::os::unix::fs::symlink(
        dir.path().join("shared/modules"),
        dir.path().join("web/node_modules"),
    )
    .unwrap();
    assert_eq!(found(dir.path()), vec![]);
}
