//! The cleanup collector: items gathered to remove together, the bar that shows
//! them, the review before removing, and the right-click menu.

mod menu;
mod review;
mod tray;

pub use menu::context_menu;
pub use review::{Review, review};
pub use tray::tray;

use std::collections::HashSet;
use sweep::scan::{NodeId, Tree};

/// The gathered items, in the order they were added.
#[derive(Default)]
pub struct Collector {
    items: Vec<NodeId>,
}

impl Collector {
    pub fn items(&self) -> &[NodeId] {
        &self.items
    }

    pub fn ids(&self) -> HashSet<NodeId> {
        self.items.iter().copied().collect()
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    /// Adds an item. Returns a message when it is already covered by a collected folder.
    /// Items inside a newly added folder are dropped, since the folder covers them.
    pub fn add(&mut self, tree: &Tree, id: NodeId) -> Option<String> {
        if self.items.contains(&id) {
            return None;
        }
        let chain = tree.ancestors(id);
        if let Some(holder) = self.items.iter().find(|item| chain.contains(item)) {
            return Some(format!(
                "“{}” is already included in “{}”",
                tree.name(id),
                tree.name(*holder)
            ));
        }
        self.items
            .retain(|&item| !tree.ancestors(item).contains(&id));
        self.items.push(id);
        None
    }

    pub fn remove(&mut self, ids: &[NodeId]) {
        self.items.retain(|item| !ids.contains(item));
    }

    /// Drops items that are no longer part of the scan (moved to the Trash, or gone after a rescan).
    pub fn prune(&mut self, tree: &Tree) {
        self.items.retain(|&id| tree.contains(id));
    }

    pub fn total(&self, tree: &Tree) -> u64 {
        self.items.iter().map(|&id| tree.node(id).size).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use sweep::scan::scanner::ScannedEntry;
    use sweep::scan::tree::{Flags, NodeKind};

    fn file(name: &str, size: u64) -> ScannedEntry {
        ScannedEntry {
            name: name.into(),
            kind: NodeKind::File,
            size,
            file_count: 1,
            modified: 0,
            flags: Flags::default(),
            children: vec![],
        }
    }

    fn dir(name: &str, children: Vec<ScannedEntry>) -> ScannedEntry {
        ScannedEntry {
            name: name.into(),
            kind: NodeKind::Dir,
            size: children.iter().map(|c| c.size).sum(),
            file_count: children.iter().map(|c| c.file_count).sum(),
            modified: 0,
            flags: Flags::default(),
            children,
        }
    }

    /// root/ downloads/ (old.zip 600, setup.dmg 300), movie.mov 1000
    fn sample() -> Tree {
        Tree::from_scan(
            PathBuf::from("/x"),
            dir(
                "root",
                vec![
                    dir(
                        "downloads",
                        vec![file("old.zip", 600), file("setup.dmg", 300)],
                    ),
                    file("movie.mov", 1000),
                ],
            ),
        )
    }

    fn id_of(tree: &Tree, name: &str) -> NodeId {
        (0..tree.nodes.len() as NodeId)
            .find(|&id| tree.name(id) == name)
            .unwrap()
    }

    #[test]
    fn collected_items_add_up() {
        let tree = sample();
        let mut collector = Collector::default();
        assert_eq!(collector.add(&tree, id_of(&tree, "old.zip")), None);
        assert_eq!(collector.add(&tree, id_of(&tree, "movie.mov")), None);
        assert_eq!(collector.total(&tree), 1600);
    }

    #[test]
    fn an_item_inside_a_collected_folder_is_not_added_twice() {
        let tree = sample();
        let mut collector = Collector::default();
        collector.add(&tree, id_of(&tree, "downloads"));
        let message = collector.add(&tree, id_of(&tree, "old.zip"));
        assert_eq!(
            message.as_deref(),
            Some("“old.zip” is already included in “downloads”")
        );
        assert_eq!(collector.items(), [id_of(&tree, "downloads")]);
    }

    #[test]
    fn collecting_a_folder_replaces_the_items_inside_it() {
        let tree = sample();
        let mut collector = Collector::default();
        collector.add(&tree, id_of(&tree, "old.zip"));
        collector.add(&tree, id_of(&tree, "movie.mov"));
        collector.add(&tree, id_of(&tree, "downloads"));
        assert_eq!(
            collector.items(),
            [id_of(&tree, "movie.mov"), id_of(&tree, "downloads")]
        );
        assert_eq!(collector.total(&tree), 1900);
    }

    #[test]
    fn items_that_are_gone_are_dropped() {
        let mut tree = sample();
        let mut collector = Collector::default();
        let zip = id_of(&tree, "old.zip");
        collector.add(&tree, zip);
        collector.add(&tree, id_of(&tree, "movie.mov"));
        tree.remove(zip);
        collector.prune(&tree);
        assert_eq!(collector.items(), [id_of(&tree, "movie.mov")]);
    }
}
