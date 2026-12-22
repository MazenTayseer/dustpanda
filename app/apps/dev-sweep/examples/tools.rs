//! Prints what the tools on this Mac report: Docker, Xcode's simulators, Ollama.
//!
//!     cargo run -p devsweep --example tools

use std::sync::atomic::AtomicBool;

fn main() {
    let home = std::env::var_os("HOME").expect("a home folder");
    for item in devsweep::tools::probe(home.as_ref(), &AtomicBool::new(false)) {
        println!(
            "{:<12} {:<28} {:>10.2} GB  {:?}",
            item.kind.tool,
            item.name,
            item.size as f64 / 1e9,
            item.how
        );
    }
}
