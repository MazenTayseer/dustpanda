//! The snapshot of what the screen shows, for the helper's tools (`ai::snapshot`).

use ai::snapshot::{Item, MAX_ITEMS, Snapshot};
use std::collections::BinaryHeap;
use std::path::PathBuf;
use sweep::scan::{NodeId, NodeKind, Tree};

use crate::Picks;

/// What changes when the scan does, cheap to take every frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Fingerprint {
    scan: u64,
    root: PathBuf,
    nodes: usize,
    size: u64,
    in_cleanup: Vec<NodeId>,
}

impl Fingerprint {
    pub fn of(picks: &Picks<'_>) -> Fingerprint {
        Fingerprint {
            scan: picks.tree.scan(),
            root: picks.tree.root_path.clone(),
            nodes: picks.tree.nodes.len(),
            size: picks.tree.node(Tree::ROOT).size,
            in_cleanup: picks.collector.items().to_vec(),
        }
    }
}

/// The biggest items of what `picks` shows, biggest first: each item comes after the
/// folder it is in, so what is listed is always reachable from the top.
pub(crate) fn snapshot(app: &str, scope: &str, picks: &Picks<'_>, max: usize) -> Snapshot {
    let tree = picks.tree;
    let mut heap: BinaryHeap<(u64, std::cmp::Reverse<NodeId>)> = std::iter::once(Tree::ROOT)
        .chain(tree.attached())
        .map(|id| (tree.node(id).size, std::cmp::Reverse(id)))
        .collect();
    let mut items = Vec::new();
    while items.len() < max {
        let Some((_, std::cmp::Reverse(id))) = heap.pop() else {
            break;
        };
        let node = tree.node(id);
        items.push(Item {
            path: tree.path(id).to_string_lossy().into_owned(),
            size: node.size,
            files: node.file_count,
            modified: node.modified,
            folder: node.kind == NodeKind::Dir,
            note: picks.marks.note(id),
            outside: false,
        });
        for &child in &node.children {
            heap.push((tree.node(child).size, std::cmp::Reverse(child)));
        }
    }
    // Attached folders count too (Tidybara Dev's tool caches; Tidybara Apps' apps, which
    // are all it scans).
    let tops = || {
        std::iter::once(Tree::ROOT)
            .chain(tree.attached())
            .map(|id| tree.node(id))
    };
    Snapshot {
        app: app.into(),
        scope: scope.into(),
        root: tree.root_path.to_string_lossy().into_owned(),
        total_size: tops().map(|node| node.size).sum(),
        total_files: tops().map(|node| node.file_count).sum(),
        in_cleanup: picks
            .collector
            .items()
            .iter()
            .filter(|&&id| tree.contains(id))
            .map(|&id| tree.path(id).to_string_lossy().into_owned())
            .collect(),
        truncated: !heap.is_empty(),
        items,
        referenced: Vec::new(),
    }
}

/// The default cap, for the app.
pub(crate) const MAX: usize = MAX_ITEMS;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Collector, Marks};
    use egui::Color32;
    use sweep::scan::scanner::ScannedEntry;

    struct Notes;
    impl Marks for Notes {
        fn color(&self, _: NodeId) -> Option<Color32> {
            None
        }
        fn note(&self, id: NodeId) -> Option<String> {
            (id == 1).then(|| "comes back".into())
        }
    }

    /// x/ downloads/ (old.zip 600, setup.dmg 300), movie.mov 1000
    fn sample() -> Tree {
        Tree::from_scan(
            PathBuf::from("/x"),
            ScannedEntry::dir(
                "root",
                vec![
                    ScannedEntry::dir(
                        "downloads",
                        vec![
                            ScannedEntry::file("old.zip", 600),
                            ScannedEntry::file("setup.dmg", 300),
                        ],
                    ),
                    ScannedEntry::file("movie.mov", 1000),
                ],
            ),
        )
    }

    #[test]
    fn biggest_first_folders_before_what_is_in_them_and_capped() {
        let tree = sample();
        let mut collector = Collector::default();
        let movie = tree.find(std::path::Path::new("/x/movie.mov")).unwrap();
        collector.add(&tree, movie);
        let picks = Picks {
            tree: &tree,
            marks: &Notes,
            collector: &collector,
        };
        let snapshot = snapshot("Tidybara Disk", "the scanned folder", &picks, 10);
        let paths: Vec<_> = snapshot.items.iter().map(|i| i.path.as_str()).collect();
        assert_eq!(
            paths,
            [
                "/x",
                "/x/movie.mov",
                "/x/downloads",
                "/x/downloads/old.zip",
                "/x/downloads/setup.dmg"
            ]
        );
        assert!(!snapshot.truncated);
        assert_eq!(snapshot.total_size, 1900);
        assert_eq!(snapshot.in_cleanup, ["/x/movie.mov"]);
        assert_eq!(snapshot.items[1].note.as_deref(), Some("comes back"));
        assert!(snapshot.items[2].folder);

        let small = super::snapshot("Tidybara Disk", "", &picks, 3);
        assert_eq!(small.items.len(), 3);
        assert!(small.truncated);

        let before = Fingerprint::of(&picks);
        collector.clear();
        let picks = Picks {
            tree: &tree,
            marks: &Notes,
            collector: &collector,
        };
        let cleared = Fingerprint::of(&picks);
        assert_ne!(cleared, before);

        // Another scan with as many items of the same size: its ids may differ.
        let again = sample();
        let picks = Picks {
            tree: &again,
            marks: &Notes,
            collector: &collector,
        };
        assert_ne!(Fingerprint::of(&picks), cleared);
    }
}
