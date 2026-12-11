//! The treemap: nested rectangles sized by disk usage.

use super::{Hit, MapCache, TreemapLayout, interact, key};
use crate::layout::treemap;
use crate::layout::treemap::{Tile, TileKind};
use crate::scan::{NodeKind, Tree};
use crate::ui::theme::TypeColor as _;
use crate::ui::views::View;
use crate::ui::views::colors::{ColorBy, Coloring};
use crate::ui::{Action, Scan, format, theme};
use eframe::egui::{self, Color32, Mesh, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2, pos2, vec2};
use std::sync::Arc as Shared;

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
        ..
    } = scan;
    let p = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::click());
    let k = key(ui, view, version, rect);
    if cache.treemap.as_ref().is_none_or(|layout| layout.key != k) {
        let tiles = treemap::layout(tree, view.zoom, rect.width() as f64, rect.height() as f64);
        let colors = tile_colors(&tiles, scan.coloring);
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
    let at = |t: &Tile| Rect::from_min_size(rect.min + vec2(t.x, t.y), vec2(t.w, t.h));

    // Big tiles get rounded corners; the rest were put in the mesh.
    painter.add(Shape::mesh(mesh.clone()));
    for (t, &color) in tiles
        .iter()
        .zip(colors)
        .filter(|(t, _)| t.depth > 0 && rounded(t))
    {
        let r = at(t);
        match t.kind {
            TileKind::Dir => {
                painter.rect_filled(r.shrink(1.0), 6, color);
            }
            TileKind::File => {
                painter.rect_filled(r.shrink(1.0), 4, color);
            }
            TileKind::Group => paint_group(&painter, r.shrink(1.0), p),
        }
    }
    for (t, &color) in tiles
        .iter()
        .zip(colors)
        .filter(|(t, _)| t.depth > 0 && t.label.is_some())
    {
        let fill = if t.kind == TileKind::Group {
            p.tm_group
        } else {
            color
        };
        let bin = (t.kind != TileKind::Group)
            .then(|| scan.coloring.bin(t.id))
            .flatten();
        paint_label(&painter, t, at(t), fill, bin, p);
    }

    // Outlines: collected items, the hovered tile, the selected tile.
    let hovered = response
        .hover_pos()
        .and_then(|pos| tile_at(tiles, pos - rect.min.to_vec2()));
    for t in tiles
        .iter()
        .filter(|t| t.kind != TileKind::Group && t.depth > 0 && collected.contains(&t.id))
    {
        painter.rect_stroke(
            at(t).shrink(2.0),
            4,
            Stroke::new(2.0, p.accent),
            egui::StrokeKind::Middle,
        );
    }
    if let Some(t) = hovered.map(|i| &tiles[i]).filter(|t| t.depth > 0) {
        painter.rect_stroke(
            at(t).shrink(1.75),
            4,
            Stroke::new(1.5, p.tm_hover),
            egui::StrokeKind::Middle,
        );
    }
    if let Some(t) = selected_tile(tree, tiles, view) {
        painter.rect_stroke(
            at(t).shrink(2.0),
            4,
            Stroke::new(2.0, p.text),
            egui::StrokeKind::Middle,
        );
        painter.rect_stroke(
            at(t).shrink(4.0),
            2,
            Stroke::new(1.0, p.bg),
            egui::StrokeKind::Middle,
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

fn rounded(t: &Tile) -> bool {
    t.w >= 12.0 && t.h >= 12.0
}

/// The color of each tile. Tiles come parents first, so the folder a tile is in
/// (directly inside the shown folder) is the last such folder seen.
fn tile_colors(tiles: &[Tile], coloring: &Coloring) -> Vec<Color32> {
    let p = coloring.palette;
    let mut branch = None;
    tiles
        .iter()
        .map(|t| {
            if t.depth == 1 && t.kind != TileKind::Group {
                branch = coloring.branch_of_child(t.id);
            }
            match t.kind {
                TileKind::Group => p.tm_group,
                TileKind::Dir => coloring.frame(branch),
                TileKind::File => match (coloring.by(), branch) {
                    (ColorBy::Folder, Some(b)) => coloring.branch_color(b, t.depth as usize),
                    _ => p.type_color(t.file_type),
                },
            }
        })
        .collect()
}

/// One mesh with every tile too small to need rounded corners.
fn treemap_mesh(tiles: &[Tile], colors: &[Color32], origin: Pos2) -> Mesh {
    let mut mesh = Mesh::default();
    for (t, &color) in tiles
        .iter()
        .zip(colors)
        .filter(|(t, _)| t.depth > 0 && !rounded(t))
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

/// "Small items" tiles: gray with diagonal stripes, so they don't rely on color alone.
fn paint_group(painter: &egui::Painter, r: Rect, p: &theme::Palette) {
    painter.rect_filled(r, 3, p.tm_group);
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

/// The tile's name, stenciled in condensed capitals like a bin sign, and its size, in ink
/// readable on `fill`. Tiles directly inside the shown folder lead with their bin plate
/// (in reverse: ink square, number in the tile's color); bin signs add the size in large
/// figures; big file tiles set the name on a backing.
fn paint_label(
    painter: &egui::Painter,
    t: &Tile,
    r: Rect,
    fill: Color32,
    bin: Option<usize>,
    p: &theme::Palette,
) {
    let Some(label) = &t.label else { return };
    let ink = p.ink_on(fill);
    let is_dir = t.kind == TileKind::Dir;
    let sign = t.is_sign();
    let mut at = r.min + vec2(9.0, if sign { 7.0 } else { 5.0 });
    if let Some(bin) = bin.filter(|_| t.depth == 1 && r.width() >= 64.0) {
        let side = if sign { 18.0 } else { 14.0 };
        let plate = Rect::from_min_size(pos2(r.left() + 6.0, at.y), Vec2::splat(side));
        let plate = plate.translate(vec2(0.0, if sign { -1.0 } else { 0.5 }));
        painter.rect_filled(plate, 3, ink);
        painter.text(
            plate.center() + vec2(0.0, 0.5),
            egui::Align2::CENTER_CENTER,
            format!("{:02}", bin + 1),
            theme::condensed((side * 0.66).round()),
            fill,
        );
        at.x = plate.right() + 5.0;
    }
    let max = r.right() - 9.0 - at.x;
    if max < 12.0 {
        return;
    }
    let upper = label.to_uppercase();
    let name_font = theme::condensed(if sign { 15.0 } else { 13.0 });
    let name = crate::ui::widgets::text_line(painter, upper.as_str(), name_font, ink, max);
    let name_width = name.size().x;
    let fits_whole = name.text() == upper;
    if !is_dir && t.depth > 1 && r.height() >= 26.0 {
        let backing = if ink == Color32::WHITE {
            Color32::from_black_alpha(56)
        } else {
            Color32::from_white_alpha(110)
        };
        painter.rect_filled(
            Rect::from_min_size(at - vec2(4.0, 1.0), name.size() + vec2(8.0, 2.0)),
            2,
            backing,
        );
    }
    painter.galley(at, name, ink);
    let size = format::bytes(t.size);
    if sign {
        // The sign: the bin's size in large figures under its name.
        let galley =
            crate::ui::widgets::text_line(painter, size, theme::bold(20.0), ink, r.width() - 18.0);
        painter.galley(r.min + vec2(7.0, 22.0), galley, ink);
    } else if is_dir {
        // The size sits after the name in the header when it fits.
        let muted = ink.gamma_multiply(0.75);
        let galley = painter.layout_no_wrap(size, theme::mono(10.0), muted);
        if fits_whole && name_width + 10.0 + galley.size().x <= max {
            painter.galley(pos2(at.x + name_width + 10.0, r.top() + 7.0), galley, muted);
        }
    } else if r.height() >= 38.0 {
        let big = t.depth == 1 && r.height() >= 64.0 && r.width() >= 96.0;
        let (font, ink) = if big {
            (theme::bold(20.0), ink)
        } else {
            (theme::mono(11.0), ink.gamma_multiply(0.85))
        };
        painter.galley(
            r.min + vec2(9.0, if big { 22.0 } else { 23.0 }),
            crate::ui::widgets::text_line(painter, size, font, ink, r.width() - 18.0),
            ink,
        );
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
            file_type: crate::scan::file_types::FileType::Other,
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
