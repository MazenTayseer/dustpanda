//! The sunburst: the shown folder in the middle, each ring one level deeper.

use super::{Hit, MapCache, interact, key};
use crate::layout::sunburst;
use crate::layout::sunburst::{Arc, ArcKind};
use crate::scan::{NodeKind, Tree};
use crate::ui::theme::TypeColor as _;
use crate::ui::views::View;
use crate::ui::views::colors::ColorBy;
use crate::ui::{Action, Scan, format, theme};
use eframe::egui::{self, Color32, Mesh, Pos2, Sense, Shape, Stroke, Ui, pos2};
use std::f32::consts::TAU;
use std::sync::Arc as Shared;

/// How many rings the sunburst shows around the center.
const RINGS: u16 = 4;
/// The empty center of the sunburst, as a share of its radius.
const HOLE: f32 = 0.27;

pub fn sunburst(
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
    let center = rect.center();
    let radius = (rect.width().min(rect.height()) / 2.0 - 6.0).max(0.0);
    let k = key(ui, view, version, rect);
    if cache.sunburst.as_ref().is_none_or(|(old, _, _)| *old != k) {
        let arcs = sunburst::layout(tree, view.zoom, RINGS);
        let rings = arcs.iter().map(|a| a.depth).max().unwrap_or(1);
        let geometry = Geometry {
            center,
            hole: radius * HOLE,
            ring: radius * (1.0 - HOLE) / rings as f32,
        };
        // Arcs come parents first, so the folder an arc is in (in the first ring) is the last one seen.
        let coloring = scan.coloring;
        let mut mesh = Mesh::default();
        let mut branch = None;
        for arc in &arcs {
            if arc.depth == 1 && arc.kind != ArcKind::Group {
                branch = coloring.branch_of_child(arc.id);
            }
            let color = match (arc.kind, coloring.by(), branch) {
                (ArcKind::Group, ..) => p.tm_group,
                (_, ColorBy::Folder, Some(b)) => coloring.branch_color(b, arc.depth as usize),
                _ => p.type_color(arc.file_type),
            };
            add_arc(&mut mesh, &geometry, arc, color);
        }
        cache.sunburst = Some((k, arcs, Shared::new(mesh)));
    }
    let (_, arcs, mesh) = cache.sunburst.as_ref().unwrap();
    let rings = arcs.iter().map(|a| a.depth).max().unwrap_or(1);
    let g = Geometry {
        center,
        hole: radius * HOLE,
        ring: radius * (1.0 - HOLE) / rings as f32,
    };
    let painter = ui.painter_at(rect);
    painter.add(Shape::mesh(mesh.clone()));

    // Bin plates on the first ring, where there is room, so a bin never depends on color.
    for arc in arcs
        .iter()
        .filter(|a| a.depth == 1 && a.kind != ArcKind::Group)
    {
        let (r0, r1) = g.radii(1);
        let mid = (r0 + r1) / 2.0;
        if (arc.end - arc.start) * TAU * mid < 30.0 || r1 - r0 < 24.0 {
            continue;
        }
        let coloring = scan.coloring;
        let (bin, fill) = match coloring.by() {
            ColorBy::Folder => match coloring.branch_of_child(arc.id) {
                Some(b) => (b % p.data.len(), coloring.branch_color(b, 1)),
                None => continue,
            },
            ColorBy::Type => match theme::type_bin(arc.file_type) {
                Some(b) => (b, p.type_color(arc.file_type)),
                None => continue,
            },
        };
        let plate = egui::Rect::from_center_size(
            g.point((arc.start + arc.end) / 2.0, mid),
            egui::Vec2::splat(18.0),
        );
        // In reverse, as on the treemap: an ink square with the number in the bin's color.
        painter.rect_filled(plate, 3, p.ink_on(fill));
        painter.text(
            plate.center() + egui::vec2(0.0, 0.5),
            egui::Align2::CENTER_CENTER,
            format!("{:02}", bin + 1),
            theme::condensed(12.0),
            fill,
        );
    }

    let hovered = response.hover_pos().and_then(|pos| arc_at(arcs, &g, pos));
    if let Some(i) = hovered {
        let mut overlay = Mesh::default();
        add_arc(&mut overlay, &g, &arcs[i], p.bg.gamma_multiply(0.22));
        painter.add(overlay);
    }
    for arc in arcs
        .iter()
        .filter(|a| a.kind != ArcKind::Group && collected.contains(&a.id))
    {
        painter.add(Shape::closed_line(
            outline(&g, arc),
            Stroke::new(2.0, p.accent),
        ));
    }
    if let Some(arc) = selected_arc(tree, arcs, view) {
        painter.add(Shape::closed_line(
            outline(&g, arc),
            Stroke::new(2.5, p.text),
        ));
    }

    // The center shows the folder's total; clicking it goes up a level.
    let over_center = response
        .hover_pos()
        .is_some_and(|pos| pos.distance(center) < g.hole - 3.0);
    painter.circle(
        center,
        (g.hole - 3.0).max(0.0),
        if over_center && view.zoom != Tree::ROOT {
            p.hover
        } else {
            p.sunk
        },
        Stroke::NONE,
    );
    let (value, unit) = format::split_bytes(tree.node(view.zoom).size);
    let value_galley = painter.layout_no_wrap(value, theme::medium(26.0), p.text);
    let unit_galley =
        painter.layout_no_wrap(format!(" {unit}"), theme::regular(14.0), p.text_muted);
    let width = value_galley.size().x + unit_galley.size().x;
    let left = center.x - width / 2.0;
    let value_width = value_galley.size().x;
    painter.galley(pos2(left, center.y - 22.0), value_galley, p.text);
    painter.galley(
        pos2(left + value_width, center.y - 12.0),
        unit_galley,
        p.text_muted,
    );
    let name = crate::ui::widgets::text_line(
        &painter,
        crate::ui::file_name(&tree.path(view.zoom)),
        theme::regular(12.0),
        p.text_muted,
        g.hole * 1.5,
    );
    painter.galley(
        pos2(center.x - name.size().x / 2.0, center.y + 10.0),
        name,
        p.text_muted,
    );
    if over_center && response.clicked() {
        actions.push(Action::ZoomOut);
    }

    let hit = hovered.map(|i| &arcs[i]).map(|a| Hit {
        id: a.id,
        kind: if a.kind == ArcKind::Dir {
            NodeKind::Dir
        } else {
            NodeKind::File
        },
        is_group: a.kind == ArcKind::Group,
        count: a.count,
        size: a.size,
        zoom_to: (a.kind == ArcKind::Dir).then_some(a.id),
    });
    interact(ui, &response, scan, view, cache, hit, actions);
}

