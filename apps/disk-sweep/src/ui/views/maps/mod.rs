//! The two pictures of the shown folder: the treemap and the sunburst.
//!
//! Layouts come from `crate::layout` and are kept until the folder, the data or
//! the size changes. The many small shapes go into one mesh once, so hovering
//! stays fast even with tens of thousands of tiles.

mod sunburst;
mod treemap;

pub use sunburst::sunburst;
pub use treemap::treemap;

use crate::layout::sunburst::Arc;
use crate::layout::treemap::Tile;
use crate::scan::{NodeId, NodeKind};
use crate::ui::theme::ThemeId;
use crate::ui::views::View;
use crate::ui::views::colors::ColorBy;
use crate::ui::{Action, Scan, format, theme};
use eframe::egui::{self, Color32, Mesh, Rect, Response, Ui};
use std::sync::Arc as Shared;

/// Layouts and meshes kept between frames.
#[derive(Default)]
pub struct MapCache {
    treemap: Option<TreemapLayout>,
    sunburst: Option<(Key, Vec<Arc>, Shared<Mesh>)>,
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

/// What a layout depends on: the folder, the data version, the area, and the colors.
pub(super) type Key = (NodeId, u64, [i32; 4], (ThemeId, ColorBy, bool));

pub(super) fn key(ui: &Ui, view: &View, version: u64, rect: Rect) -> Key {
    let area = [
        rect.min.x as i32,
        rect.min.y as i32,
        rect.width() as i32,
        rect.height() as i32,
    ];
    let look = (
        theme::active(ui.ctx()),
        view.color_by,
        ui.visuals().dark_mode,
    );
    (view.zoom, version, area, look)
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
            let kind = if hit.kind == NodeKind::Dir {
                format::plural(tree.node(hit.id).file_count, "file")
            } else {
                theme::type_label(tree.node(hit.id).file_type).to_string()
            };
            (
                tree.name(hit.id),
                format!(
                    "{} · {share} of shown folder · {kind}",
                    format::bytes(hit.size)
                ),
            )
        };
        response.clone().on_hover_ui_at_pointer(|ui| {
            let p = theme::palette(ui.ctx());
            ui.set_max_width(320.0);
            ui.label(egui::RichText::new(title).font(theme::semibold(12.0)));
            ui.label(
                egui::RichText::new(detail)
                    .font(theme::regular(12.0))
                    .color(p.text_muted),
            );
        });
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
