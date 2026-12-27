//! How the maps, the list and the cleanup bar color items: by size. Files (and folders
//! drawn as a single tile) take the size ramp's color for how big they are, warmer or
//! hotter for bigger; folders that show what is inside them stay quiet.

use crate::ui::theme::{Palette, Ramp, size_steps};
use eframe::egui::Color32;
use sweep::scan::{NodeId, Tree};

/// Colors for one scan.
pub struct Coloring<'a> {
    pub palette: &'static Palette,
    tree: &'a Tree,
    pub ramp: Ramp,
}

impl<'a> Coloring<'a> {
    /// The steps scale with the whole scan, so colors don't change while moving around in it.
    pub fn new(palette: &'static Palette, tree: &'a Tree) -> Self {
        Coloring {
            palette,
            tree,
            ramp: size_steps(tree.node(Tree::ROOT).size),
        }
    }

    /// The size color for `bytes`.
    pub fn size(&self, bytes: u64) -> Color32 {
        self.ramp.size_color(self.palette, bytes)
    }

    /// The color of an item: its size's color.
    pub fn item(&self, id: NodeId) -> Color32 {
        self.size(self.tree.node(id).size)
    }
}

/// How the shared cleanup bar and review show an item: in its size color.
impl flows::Marks for Coloring<'_> {
    fn color(&self, id: NodeId) -> Option<Color32> {
        Some(self.item(id))
    }

    /// Tells the AI helper what the hidden space is.
    fn note(&self, id: NodeId) -> Option<String> {
        self.tree.node(id).flags.hidden_space.then(|| {
            "Not a folder: space in use that is in no folder the scan could read. It can’t be cleaned."
                .into()
        })
    }

    fn suggest_as(&self, id: NodeId) -> Option<NodeId> {
        (!self.tree.node(id).flags.hidden_space).then_some(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::theme::ThemeId;
    use std::path::PathBuf;
    use sweep::scan::Flags;
    use sweep::scan::NodeKind;
    use sweep::scan::scanner::ScannedEntry;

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

    fn id_of(tree: &Tree, name: &str) -> NodeId {
        (0..tree.nodes.len() as NodeId)
            .find(|&id| tree.name(id) == name)
            .unwrap()
    }

    #[test]
    fn bigger_items_are_warmer() {
        let tree = Tree::from_scan(
            PathBuf::from("/x"),
            entry(
                "root",
                NodeKind::Dir,
                40_000_000_000,
                vec![
                    entry("big.mov", NodeKind::File, 31_000_000_000, vec![]),
                    entry("small.txt", NodeKind::File, 1_000, vec![]),
                ],
            ),
        );
        let p = ThemeId::Daylight.palette();
        let coloring = Coloring::new(p, &tree);
        assert_eq!(coloring.item(id_of(&tree, "big.mov")), p.size[5]);
        assert_eq!(coloring.item(id_of(&tree, "small.txt")), p.size[0]);
    }
}
