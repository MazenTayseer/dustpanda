//! How the maps and the list color items: by the folder they are in, or by file type.

use crate::ui::theme::TypeColor as _;
use crate::ui::theme::{Palette, mix};
use eframe::egui::Color32;
use std::collections::HashMap;
use std::sync::Arc;
use sweep::scan::{FileType, NodeId, NodeKind, Tree};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
pub enum ColorBy {
    /// Each folder directly inside the shown folder gets its own hue.
    #[default]
    Folder,
    /// Files are colored by what they are (video, code, ...).
    Type,
}

/// For each item directly inside a folder, its position in size order (its "branch").
pub type Branches = HashMap<NodeId, usize>;

pub fn branches(tree: &Tree, folder: NodeId) -> Branches {
    tree.node(folder)
        .children
        .iter()
        .enumerate()
        .map(|(i, &c)| (c, i))
        .collect()
}

/// Colors for one view of one folder.
pub struct Coloring<'a> {
    pub palette: &'static Palette,
    tree: &'a Tree,
    zoom: NodeId,
    by: ColorBy,
    branches: Arc<Branches>,
}

impl<'a> Coloring<'a> {
    pub fn new(palette: &'static Palette, tree: &'a Tree, zoom: NodeId, by: ColorBy) -> Self {
        Self::with_branches(palette, tree, zoom, by, Arc::new(branches(tree, zoom)))
    }

    /// Like `new`, with the branches already worked out (they are kept between frames).
    pub fn with_branches(
        palette: &'static Palette,
        tree: &'a Tree,
        zoom: NodeId,
        by: ColorBy,
        branches: Arc<Branches>,
    ) -> Self {
        Coloring {
            palette,
            tree,
            zoom,
            by,
            branches,
        }
    }

    /// The branch of an item directly inside the shown folder.
    pub fn branch_of_child(&self, child: NodeId) -> Option<usize> {
        self.branches.get(&child).copied()
    }

    pub fn by(&self) -> ColorBy {
        self.by
    }

    /// Which folder (or file) directly inside the shown folder `id` belongs to, as its
    /// position in size order, and how many levels below the shown folder `id` is.
    pub fn branch(&self, id: NodeId) -> Option<(usize, usize)> {
        let chain = self.tree.ancestors(id);
        let zoom_at = chain.iter().position(|&c| c == self.zoom)?;
        let top = *chain.get(zoom_at + 1)?;
        let branch = self.branch_of_child(top)?;
        Some((branch, chain.len() - zoom_at - 1))
    }

    /// The hue of a branch, a little softer for each level deeper (`depth` 1 = directly inside).
    pub fn branch_color(&self, branch: usize, depth: usize) -> Color32 {
        let p = self.palette;
        mix(
            p.data[branch % p.data.len()],
            p.bg,
            (depth.saturating_sub(1) as f32 * 0.14).min(0.45),
        )
    }

    /// The background of a folder's frame in the treemap.
    pub fn frame(&self, branch: Option<usize>) -> Color32 {
        let p = self.palette;
        match (self.by, branch) {
            (ColorBy::Folder, Some(b)) => mix(
                p.data[b % p.data.len()],
                p.bg,
                if p.dark { 0.8 } else { 0.84 },
            ),
            _ => p.tm_folder,
        }
    }

    /// The bin an item's color comes from (0 to 7), for its numbered plate: its branch's
    /// when colored by folder, its file type's when colored by type. Folders colored by
    /// type, and files of no particular type, have none.
    pub fn bin(&self, id: NodeId) -> Option<usize> {
        let node = self.tree.node(id);
        match self.by {
            ColorBy::Folder => self
                .branch(id)
                .map(|(branch, _)| branch % self.palette.data.len()),
            ColorBy::Type if node.kind == NodeKind::Dir => None,
            ColorBy::Type => crate::ui::theme::type_bin(node.file_type),
        }
    }

    /// The color of an item: its branch's hue, or its file type's color.
    /// Folders colored by type use the type that takes the most space inside them (`main_type`).
    pub fn item(&self, id: NodeId, main_type: Option<FileType>) -> Color32 {
        let node = self.tree.node(id);
        match self.by {
            ColorBy::Folder => match self.branch(id) {
                Some((branch, depth)) => self.branch_color(branch, depth),
                None => self.palette.text_faint,
            },
            ColorBy::Type if node.kind == NodeKind::Dir => {
                main_type.map_or(self.palette.text_faint, |t| self.palette.type_color(t))
            }
            ColorBy::Type => self.palette.type_color(node.file_type),
        }
    }
}

/// How the shared Trash bin and review show an item: with its bin plate, in its color.
impl flows::Marks for Coloring<'_> {
    fn plate(&self, id: NodeId) -> Option<(usize, Color32)> {
        self.bin(id).map(|bin| (bin, self.item(id, None)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::theme::ThemeId;
    use std::path::PathBuf;
    use sweep::scan::Flags;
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

    /// root/ big/ (deep/ (a.mov)), small.txt
    fn sample() -> Tree {
        let deep = entry(
            "deep",
            NodeKind::Dir,
            900,
            vec![entry("a.mov", NodeKind::File, 900, vec![])],
        );
        let big = entry("big", NodeKind::Dir, 900, vec![deep]);
        Tree::from_scan(
            PathBuf::from("/x"),
            entry(
                "root",
                NodeKind::Dir,
                1000,
                vec![big, entry("small.txt", NodeKind::File, 100, vec![])],
            ),
        )
    }

    fn id_of(tree: &Tree, name: &str) -> NodeId {
        (0..tree.nodes.len() as NodeId)
            .find(|&id| tree.name(id) == name)
            .unwrap()
    }

    #[test]
    fn items_belong_to_the_top_folder_they_are_in() {
        let tree = sample();
        let coloring = Coloring::new(ThemeId::Light.palette(), &tree, Tree::ROOT, ColorBy::Folder);
        assert_eq!(coloring.branch(id_of(&tree, "big")), Some((0, 1)));
        assert_eq!(coloring.branch(id_of(&tree, "a.mov")), Some((0, 3)));
        assert_eq!(coloring.branch(id_of(&tree, "small.txt")), Some((1, 1)));
        assert_eq!(
            coloring.branch(Tree::ROOT),
            None,
            "the shown folder itself has no branch"
        );
    }

    #[test]
    fn deeper_items_are_softer_but_keep_their_hue() {
        let tree = sample();
        let p = ThemeId::Light.palette();
        let coloring = Coloring::new(p, &tree, Tree::ROOT, ColorBy::Folder);
        assert_eq!(coloring.item(id_of(&tree, "big"), None), p.data[0]);
        assert_ne!(coloring.item(id_of(&tree, "a.mov"), None), p.data[0]);
        assert_eq!(coloring.item(id_of(&tree, "small.txt"), None), p.data[1]);
    }

    #[test]
    fn by_type_files_take_their_type_color() {
        let tree = sample();
        let p = ThemeId::Light.palette();
        let coloring = Coloring::new(p, &tree, Tree::ROOT, ColorBy::Type);
        assert_eq!(
            coloring.item(id_of(&tree, "a.mov"), None),
            p.type_color(FileType::Video)
        );
        assert_eq!(
            coloring.item(id_of(&tree, "big"), Some(FileType::Video)),
            p.type_color(FileType::Video)
        );
    }
}
