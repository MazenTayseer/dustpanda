//! Scans a folder from the command line and prints totals, time and memory.
//! Handy for checking speed and comparing with `du`, without starting the app.
//!
//!     cargo run --release -p cleaning-kits-sweep --example scan -- ~/Documents

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::time::Instant;
use sweep::layout::treemap;
use sweep::scan::scanner::{Progress, ScanOptions, scan};
use sweep::scan::tree::Tree;

fn main() {
    let path = PathBuf::from(std::env::args().nth(1).expect("usage: scan <folder>"));
    let progress = Progress::default();
    let cancel = AtomicBool::new(false);

    let started = Instant::now();
    let scanned = scan(&path, &ScanOptions::default(), &progress, &cancel).expect("scan failed");
    let scan_time = started.elapsed();
    let tree = Tree::from_scan(path, scanned);
    let total_time = started.elapsed();

    let root = tree.node(Tree::ROOT);
    println!("files:        {}", root.file_count);
    println!("entries:      {}", tree.nodes.len());
    println!(
        "size on disk: {} bytes ({} KB, compare with `du -sk`)",
        root.size,
        root.size.div_ceil(1024)
    );
    println!("unreadable:   {} folders", tree.unreadable().len());
    println!("scan time:    {scan_time:.2?} (+ building tree: {total_time:.2?} total)");

    let started = Instant::now();
    let tiles = treemap::layout(&tree, Tree::ROOT, 1200.0, 800.0);
    println!(
        "treemap:      {} tiles in {:.2?} (1200 x 800)",
        tiles.len(),
        started.elapsed()
    );
    #[cfg(unix)]
    println!("memory used:  {} MB", memory_used_bytes() / 1024 / 1024);
}

/// How much memory this process uses right now (with the tree still loaded).
#[cfg(unix)]
fn memory_used_bytes() -> u64 {
    let output = std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output()
        .expect("ps failed");
    let kb: u64 = String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse()
        .unwrap_or(0);
    kb * 1024
}
