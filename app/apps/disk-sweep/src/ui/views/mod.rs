//! What the user is looking at in a finished scan, and the views of it:
//! the folder list and the two maps.

pub mod colors;
pub mod folder_list;
pub mod maps;
mod outline;

use crate::ui::theme::Palette;
use colors::Coloring;
use outline::{Outline, Row};

use sweep::scan::{NodeId, SortBy, Tree};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
pub enum MapView {
    /// The map of nested rectangles (saved as "Treemap", its name before).
    Treemap,
    #[default]
    Sunburst,
}

/// What the user is looking at in the current scan.
pub struct View {
    /// The folder the map shows, the folders shown before it (for Back), and those
    /// gone back from (for Forward).
    pub zoom: NodeId,
    history: Vec<NodeId>,
    forward: Vec<NodeId>,
    pub selected: Option<NodeId>,
    pub map: MapView,
    pub sort: SortBy,
    outline: Outline,
    /// The list rows, rebuilt only when something they depend on changes.
    rows: Vec<Row>,
    rows_key: Option<(u64, u64, SortBy)>,
    outline_changes: u64,
    /// Set when the selection changed outside the list, so the list scrolls to it.
    scroll_to_selection: bool,
    list_has_focus: bool,
}

impl Default for View {
    fn default() -> Self {
        View {
            zoom: Tree::ROOT,
            history: Vec::new(),
            forward: Vec::new(),
            selected: None,
            map: MapView::default(),
            sort: SortBy::Size,
            outline: Outline::new(),
            rows: Vec::new(),
            rows_key: None,
            outline_changes: 0,
            scroll_to_selection: false,
            list_has_focus: false,
        }
    }
}

impl View {
    /// A new scan: every id changed, so start again from the top (keeping the map style).
    pub fn reset(&mut self) {
        *self = View {
            map: self.map,
            ..View::default()
        };
    }

    pub fn can_go_back(&self) -> bool {
        !self.history.is_empty()
    }

    pub fn can_go_forward(&self) -> bool {
        !self.forward.is_empty()
    }

    /// Shows `id` in the map, and opens it in the folder list.
    pub fn zoom_to(&mut self, id: NodeId) {
        if id != self.zoom {
            self.history.push(self.zoom);
            if self.history.len() > 50 {
                self.history.remove(0);
            }
            self.forward.clear();
            self.zoom = id;
        }
    }

    pub fn back(&mut self) {
        if let Some(previous) = self.history.pop() {
            self.forward.push(self.zoom);
            self.zoom = previous;
        }
    }

    pub fn forward(&mut self) {
        if let Some(next) = self.forward.pop() {
            self.history.push(self.zoom);
            self.zoom = next;
        }
    }

    /// Opens a folder in the list without moving the map (for opening the shown folder).
    pub fn expand(&mut self, tree: &Tree, id: NodeId) {
        self.outline.reveal(tree, id, self.sort);
        self.outline.expanded.insert(id);
        self.outline_changes += 1;
    }

    pub fn up(&mut self, tree: &Tree) {
        if let Some(parent) = tree.node(self.zoom).parent {
            self.zoom_to(parent);
        }
    }

    /// Selects an item from outside the list (the map): the list opens folders and scrolls to it.
    pub fn select_and_reveal(&mut self, tree: &Tree, id: NodeId) {
        self.selected = Some(id);
        self.outline.reveal(tree, id, self.sort);
        self.outline_changes += 1;
        self.scroll_to_selection = true;
    }

    /// Drops what no longer exists after the data changed (a rescan or a move to the Trash).
    pub fn forget_missing(&mut self, tree: &Tree) {
        if !tree.contains(self.zoom) {
            self.zoom = Tree::ROOT;
        }
        self.history.retain(|&id| tree.contains(id));
        self.forward.retain(|&id| tree.contains(id));
        if self.selected.is_some_and(|id| !tree.contains(id)) {
            self.selected = None;
        }
    }

    /// How to color the scan's items.
    pub fn coloring<'a>(&self, tree: &'a Tree, palette: &'static Palette) -> Coloring<'a> {
        Coloring::new(palette, tree)
    }

    fn rows(&mut self, tree: &Tree, version: u64) -> &[Row] {
        let key = (version, self.outline_changes, self.sort);
        if self.rows_key != Some(key) {
            self.rows = self.outline.rows(tree, self.sort);
            self.rows_key = Some(key);
        }
        &self.rows
    }
}
