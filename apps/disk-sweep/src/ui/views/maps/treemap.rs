//! The treemap: nested rectangles sized by disk usage.

use super::{Hit, MapCache, TreemapLayout, interact, key};
use crate::ui::views::View;
use crate::ui::views::colors::Coloring;
use crate::ui::{Action, Scan, format, theme, widgets};
use eframe::egui::{self, Color32, Mesh, Pos2, Rect, Sense, Shape, Stroke, Ui, pos2, vec2};
use std::sync::Arc as Shared;
use sweep::layout::treemap;
use sweep::layout::treemap::{Tile, TileKind};
use sweep::scan::{NodeKind, Tree};

pub fn treemap(
    ui: &mut Ui,
    scan: Scan,
    view: &View,
    cache: &mut MapCache,
    actions: &mut Vec<Action>,
) {
    let Scan {
        tree,
        version,
        collected,
        suggested,
        ..
    } = scan;
    let p = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::CLICK);
    super::name(&response, "Map", scan, view);
    let k = key(ui, view, version, rect);
    if cache.treemap.as_ref().is_none_or(|layout| layout.key != k) {
        let tiles = treemap::layout(tree, view.zoom, rect.width() as f64, rect.height() as f64);
        let colors = tile_colors(tree, &tiles, scan.coloring);
        let mesh = treemap_mesh(&tiles, &colors, rect.min);
        cache.treemap = Some(TreemapLayout {
            key: k,
            tiles,
            colors,
            mesh: Shared::new(mesh),
        });
    }
    let TreemapLayout {
        tiles,
        colors,
        mesh,
        ..
    } = cache.treemap.as_ref().unwrap();
    let painter = ui.painter_at(rect);
    let is_hidden = |t: &Tile| t.kind != TileKind::Group && tree.node(t.id).flags.hidden_space;
    let at = |t: &Tile| Rect::from_min_size(rect.min + vec2(t.x, t.y), vec2(t.w, t.h));

    // Big tiles get drawn one by one (rounded, with labels); the rest are in the mesh.
    painter.add(Shape::mesh(mesh.clone()));
    for (t, &color) in tiles
        .iter()
        .zip(colors)
        .filter(|(t, _)| t.depth > 0 && !t.is_frame() && big(t))
    {
        let r = at(t).shrink(1.0);
        match t.kind {
            TileKind::Group => paint_group(&painter, r, p),
            _ if is_hidden(t) => widgets::paint_hatch(&painter, r, theme::radius::TILE, p),
            _ => {
                painter.rect_filled(r, theme::radius::TILE, color);
            }
        }
    }
    for (t, &color) in tiles.iter().zip(colors).filter(|(t, _)| t.depth > 0) {
        if t.is_frame() {
            paint_header(&painter, t, at(t), p);
        } else if t.label.is_some() {
            if is_hidden(t) {
                paint_label_ground(&painter, t, at(t).shrink(1.0), p);
            }
            paint_label(&painter, t, at(t).shrink(1.0), color, p);
        }
    }

    // Outlines: items in Cleanup (with a tick in the corner), the hovered tile, the selected one.
    let hovered = response
        .hover_pos()
        .and_then(|pos| tile_at(tiles, pos - rect.min.to_vec2()));
    for t in tiles.iter().filter(|t| {
        t.kind != TileKind::Group
            && t.depth > 0
            && suggested.contains(&t.id)
            && !collected.contains(&t.id)
    }) {
        flows::paint_suggested(
            &painter,
            &flows::rect_points(frame_rect(t, at(t)).shrink(1.5)),
            p,
        );
    }
    for t in tiles
        .iter()
        .filter(|t| t.kind != TileKind::Group && t.depth > 0 && collected.contains(&t.id))
    {
        let r = frame_rect(t, at(t));
        painter.rect_stroke(
            r.shrink(1.0),
            theme::radius::TILE,
            Stroke::new(2.5, p.got),
            egui::StrokeKind::Inside,
        );
        if r.width() >= 24.0 && r.height() >= 24.0 {
            let badge = Rect::from_min_size(r.right_bottom() - vec2(21.0, 21.0), vec2(16.0, 16.0));
            widgets::paint_tick_badge(&painter, badge, p);
        }
    }
    if let Some(t) = hovered.map(|i| &tiles[i]).filter(|t| t.depth > 0) {
        painter.rect_stroke(
            frame_rect(t, at(t)).shrink(1.0),
            theme::radius::TILE,
            Stroke::new(1.5, p.tm_hover),
            egui::StrokeKind::Inside,
        );
    }
    if let Some(t) = selected_tile(tree, tiles, view) {
        let r = frame_rect(t, at(t));
        painter.rect_stroke(
            r,
            theme::radius::TILE,
            Stroke::new(3.0, p.text),
            egui::StrokeKind::Inside,
        );
        painter.rect_stroke(
            r.shrink(3.0),
            theme::radius::TILE,
            Stroke::new(1.0, p.map_bg()),
            egui::StrokeKind::Inside,
        );
    }

    let hit = hovered
        .map(|i| &tiles[i])
        .filter(|t| t.depth > 0)
        .map(|t| Hit {
            id: t.id,
            kind: if t.kind == TileKind::Dir {
                NodeKind::Dir
            } else {
                NodeKind::File
            },
            is_group: t.kind == TileKind::Group,
            count: t.count,
            size: t.size,
            // The folder directly inside the shown folder that the pointer is in.
            zoom_to: tree
                .ancestors(t.id)
                .get(tree.ancestors(view.zoom).len())
                .copied()
                .filter(|&id| tree.node(id).kind == NodeKind::Dir),
        });
    interact(ui, &response, scan, view, cache, hit, actions);
}

