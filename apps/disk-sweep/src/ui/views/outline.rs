//! Which rows the folder list shows: the open folders flattened into one list.
//! Big folders show their children a page at a time, with a "Show more" row.

use std::collections::{HashMap, HashSet};
use sweep::scan::tree::{NodeId, SortBy, Tree};

/// How many children of a folder are shown before "Show more".
pub const PAGE_SIZE: usize = 500;

#[derive(Clone, Debug, PartialEq)]
pub enum Row {
    Node {
        id: NodeId,
        depth: usize,
        expanded: bool,
    },
    More {
        parent: NodeId,
        depth: usize,
        remaining: usize,
    },
}

/// The open folders and how many children of each are shown.
#[derive(Default)]
pub struct Outline {
    pub expanded: HashSet<NodeId>,
    /// Folders showing more than one page of children.
    pub shown: HashMap<NodeId, usize>,
}

impl Outline {
    /// Only the scanned folder is open.
    pub fn new() -> Self {
        Outline {
            expanded: HashSet::from([Tree::ROOT]),
            shown: HashMap::new(),
        }
    }

    pub fn toggle(&mut self, id: NodeId) {
        if !self.expanded.remove(&id) {
            self.expanded.insert(id);
        }
    }

    /// Opens every folder above `id` so its row is in the list (paging far enough to reach it).
    pub fn reveal(&mut self, tree: &Tree, id: NodeId, sort: SortBy) {
        let chain = tree.ancestors(id);
        for pair in chain.windows(2) {
            let (folder, child) = (pair[0], pair[1]);
            self.expanded.insert(folder);
            let position = tree
                .sorted_children(folder, sort)
                .iter()
                .position(|&c| c == child)
                .unwrap_or(0);
            if position >= PAGE_SIZE {
                let pages = position / PAGE_SIZE + 1;
                let shown = self.shown.entry(folder).or_insert(PAGE_SIZE);
                *shown = (*shown).max(pages * PAGE_SIZE);
            }
        }
    }

    pub fn show_more(&mut self, id: NodeId) {
        *self.shown.entry(id).or_insert(PAGE_SIZE) += PAGE_SIZE;
    }

    /// The rows to draw, top to bottom, starting with the scanned folder itself.
    pub fn rows(&self, tree: &Tree, sort: SortBy) -> Vec<Row> {
        let mut rows = Vec::new();
        // A to-do stack instead of recursion, because folders can be nested very deeply.
        // Node entries get their `expanded` value when they are taken off the stack.
        let mut todo = vec![Row::Node {
            id: Tree::ROOT,
            depth: 0,
            expanded: false,
        }];
        while let Some(row) = todo.pop() {
            let Row::Node { id, depth, .. } = row else {
                rows.push(row);
                continue;
            };
            let expanded = self.expanded.contains(&id) && !tree.node(id).children.is_empty();
            rows.push(Row::Node {
                id,
                depth,
                expanded,
            });
            if !expanded {
                continue;
            }
            let children = tree.sorted_children(id, sort);
            let limit = self
                .shown
                .get(&id)
                .copied()
                .unwrap_or(PAGE_SIZE)
                .min(children.len());
            if limit < children.len() {
                // Pushed first, so it comes out after the children.
                todo.push(Row::More {
                    parent: id,
                    depth: depth + 1,
                    remaining: children.len() - limit,
                });
            }
            todo.extend(children[..limit].iter().rev().map(|&c| Row::Node {
                id: c,
                depth: depth + 1,
                expanded: false,
            }));
        }
        rows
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

    fn sample() -> Tree {
        Tree::from_scan(
            PathBuf::from("/x"),
            dir(
                "root",
                vec![
                    dir("movies", vec![file("a.mov", 900), file("b.mov", 100)]),
                    file("zeta.txt", 500),
                    file("alpha.txt", 50),
                ],
            ),
        )
    }

    fn names(tree: &Tree, rows: &[Row]) -> Vec<String> {
        rows.iter()
            .map(|r| match r {
                Row::Node { id, depth, .. } => format!("{}{}", "  ".repeat(*depth), tree.name(*id)),
                Row::More { remaining, .. } => format!("more({remaining})"),
            })
            .collect()
    }

    fn id_of(tree: &Tree, name: &str) -> NodeId {
        (0..tree.nodes.len() as NodeId)
            .find(|&id| tree.name(id) == name)
            .unwrap()
    }

    #[test]
    fn only_the_scanned_folder_is_open_at_first_and_children_come_largest_first() {
        let tree = sample();
        let rows = Outline::new().rows(&tree, SortBy::Size);
        assert_eq!(
            names(&tree, &rows),
            ["/x", "  movies", "  zeta.txt", "  alpha.txt"]
        );
    }

    #[test]
    fn opening_a_folder_shows_its_children_under_it() {
        let tree = sample();
        let mut outline = Outline::new();
        outline.toggle(id_of(&tree, "movies"));
        let rows = outline.rows(&tree, SortBy::Size);
        assert_eq!(
            names(&tree, &rows),
            [
                "/x",
                "  movies",
                "    a.mov",
                "    b.mov",
                "  zeta.txt",
                "  alpha.txt"
            ]
        );
    }

    #[test]
    fn sorting_by_name_orders_each_folder_alphabetically() {
        let tree = sample();
        let rows = Outline::new().rows(&tree, SortBy::Name);
        assert_eq!(
            names(&tree, &rows),
            ["/x", "  alpha.txt", "  movies", "  zeta.txt"]
        );
    }

    #[test]
    fn revealing_an_item_opens_the_folders_above_it() {
        let tree = sample();
        let mut outline = Outline::new();
        outline.reveal(&tree, id_of(&tree, "b.mov"), SortBy::Size);
        let rows = outline.rows(&tree, SortBy::Size);
        assert!(names(&tree, &rows).contains(&"    b.mov".to_string()));
    }

    #[test]
    fn big_folders_show_a_page_at_a_time() {
        let children = (0..PAGE_SIZE + 20)
            .map(|i| file(&format!("f{i}"), 1000 - i as u64))
            .collect();
        let tree = Tree::from_scan(PathBuf::from("/x"), dir("root", children));
        let mut outline = Outline::new();
        let rows = outline.rows(&tree, SortBy::Size);
        assert_eq!(rows.len(), 1 + PAGE_SIZE + 1);
        assert_eq!(
            rows.last(),
            Some(&Row::More {
                parent: Tree::ROOT,
                depth: 1,
                remaining: 20
            })
        );

        outline.show_more(Tree::ROOT);
        assert_eq!(outline.rows(&tree, SortBy::Size).len(), 1 + PAGE_SIZE + 20);
    }
}
