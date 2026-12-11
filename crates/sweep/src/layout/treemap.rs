//! Treemap layout: turns a folder into nested rectangles sized by disk usage.
//!
//! Uses the "squarified" method by Bruls, Huizing and van Wijk (2000): items
//! are placed in rows, and a row keeps growing only while that makes its
//! rectangles closer to squares. Square-ish rectangles are easier to see and compare.
//!
//! The UI only draws the result, so a layout is limited by screen size, not by
//! how many files exist: items too small to see are merged into one
//! "small items" tile.

use crate::scan::file_types::FileType;
use crate::scan::tree::{NodeId, NodeKind, Tree};

/// Items smaller than this many square pixels are grouped together.
const MIN_TILE_AREA: f64 = 12.0;
/// Space between a folder's edge and its contents, so nesting is visible.
const FOLDER_PADDING: f64 = 1.0;
/// Folders at least this big get a header strip with their name above their contents.
const HEADER_MIN_WIDTH: f64 = 72.0;
const HEADER_MIN_HEIGHT: f64 = 48.0;
const HEADER_HEIGHT: f64 = 20.0;
/// Big folders directly inside the shown folder are the bins: their header is a sign
/// with the bin plate, the name and the size in large figures.
const SIGN_MIN_WIDTH: f64 = 150.0;
const SIGN_MIN_HEIGHT: f64 = 150.0;
const SIGN_HEIGHT: f64 = 46.0;
const HEADER_PADDING: f64 = 3.0;
/// Safety limit on how many tiles one layout can produce.
const MAX_TILES: usize = 150_000;
/// Files at least this big (in pixels) get their name drawn on them.
const LABEL_MIN_WIDTH: f64 = 56.0;
const LABEL_MIN_HEIGHT: f64 = 16.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn area(&self) -> f64 {
        self.w * self.h
    }

    fn inset(&self, by: f64) -> Rect {
        Rect {
            x: self.x + by,
            y: self.y + by,
            w: (self.w - 2.0 * by).max(0.0),
            h: (self.h - 2.0 * by).max(0.0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TileKind {
    Dir,
    File,
    /// Many items too small to draw, shown as one tile.
    Group,
}

/// One rectangle for the UI to draw.
#[derive(Clone, Debug)]
pub struct Tile {
    /// The item this tile shows. For a `Group` tile: the folder the small items are in.
    pub id: NodeId,
    pub kind: TileKind,
    pub file_type: FileType,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// How deep inside the shown folder this is (0 = the folder itself).
    pub depth: u16,
    pub size: u64,
    /// For `Group` tiles: how many items were merged.
    pub count: u32,
    /// The name, only for files and folders big enough to show it.
    pub label: Option<String>,
}

impl Tile {
    /// Whether this folder's header is a bin sign (a big folder directly inside the
    /// shown folder): taller, with room for the size in large figures.
    pub fn is_sign(&self) -> bool {
        self.kind == TileKind::Dir
            && self.depth == 1
            && self.w as f64 >= SIGN_MIN_WIDTH
            && self.h as f64 >= SIGN_MIN_HEIGHT
    }
}

/// Lays out folder `root` in a `width` x `height` area. Parents come before
/// their children in the result, so drawing in order paints children on top.
pub fn layout(tree: &Tree, root: NodeId, width: f64, height: f64) -> Vec<Tile> {
    let mut tiles = Vec::new();
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        w: width,
        h: height,
    };
    layout_node(tree, root, bounds, 0, &mut tiles);
    tiles
}

fn layout_node(tree: &Tree, id: NodeId, rect: Rect, depth: u16, tiles: &mut Vec<Tile>) {
    let node = tree.node(id);
    let kind = if node.kind == NodeKind::Dir {
        TileKind::Dir
    } else {
        TileKind::File
    };
    let mut tile = make_tile(id, kind, node.file_type, rect, depth, node.size, 1);
    if kind == TileKind::File && rect.w >= LABEL_MIN_WIDTH && rect.h >= LABEL_MIN_HEIGHT {
        tile.label = Some(tree.name(id));
    }
    tiles.push(tile);
    if kind != TileKind::Dir || tiles.len() >= MAX_TILES {
        return;
    }

    let inner = if depth == 0 {
        rect
    } else if rect.w >= HEADER_MIN_WIDTH && rect.h >= HEADER_MIN_HEIGHT {
        let header = if tiles.last().unwrap().is_sign() {
            SIGN_HEIGHT
        } else {
            HEADER_HEIGHT
        };
        tiles.last_mut().unwrap().label = Some(tree.name(id));
        Rect {
            x: rect.x + HEADER_PADDING,
            y: rect.y + header,
            w: rect.w - 2.0 * HEADER_PADDING,
            h: rect.h - header - HEADER_PADDING,
        }
    } else {
        rect.inset(FOLDER_PADDING)
    };
    // Children are stored largest first; empty ones take no space.
    let children: Vec<NodeId> = node
        .children
        .iter()
        .copied()
        .filter(|&c| tree.node(c).size > 0)
        .collect();
    let total: u64 = children.iter().map(|&c| tree.node(c).size).sum();
    if total == 0 || inner.area() < MIN_TILE_AREA {
        return;
    }

    // Keep the children big enough to see; merge the rest into one "small items" tile.
    let pixels_per_byte = inner.area() / total as f64;
    let visible = children
        .iter()
        .take_while(|&&c| tree.node(c).size as f64 * pixels_per_byte >= MIN_TILE_AREA)
        .count();
    let small = &children[visible..];

    // `None` stands for the "small items" tile.
    let mut items: Vec<(u64, Option<NodeId>)> = children[..visible]
        .iter()
        .map(|&c| (tree.node(c).size, Some(c)))
        .collect();
    if !small.is_empty() {
        let small_size = small.iter().map(|&c| tree.node(c).size).sum();
        items.push((small_size, None));
        // The group can be bigger than some single items, so sort again.
        items.sort_by_key(|item| std::cmp::Reverse(item.0));
    }

    let sizes: Vec<u64> = items.iter().map(|item| item.0).collect();
    let rects = squarify(&sizes, inner);
    for ((size, child), rect) in items.into_iter().zip(rects) {
        match child {
            Some(child) => layout_node(tree, child, rect, depth + 1, tiles),
            None => {
                let count = small.len() as u32;
                tiles.push(make_tile(
                    id,
                    TileKind::Group,
                    FileType::Other,
                    rect,
                    depth + 1,
                    size,
                    count,
                ));
            }
        }
    }
}

fn make_tile(
    id: NodeId,
    kind: TileKind,
    file_type: FileType,
    r: Rect,
    depth: u16,
    size: u64,
    count: u32,
) -> Tile {
    Tile {
        id,
        kind,
        file_type,
        x: r.x as f32,
        y: r.y as f32,
        w: r.w as f32,
        h: r.h as f32,
        depth,
        size,
        count,
        label: None,
    }
}

/// Splits `bounds` into one rectangle per size, each with an area proportional
/// to its size. `sizes` must be sorted from largest to smallest.
/// The result is in the same order as `sizes`.
pub fn squarify(sizes: &[u64], bounds: Rect) -> Vec<Rect> {
    let mut result = vec![Rect::default(); sizes.len()];
    let total: u64 = sizes.iter().sum();
    if total == 0 || bounds.area() <= 0.0 {
        return result;
    }
    // Zero sizes are at the end (sorted input) and simply get an empty rectangle.
    let count = sizes.iter().take_while(|&&s| s > 0).count();
    let scale = bounds.area() / total as f64;
    let areas: Vec<f64> = sizes[..count].iter().map(|&s| s as f64 * scale).collect();

    let mut remaining = bounds;
    let mut start = 0;
    while start < count {
        // Grow the row while the worst aspect ratio in it keeps improving.
        let side = remaining.w.min(remaining.h);
        let mut end = start + 1;
        let mut row_area = areas[start];
        let mut worst = worst_ratio(areas[start], areas[start], row_area, side);
        while end < count {
            let new_area = row_area + areas[end];
            let new_worst = worst_ratio(areas[start], areas[end], new_area, side);
            if new_worst > worst {
                break;
            }
            row_area = new_area;
            worst = new_worst;
            end += 1;
        }
        remaining = place_row(
            &areas[start..end],
            row_area,
            remaining,
            &mut result[start..end],
        );
        start = end;
    }
    result
}

/// The most stretched aspect ratio (always >= 1) of a row of rectangles laid
/// along a side of length `side`. Because sizes are sorted, the first item is
/// the largest and the last one is the smallest.
fn worst_ratio(largest: f64, smallest: f64, row_area: f64, side: f64) -> f64 {
    let side2 = side * side;
    let row2 = row_area * row_area;
    (side2 * largest / row2).max(row2 / (side2 * smallest))
}

/// Places one row along the shorter side of `space` and returns the space left over.
fn place_row(areas: &[f64], row_area: f64, space: Rect, out: &mut [Rect]) -> Rect {
    if space.w >= space.h {
        // Wide space: the row is a column on the left.
        let thickness = row_area / space.h;
        let mut y = space.y;
        for (area, rect) in areas.iter().zip(out.iter_mut()) {
            let h = area / thickness;
            *rect = Rect {
                x: space.x,
                y,
                w: thickness,
                h,
            };
            y += h;
        }
        Rect {
            x: space.x + thickness,
            w: (space.w - thickness).max(0.0),
            ..space
        }
    } else {
        // Tall space: the row runs along the top.
        let thickness = row_area / space.w;
        let mut x = space.x;
        for (area, rect) in areas.iter().zip(out.iter_mut()) {
            let w = area / thickness;
            *rect = Rect {
                x,
                y: space.y,
                w,
                h: thickness,
            };
            x += w;
        }
        Rect {
            y: space.y + thickness,
            h: (space.h - thickness).max(0.0),
            ..space
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::scanner::ScannedEntry;
    use crate::scan::tree::Flags;
    use std::path::PathBuf;

    const EPS: f64 = 1e-6;

    fn bounds(w: f64, h: f64) -> Rect {
        Rect {
            x: 0.0,
            y: 0.0,
            w,
            h,
        }
    }

    fn aspect(r: &Rect) -> f64 {
        (r.w / r.h).max(r.h / r.w)
    }

    fn overlap(a: &Rect, b: &Rect) -> f64 {
        let w = (a.x + a.w).min(b.x + b.w) - a.x.max(b.x);
        let h = (a.y + a.h).min(b.y + b.h) - a.y.max(b.y);
        w.max(0.0) * h.max(0.0)
    }

    /// Checks every property a correct layout must have.
    fn check_layout(sizes: &[u64], area: Rect) -> Vec<Rect> {
        let rects = squarify(sizes, area);
        let total: u64 = sizes.iter().sum();
        assert_eq!(rects.len(), sizes.len());
        for (rect, &size) in rects.iter().zip(sizes) {
            // area proportional to size
            let expected = size as f64 / total as f64 * area.area();
            assert!(
                (rect.area() - expected).abs() < 1e-6 * area.area(),
                "area {} != {expected}",
                rect.area()
            );
            // inside the bounds
            assert!(rect.x >= area.x - EPS && rect.y >= area.y - EPS);
            assert!(rect.x + rect.w <= area.x + area.w + EPS);
            assert!(rect.y + rect.h <= area.y + area.h + EPS);
        }
        // no two rectangles overlap
        for i in 0..rects.len() {
            for j in i + 1..rects.len() {
                assert!(
                    overlap(&rects[i], &rects[j]) < EPS,
                    "rects {i} and {j} overlap"
                );
            }
        }
        rects
    }

    #[test]
    fn example_from_the_paper() {
        // Bruls et al. lay out 6, 6, 4, 3, 2, 2, 1 in a 6 x 4 rectangle.
        let rects = check_layout(&[6, 6, 4, 3, 2, 2, 1], bounds(6.0, 4.0));
        // The first row is the two 6s, stacked in a column on the left.
        assert_eq!(
            rects[0],
            Rect {
                x: 0.0,
                y: 0.0,
                w: 3.0,
                h: 2.0
            }
        );
        assert_eq!(
            rects[1],
            Rect {
                x: 0.0,
                y: 2.0,
                w: 3.0,
                h: 2.0
            }
        );
        for r in &rects {
            assert!(aspect(r) < 3.0, "too stretched: {r:?}");
        }
    }

    #[test]
    fn equal_sizes_in_a_square_become_squares() {
        let rects = check_layout(&[1, 1, 1, 1], bounds(100.0, 100.0));
        for r in &rects {
            assert!((aspect(r) - 1.0).abs() < EPS);
        }
    }

    #[test]
    fn many_mixed_sizes_stay_reasonably_square() {
        let mut sizes: Vec<u64> = (1..=60).map(|i| (i * i * 37 % 1000 + 1) as u64).collect();
        sizes.sort_by(|a, b| b.cmp(a));
        let rects = check_layout(&sizes, bounds(800.0, 500.0));
        let average: f64 = rects.iter().map(aspect).sum::<f64>() / rects.len() as f64;
        assert!(average < 3.0, "average aspect ratio {average}");
    }

    #[test]
    fn edge_cases_do_not_break() {
        assert!(squarify(&[], bounds(10.0, 10.0)).is_empty());
        assert_eq!(
            squarify(&[0, 0], bounds(10.0, 10.0)),
            vec![Rect::default(); 2]
        );
        assert_eq!(squarify(&[5], bounds(0.0, 10.0)), vec![Rect::default()]);
        assert_eq!(
            check_layout(&[7], bounds(30.0, 20.0))[0],
            bounds(30.0, 20.0)
        );
        // trailing zero sizes get empty rectangles
        let rects = check_layout(&[3, 1, 0], bounds(4.0, 1.0));
        assert_eq!(rects[2].area(), 0.0);
    }

    // ----- Layout of a whole tree -----

    fn file(name: &str, size: u64) -> ScannedEntry {
        ScannedEntry {
            name: name.into(),
            kind: NodeKind::File,
            size,
            file_count: 1,
            modified: 0,
            flags: Flags::default(),
            children: Vec::new(),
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

    #[test]
    fn tiny_items_are_grouped() {
        // One big file and 1000 tiny ones in a 100 x 100 area.
        let mut children = vec![file("big.mov", 1_000_000)];
        children.extend((0..1000).map(|i| file(&format!("tiny{i}.txt"), 10)));
        let tree = Tree::from_scan(PathBuf::from("/x"), dir("root", children));
        let tiles = layout(&tree, Tree::ROOT, 100.0, 100.0);

        assert_eq!(tiles.len(), 3, "root + big file + one group");
        let group = tiles.iter().find(|t| t.kind == TileKind::Group).unwrap();
        assert_eq!(group.count, 1000);
        assert_eq!(group.size, 10_000);
        assert_eq!(group.id, Tree::ROOT);
    }

    #[test]
    fn nested_folders_fit_inside_their_parent() {
        let tree = Tree::from_scan(
            PathBuf::from("/x"),
            dir(
                "root",
                vec![
                    dir("a", vec![file("a1.jpg", 400), file("a2.jpg", 300)]),
                    dir(
                        "b",
                        vec![file("b1.rs", 200), dir("c", vec![file("c1.zip", 100)])],
                    ),
                ],
            ),
        );
        let tiles = layout(&tree, Tree::ROOT, 300.0, 200.0);
        assert_eq!(tiles.len(), tree.nodes.len());
        assert_eq!(tiles[0].id, Tree::ROOT);

        let by_id = |id: NodeId| tiles.iter().find(|t| t.id == id).unwrap();
        for tile in &tiles[1..] {
            let parent = by_id(tree.node(tile.id).parent.unwrap());
            assert!(tile.depth == parent.depth + 1);
            assert!(tile.x >= parent.x && tile.y >= parent.y);
            assert!(tile.x + tile.w <= parent.x + parent.w + 0.001);
            assert!(tile.y + tile.h <= parent.y + parent.h + 0.001);
        }
        // The leaf files get the file type color.
        let c1 = tiles.iter().find(|t| tree.name(t.id) == "c1.zip").unwrap();
        assert_eq!(c1.file_type, FileType::Archive);
    }
}