/// Tiles big enough to draw one by one, with rounded corners and maybe a label.
fn big(t: &Tile) -> bool {
    t.w >= 12.0 && t.h >= 12.0
}

/// Folders showing their contents leave a gap around them, so groups read apart.
const FRAME_GAP: f32 = 4.0;

/// Where a tile's outline goes: inside its gap for folders showing their contents.
fn frame_rect(t: &Tile, r: Rect) -> Rect {
    if t.is_frame() {
        r.shrink(FRAME_GAP - 2.0)
    } else {
        r
    }
}

/// The color of each tile: solid tiles in their size color, folders showing their
/// contents in the map's own color (they are drawn as a header over their tiles).
fn tile_colors(tree: &Tree, tiles: &[Tile], coloring: &Coloring) -> Vec<Color32> {
    let p = coloring.palette;
    tiles
        .iter()
        .map(|t| match t.kind {
            TileKind::Group => p.tm_group,
            _ if tree.node(t.id).flags.hidden_space => p.tm_group,
            _ if t.is_frame() => p.map_bg(),
            _ => coloring.size(t.size),
        })
        .collect()
}

/// One mesh with every solid tile too small to draw one by one.
fn treemap_mesh(tiles: &[Tile], colors: &[Color32], origin: Pos2) -> Mesh {
    let mut mesh = Mesh::default();
    for (t, &color) in tiles
        .iter()
        .zip(colors)
        .filter(|(t, _)| t.depth > 0 && !t.is_frame() && !big(t))
    {
        let r = Rect::from_min_size(origin + vec2(t.x, t.y), vec2(t.w, t.h));
        let r = if t.w > 4.0 && t.h > 4.0 {
            r.shrink(0.5)
        } else {
            r
        };
        mesh.add_colored_rect(r, color);
    }
    mesh
}

/// "Small items" tiles: quiet, with diagonal stripes, so they don't rely on color alone.
fn paint_group(painter: &egui::Painter, r: Rect, p: &theme::Palette) {
    painter.rect_filled(r, theme::radius::TILE, p.tm_group);
    let clip = painter.with_clip_rect(r.intersect(painter.clip_rect()));
    let mut x = r.left() - r.height();
    while x < r.right() {
        clip.line_segment(
            [pos2(x, r.bottom()), pos2(x + r.height(), r.top())],
            Stroke::new(1.0, p.tm_stripe),
        );
        x += 6.0;
    }
}

/// A folder's header above its tiles: the name in bold, then its size.
fn paint_header(painter: &egui::Painter, t: &Tile, r: Rect, p: &theme::Palette) {
    let Some(label) = &t.label else { return };
    let max = r.width() - 2.0 * FRAME_GAP;
    if max < 16.0 {
        return;
    }
    let at = pos2(r.left() + FRAME_GAP, r.top() + 4.0);
    let name = widgets::text_line(painter, label.as_str(), theme::bold(13.0), p.text, max);
    let name_width = name.size().x;
    let whole = name.text() == label.as_str();
    painter.galley(at, name, p.text);
    let size = painter.layout_no_wrap(format::bytes(t.size), theme::text::small(), p.text_muted);
    if whole && name_width + 5.0 + size.size().x <= max {
        painter.galley(pos2(at.x + name_width + 5.0, at.y), size, p.text_muted);
    }
}