struct Geometry {
    center: Pos2,
    hole: f32,
    ring: f32,
}

impl Geometry {
    fn radii(&self, depth: u16) -> (f32, f32) {
        let inner = self.hole + (depth - 1) as f32 * self.ring;
        (inner + 0.75, inner + self.ring - 0.75)
    }

    /// A point at `fraction` of the circle (0 at the top, clockwise) and `radius`.
    fn point(&self, fraction: f32, radius: f32) -> Pos2 {
        let a = fraction * TAU;
        pos2(
            self.center.x + radius * a.sin(),
            self.center.y - radius * a.cos(),
        )
    }
}

/// How many straight pieces approximate an arc, by its length.
fn steps(arc: &Arc, outer: f32) -> usize {
    (((arc.end - arc.start) * TAU * outer / 4.0).ceil() as usize).clamp(1, 256)
}

/// Adds a ring segment to the mesh, leaving a thin gap to its neighbors.
fn add_arc(mesh: &mut Mesh, g: &Geometry, arc: &Arc, color: Color32) {
    let (r0, r1) = g.radii(arc.depth);
    let gap = (0.6 / r1 / TAU).min((arc.end - arc.start) / 4.0);
    let (start, end) = (arc.start + gap, arc.end - gap);
    let n = steps(arc, r1);
    let base = mesh.vertices.len() as u32;
    for i in 0..=n {
        let f = start + (end - start) * i as f32 / n as f32;
        mesh.colored_vertex(g.point(f, r0), color);
        mesh.colored_vertex(g.point(f, r1), color);
    }
    for i in 0..n as u32 {
        let a = base + 2 * i;
        mesh.add_triangle(a, a + 1, a + 2);
        mesh.add_triangle(a + 1, a + 3, a + 2);
    }
}

fn outline(g: &Geometry, arc: &Arc) -> Vec<Pos2> {
    let (r0, r1) = g.radii(arc.depth);
    let n = steps(arc, r1);
    let along = |r: f32| {
        (0..=n).map(move |i| g.point(arc.start + (arc.end - arc.start) * i as f32 / n as f32, r))
    };
    along(r1)
        .chain(along(r0).collect::<Vec<_>>().into_iter().rev())
        .collect()
}

fn arc_at(arcs: &[Arc], g: &Geometry, pos: Pos2) -> Option<usize> {
    let d = pos - g.center;
    let distance = d.length();
    if distance < g.hole || g.ring <= 0.0 {
        return None;
    }
    let depth = ((distance - g.hole) / g.ring).floor() as u16 + 1;
    let fraction = (d.x.atan2(-d.y) / TAU).rem_euclid(1.0);
    arcs.iter()
        .position(|a| a.depth == depth && fraction >= a.start && fraction < a.end)
}

fn selected_arc<'a>(tree: &Tree, arcs: &'a [Arc], view: &View) -> Option<&'a Arc> {
    let selected = view.selected.filter(|&id| tree.contains(id))?;
    tree.ancestors(selected)
        .into_iter()
        .rev()
        .find_map(|id| arcs.iter().find(|a| a.id == id && a.kind != ArcKind::Group))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arc(depth: u16, start: f32, end: f32) -> Arc {
        Arc {
            id: 1,
            kind: ArcKind::File,
            file_type: crate::scan::file_types::FileType::Other,
            depth,
            start,
            end,
            size: 1,
            count: 1,
        }
    }

    #[test]
    fn the_pointer_finds_the_arc_by_ring_and_angle() {
        let g = Geometry {
            center: pos2(100.0, 100.0),
            hole: 20.0,
            ring: 10.0,
        };
        let arcs = [arc(1, 0.0, 0.5), arc(1, 0.5, 1.0), arc(2, 0.0, 0.25)];
        // Straight up, in the first ring: the start of the first arc.
        assert_eq!(arc_at(&arcs, &g, pos2(100.0, 75.0)), Some(0));
        // To the left (three quarters round), first ring: the second arc.
        assert_eq!(arc_at(&arcs, &g, pos2(75.0, 100.0)), Some(1));
        // To the right, second ring: a quarter round, just past the third arc.
        assert_eq!(arc_at(&arcs, &g, pos2(135.0, 100.0)), None);
        assert_eq!(arc_at(&arcs, &g, pos2(120.0, 70.0)), Some(2));
        // The empty center is not an arc.
        assert_eq!(arc_at(&arcs, &g, pos2(105.0, 100.0)), None);
    }
}
