//! Prints what Dustpanda Apps finds on this computer: `cargo run -p leftovers --example find_apps`.

use kit::format;
use leftovers::find::Places;
use leftovers::inventory::Tab;

fn main() {
    let places = Places::here().expect("a home folder");
    let started = std::time::Instant::now();
    let inventory = leftovers::gather::gather(&places, true);
    let tree = &inventory.tree;
    for tab in [Tab::Installed, Tab::Removed] {
        let list = inventory.list(tab);
        println!(
            "{tab:?}: {} apps, {}",
            list.len(),
            format::bytes(list.iter().map(|e| e.size(tree)).sum())
        );
        let mut biggest: Vec<_> = list.iter().collect();
        biggest.sort_by_key(|e| std::cmp::Reverse(e.library_size(tree)));
        for entry in biggest.iter().take(6) {
            println!(
                "  {:<28} {:>9} in Library, {} places, last used {}",
                entry.name,
                format::bytes(entry.library_size(tree)),
                entry.leftovers().len(),
                entry.last_used
            );
            for piece in entry.leftovers().iter().take(4) {
                println!(
                    "      {:>9}  {}",
                    format::bytes(tree.node(piece.id).size),
                    tree.path(piece.id).display()
                );
            }
        }
    }
    println!("in {:.1} s", started.elapsed().as_secs_f32());
}
