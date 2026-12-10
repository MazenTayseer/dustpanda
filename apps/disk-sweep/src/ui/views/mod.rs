//! What the user is looking at in a finished scan, and the views of it:
//! the folder list and the two maps.

pub mod colors;
pub mod folder_list;
pub mod maps;
mod outline;

use crate::ui::theme::Palette;
use colors::{Branches, ColorBy, Coloring};
use outline::{Outline, Row};
use std::sync::Arc;

use crate::scan::{NodeId, SortBy, Tree, TypeTotal};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
pub enum MapView {
    Treemap,
    #[default]
    Sunburst,
}

/// What the user is looking at in the current scan.
pub struct View {
    /// The folder the map shows, and the folders shown before it (for Back).
    pub zoom: NodeId,
    history: Vec<NodeId>,
    pub selected: Option<NodeId>,
    pub map: MapView,
    pub color_by: ColorBy,
    pub sort: SortBy,
    outline: Outline,
    /// The list rows, rebuilt only when something they depend on changes.
    rows: Vec<Row>,
    rows_key: Option<(u64, u64, SortBy)>,
    outline_changes: u64,
    totals: Option<((NodeId, u64), Vec<TypeTotal>)>,
    branches: Option<((NodeId, u64), Arc<Branches>)>,
    /// Set when the selection changed outside the list, so the list scrolls to it.
    scroll_to_selection: bool,
    list_has_focus: bool,
}

impl Default for View {
    fn default() -> Self {
        View {
            zoom: Tree::ROOT,
            history: Vec::new(),
            selected: None,
            map: MapView::default(),
            color_by: ColorBy::Folder,
            sort: SortBy::Size,
            outline: Outline::new(),
            rows: Vec::new(),
            rows_key: None,
            outline_changes: 0,
            totals: None,
            branches: None,
            scroll_to_selection: false,
            list_has_focus: false,
        }
    }
}

impl View {
    /// A new scan: every id changed, so start again from the top (keeping the map style and colors).
    pub fn reset(&mut self) {
        *self = View {
            map: self.map,
            color_by: self.color_by,
            ..View::default()
        };
    }

    pub fn can_go_back(&self) -> bool {
        !self.history.is_empty()
    }

    pub fn zoom_to(&mut self, id: NodeId) {
        if id != self.zoom {
            self.history.push(self.zoom);
            self.history.truncate(50);
            self.zoom = id;
        }
    }

    pub fn back(&mut self) {
        if let Some(previous) = self.history.pop() {
            self.zoom = previous;
        }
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
        if self.selected.is_some_and(|id| !tree.contains(id)) {
            self.selected = None;
        }
    }

    /// How to color the shown folder's items now.
    pub fn coloring<'a>(
        &mut self,
        tree: &'a Tree,
        version: u64,
        palette: &'static Palette,
    ) -> Coloring<'a> {
        let key = (self.zoom, version);
        if self.branches.as_ref().is_none_or(|(k, _)| *k != key) {
            self.branches = Some((key, Arc::new(colors::branches(tree, self.zoom))));
        }
        let branches = self.branches.as_ref().unwrap().1.clone();
        Coloring::with_branches(palette, tree, self.zoom, self.color_by, branches)
    }

    pub fn type_totals(&mut self, tree: &Tree, version: u64) -> &[TypeTotal] {
        let key = (self.zoom, version);
        if self.totals.as_ref().is_none_or(|(k, _)| *k != key) {
            let mut totals: Vec<TypeTotal> = tree
                .type_totals(self.zoom)
                .into_iter()
                .filter(|t| t.size > 0)
                .collect();
            totals.sort_by_key(|t| std::cmp::Reverse(t.size));
            self.totals = Some((key, totals));
        }
        &self.totals.as_ref().unwrap().1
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
