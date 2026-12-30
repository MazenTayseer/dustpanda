//! Scans a folder from the command line and prints the junk Dustpanda Dev would find, with
//! timings. Used to decide whether the scan should skip the inside of junk folders.
//!
//!     cargo run --release -p devsweep --example find -- ~/projects

use devsweep::report::Report;
use devsweep::rules::{Ecosystem, find_junk};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::time::Instant;
use sweep::scan::scanner::{Progress, ScanOptions, scan};
use sweep::scan::tree::Tree;

fn main() {
    let path = PathBuf::from(std::env::args().nth(1).expect("usage: find <folder>"));
    let started = Instant::now();
    let scanned = scan(
        &path,
        &ScanOptions::default(),
        &Progress::default(),
        &AtomicBool::new(false),
    )
    .expect("scan failed");
    let tree = Tree::from_scan(path, scanned);
    let scan_time = started.elapsed();

    let started = Instant::now();
    let findings = find_junk(&tree, &[]);
    let find_time = started.elapsed();

    let root = tree.node(Tree::ROOT);
    let mut inside_junk = 0u64;
    for f in &findings {
        tree.walk(f.id, |_, _| inside_junk += 1);
    }
    let mut by_kind: BTreeMap<Ecosystem, (usize, u64)> = BTreeMap::new();
    for f in &findings {
        let entry = by_kind
            .entry(f.ecosystem().expect("a build folder"))
            .or_default();
        entry.0 += 1;
        entry.1 += f.size;
    }
    let projects: std::collections::HashSet<_> = findings.iter().map(|f| f.project).collect();
    let junk: u64 = findings.iter().map(|f| f.size).sum();

    let gb = |b: u64| b as f64 / 1e9;
    println!(
        "scanned:      {:.2} GB, {} entries",
        gb(root.size),
        tree.nodes.len()
    );
    println!("scan time:    {scan_time:.2?}");
    println!("find time:    {find_time:.2?}");
    println!(
        "junk:         {:.2} GB ({:.0}% of the folder) in {} folders, {} projects",
        gb(junk),
        100.0 * junk as f64 / root.size.max(1) as f64,
        findings.len(),
        projects.len()
    );
    println!(
        "inside junk:  {} entries ({:.0}% of all scanned): what skipping them would save",
        inside_junk,
        100.0 * inside_junk as f64 / tree.nodes.len() as f64
    );
    for (kind, (count, size)) in by_kind {
        println!(
            "  {:02} {:<14} {:>4} folders  {:>8.2} GB",
            kind.bin() + 1,
            kind.label(),
            count,
            gb(size)
        );
    }
    let started = Instant::now();
    let report = Report::new(&tree, None, &[]);
    println!(
        "report time:  {:.2?} ({} projects)",
        started.elapsed(),
        report.projects.groups.len()
    );
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    for p in report.projects.groups.iter().take(10) {
        println!(
            "  {:>8.2} GB  {:>3} folders  {:>5} days  {}",
            gb(p.size),
            p.findings.len(),
            now.saturating_sub(p.last_touched) / 86_400,
            tree.path(p.id).display()
        );
    }
    println!("biggest:");
    for f in findings.iter().take(8) {
        println!("  {:>8.2} GB  {}", gb(f.size), tree.path(f.id).display());
    }
}
