//! Sunburst layout: a folder as rings of arcs, one ring per level.
//!
//! Each arc's angle is its share of the shown folder. Like the treemap, the
//! result is limited by what can be seen: items too thin to draw are merged
//! into one "small items" arc per folder.

use crate::scan::file_types::FileType;
use crate::scan::tree::{NodeId, NodeKind, Tree};

/// Items thinner than this share of the full circle are merged.
const MIN_FRACTION: f64 = 0.0025;
/// The most rings ever returned.
pub const MAX_DEPTH: u16 = 6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ArcKind {
    Dir,
    File,
    Group,
}

/// One arc for the UI to draw. Angles are fractions of the full circle (0 to 1).
#[derive(Clone, Debug)]
pub struct Arc {
    /// The item shown. For `Group` arcs: the folder the small items are in.
    pub id: NodeId,
    pub kind: ArcKind,
    /// For folders: the type that uses the most space inside them.
    pub file_type: FileType,
    /// 1 = the innermost ring.
    pub depth: u16,
    pub start: f32,
    pub end: f32,
    pub size: u64,
    /// For `Group` arcs: how many items were merged.
    pub count: u32,
}

/// The arcs for folder `root`, `depth` rings deep. Parents come before their children.
pub fn layout(tree: &Tree, root: NodeId, depth: u16) -> Vec<Arc> {
    let mut arcs = Vec::new();
    let total = tree.node(root).size;
    if total > 0 {
        layout_children(
            tree,
            root,
            0.0,
            1.0,
            1,
            depth.clamp(1, MAX_DEPTH),
            total,
            &mut arcs,
        );
    }
    arcs
}

#[allow(clippy::too_many_arguments)]
fn layout_children(
    tree: &Tree,
    id: NodeId,
    start: f64,
    end: f64,
    depth: u16,
    max_depth: u16,
    total: u64,
    arcs: &mut Vec<Arc>,
) {
    let node = tree.node(id);
    if node.size == 0 {
        return;
    }
    let span = end - start;
    let mut angle = start;
    let mut small_size = 0;
    let mut small_count = 0;
    // Children are stored largest first, so once one is too thin, the rest are too.
    for &child in &node.children {
        let c = tree.node(child);
        if c.size == 0 {
            break;
        }
        let share = span * c.size as f64 / node.size as f64;
        if (c.size as f64 / total as f64) < MIN_FRACTION {
            small_size += c.size;
            small_count += 1;
            continue;
        }
        let is_dir = c.kind == NodeKind::Dir;
        arcs.push(Arc {
            id: child,
            kind: if is_dir { ArcKind::Dir } else { ArcKind::File },
            file_type: if is_dir {
                main_type(tree, child)
            } else {
                c.file_type
            },
            depth,
            start: angle as f32,
            end: (angle + share) as f32,
            size: c.size,
            count: 1,
        });
        if is_dir && depth < max_depth {
            layout_children(
                tree,
                child,
                angle,
                angle + share,
                depth + 1,
                max_depth,
                total,
                arcs,
            );
        }
        angle += share;
    }
    if small_count > 0 {
        arcs.push(Arc {
            id,
            kind: ArcKind::Group,
            file_type: FileType::Other,
            depth,
            start: angle as f32,
            end: end as f32,
            size: small_size,
            count: small_count,
        });
    }
}

/// The file type that uses the most space inside folder `id`.
fn main_type(tree: &Tree, id: NodeId) -> FileType {
    tree.type_totals(id)
        .into_iter()
        .max_by_key(|t| t.size)
        .filter(|t| t.size > 0)
        .map_or(FileType::Other, |t| t.file_type)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::scanner::ScannedEntry;
    use crate::scan::tree::Flags;
    use std::path::PathBuf;

    fn entry(name: &str, kind: NodeKind, size: u64, children: Vec<ScannedEntry>) -> ScannedEntry {
        ScannedEntry {
            name: name.into(),
            kind,
            size,
            file_count: 1,
            modified: 0,
            flags: Flags::default(),
            children,
        }
    }

    #[test]
    fn arcs_nest_inside_their_parent_and_merge_tiny_items() {
        let mut docs: Vec<ScannedEntry> = vec![entry("big.pdf", NodeKind::File, 600, vec![])];
        docs.extend((0..10).map(|i| entry(&format!("t{i}.txt"), NodeKind::File, 1, vec![])));
        let root = entry(
            "root",
            NodeKind::Dir,
            1010,
            vec![
                entry("docs", NodeKind::Dir, 610, docs),
                entry("movie.mov", NodeKind::File, 400, vec![]),
            ],
        );
        let tree = Tree::from_scan(PathBuf::from("/x"), root);
        let arcs = layout(&tree, Tree::ROOT, 3);

        let docs = arcs
            .iter()
            .find(|a| tree.name(a.id) == "docs" && a.kind == ArcKind::Dir)
            .unwrap();
        assert_eq!(docs.depth, 1);
        assert_eq!(docs.file_type, FileType::Document);
        assert!((docs.end - docs.start - 610.0 / 1010.0).abs() < 1e-5);

        let group = arcs.iter().find(|a| a.kind == ArcKind::Group).unwrap();
        assert_eq!((group.count, group.size, group.depth), (10, 10, 2));
        for arc in arcs.iter().filter(|a| a.depth == 2) {
            assert!(arc.start >= docs.start - 1e-6 && arc.end <= docs.end + 1e-6);
        }
    }
}