/// The plain ground under the hidden space's name and size, which stripes would cut through.
fn paint_label_ground(painter: &egui::Painter, t: &Tile, r: Rect, p: &theme::Palette) {
    let Some(label) = &t.label else { return };
    let (name_font, size_font, pad) = label_style(r);
    let ink = p.text;
    let max = r.width() - 2.0 * pad.x;
    let name = widgets::text_line(painter, label.as_str(), name_font, ink, max);
    let size = widgets::text_line(painter, format::bytes(t.size), size_font, ink, max);
    let text = vec2(
        name.size().x.max(size.size().x),
        name.size().y + size.size().y,
    );
    let ground = Rect::from_min_size(r.min + pad, text).expand2(vec2(5.0, 3.0));
    painter.rect_filled(ground.intersect(r.shrink(1.0)), 4, p.tm_group);
}

/// How a tile of `r`'s size is labeled: the fonts of its name and size, and the space
/// around them. Large on big tiles.
fn label_style(r: Rect) -> (egui::FontId, egui::FontId, egui::Vec2) {
    if is_large(r) {
        (theme::semibold(15.0), theme::heavy(20.0), vec2(10.0, 8.0))
    } else {
        (theme::medium(12.0), theme::text::caption(), vec2(6.0, 4.0))
    }
}

fn is_large(r: Rect) -> bool {
    r.width() >= 120.0 && r.height() >= 80.0
}

/// A solid tile's name and size, in ink readable on `fill`: large on big tiles.
fn paint_label(painter: &egui::Painter, t: &Tile, r: Rect, fill: Color32, p: &theme::Palette) {
    let Some(label) = &t.label else { return };
    let ink = p.ink_on(fill);
    let (name_font, size_font, pad) = label_style(r);
    let max = r.width() - 2.0 * pad.x;
    if max < 14.0 || r.height() < 16.0 {
        return;
    }
    let at = r.min + pad;
    let name = widgets::text_line(painter, label.as_str(), name_font, ink, max);
    let name_height = name.size().y;
    painter.galley(at, name, ink);
    let size_at = at + vec2(0.0, name_height + if is_large(r) { 0.0 } else { -1.0 });
    let size = widgets::text_line(painter, format::bytes(t.size), size_font, ink, max);
    if size_at.y + size.size().y <= r.bottom() - 2.0 {
        painter.galley(size_at, size, ink);
    }
}

/// The index of the deepest tile under `pos` (relative to the map's corner).
fn tile_at(tiles: &[Tile], pos: Pos2) -> Option<usize> {
    // Children come after their parents, so search from the end.
    tiles
        .iter()
        .rposition(|t| pos.x >= t.x && pos.x < t.x + t.w && pos.y >= t.y && pos.y < t.y + t.h)
}

/// The selected item's tile, or the closest folder above it that has one.
fn selected_tile<'a>(tree: &Tree, tiles: &'a [Tile], view: &View) -> Option<&'a Tile> {
    let selected = view.selected.filter(|&id| tree.contains(id))?;
    tree.ancestors(selected)
        .into_iter()
        .rev()
        .take_while(|&id| id != view.zoom)
        .find_map(|id| {
            tiles
                .iter()
                .find(|t| t.id == id && t.kind != TileKind::Group)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pointer_finds_the_deepest_tile() {
        let tile = |x: f32, w: f32, depth: u16| Tile {
            id: depth as u32,
            kind: TileKind::File,
            file_type: sweep::scan::file_types::FileType::Other,
            x,
            y: 0.0,
            w,
            h: 10.0,
            depth,
            size: 1,
            count: 1,
            label: None,
        };
        let tiles = [tile(0.0, 100.0, 0), tile(10.0, 20.0, 1), tile(12.0, 5.0, 2)];
        assert_eq!(tile_at(&tiles, pos2(13.0, 5.0)), Some(2));
        assert_eq!(tile_at(&tiles, pos2(25.0, 5.0)), Some(1));
        assert_eq!(tile_at(&tiles, pos2(50.0, 5.0)), Some(0));
        assert_eq!(tile_at(&tiles, pos2(150.0, 5.0)), None);
    }
}
