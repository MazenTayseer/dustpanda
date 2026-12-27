//! The two pictures of the shown folder: the treemap and the sunburst.
//!
//! Layouts come from `sweep::layout` and are kept until the folder, the data or
//! the size changes. The many small shapes go into one mesh once, so hovering
//! stays fast even with tens of thousands of tiles.

mod sunburst;
mod treemap;

pub use sunburst::sunburst;
pub use treemap::treemap;

use crate::ui::theme::ThemeId;
use crate::ui::views::View;
use crate::ui::{Action, Scan, format, theme, widgets};
use eframe::egui::{self, Color32, Mesh, Rect, Response, Ui};
use std::sync::Arc as Shared;
use sweep::layout::sunburst::Arc;
use sweep::layout::treemap::Tile;
use sweep::scan::{NodeId, NodeKind, Tree};

/// Layouts and meshes kept between frames.
#[derive(Default)]
pub struct MapCache {
    treemap: Option<TreemapLayout>,
    sunburst: Option<(Key, Vec<Arc>, Shared<Mesh>)>,
    /// The folder the sunburst showed last, to notice a zoom and play it.
    sunburst_zoom: Option<NodeId>,
    sunburst_motion: Option<sunburst::Motion>,
    /// The item a right-click menu is open for.
    menu_target: Option<NodeId>,
}

/// A treemap ready to draw: its tiles, their colors, and the small tiles as one mesh.
pub(super) struct TreemapLayout {
    pub key: Key,
    pub tiles: Vec<Tile>,
    pub colors: Vec<Color32>,
    pub mesh: Shared<Mesh>,
}

/// What a layout depends on: the folder, the data version, the area, and the theme.
pub(super) type Key = (NodeId, u64, [i32; 4], ThemeId);

pub(super) fn key(ui: &Ui, view: &View, version: u64, rect: Rect) -> Key {
    let area = [
        rect.min.x as i32,
        rect.min.y as i32,
        rect.width() as i32,
        rect.height() as i32,
    ];
    (view.zoom, version, area, theme::active(ui.ctx()))
}

/// Names a map for screen readers: what it shows, and the largest items in it.
pub(super) fn name(response: &Response, kind: &str, scan: Scan, view: &View) {
    let tree = scan.tree;
    let folder = tree.node(view.zoom);
    let largest = kit::a11y::largest(
        folder
            .children
            .iter()
            .map(|&id| (tree.name(id), tree.node(id).size)),
        folder.children.len(),
    );
    let (name, size) = (scan.name(view.zoom), format::bytes(folder.size));
    kit::a11y::name_chart(response, format!("{kind} of {name}, {size}: {largest}"));
}

/// The tile or arc under the pointer.
pub(super) struct Hit {
    id: NodeId,
    kind: NodeKind,
    is_group: bool,
    count: u32,
    size: u64,
    /// The folder a double-click shows in the map.
    zoom_to: Option<NodeId>,
}

/// Common handling for both maps: hover tooltip, select, zoom, right-click menu, Esc to go up.
pub(super) fn interact(
    ui: &Ui,
    response: &Response,
    scan: Scan,
    view: &View,
    cache: &mut MapCache,
    hit: Option<Hit>,
    actions: &mut Vec<Action>,
) {
    let tree = scan.tree;
    if let Some(hit) = &hit {
        let shown = tree.node(view.zoom).size.max(1);
        let share = format::percent(hit.size as f64 * 100.0 / shown as f64);
        let (title, detail) = if hit.is_group {
            (
                format::plural(hit.count as u64, "small item"),
                format!(
                    "{} · {share} of shown folder · in {}",
                    format::bytes(hit.size),
                    tree.name(hit.id)
                ),
            )
        } else {
            let kind = if tree.node(hit.id).flags.hidden_space {
                "Not in any folder".to_string()
            } else if hit.kind == NodeKind::Dir {
                format::plural(tree.node(hit.id).file_count, "file")
            } else {
                "File".to_string()
            };
            (
                tree.name(hit.id),
                format!(
                    "{} · {share} of shown folder · {kind}",
                    format::bytes(hit.size)
                ),
            )
        };
        let hand = egui::CursorIcon::PointingHand;
        response
            .clone()
            .on_hover_cursor(hand)
            .on_hover_ui_at_pointer(|ui| {
                let p = theme::palette(ui.ctx());
                ui.set_max_width(320.0);
                ui.label(egui::RichText::new(title).font(theme::text::caption_strong()));
                ui.label(
                    egui::RichText::new(detail)
                        .font(theme::text::caption())
                        .color(p.text_muted),
                );
            });
        // A "small items" tile stands for several, and its id is their folder's.
        let real = !hit.is_group && !tree.node(hit.id).flags.hidden_space;
        let can_gather = real && hit.id != Tree::ROOT;
        if widgets::command_clicked(response) && can_gather {
            actions.push(Action::ToggleCleanup(hit.id));
            return;
        }
        if response.clicked() || response.secondary_clicked() {
            actions.push(Action::Select(hit.id));
        }
        if response.secondary_clicked() {
            cache.menu_target = Some(hit.id);
        }
    }
    if response.double_clicked()
        && let Some(id) = hit.as_ref().and_then(|h| h.zoom_to)
    {
        actions.push(Action::ShowInMap(id));
    }
    if response.hovered() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        actions.push(Action::ZoomOut);
    }
    if let Some(target) = cache.menu_target.filter(|&id| tree.contains(id)) {
        crate::ui::cleanup::context_menu(response, scan, target, actions);
    }
}
