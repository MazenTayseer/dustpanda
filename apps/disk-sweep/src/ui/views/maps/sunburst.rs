//! The sunburst: the shown folder in the middle, each ring one level deeper, and beside
//! it a ranked list of what the folder holds.
//!
//! Pointing at a ring or a row focuses that branch: the rest of the circle fades, the
//! center shows the branch's total, and its arcs carry their names, kept level.

use super::{Hit, MapCache, interact, key};
use crate::ui::views::View;
use crate::ui::widgets::icons::{self, Icon};
use crate::ui::{Action, Scan, format, theme, widgets};
use eframe::egui::{
    self, Color32, CornerRadius, Mesh, Pos2, Rect, Sense, Shape, Stroke, Ui, pos2, vec2,
};
use std::f32::consts::TAU;
use std::sync::Arc as Shared;
use sweep::layout::sunburst;
use sweep::layout::sunburst::{Arc, ArcKind};
use sweep::scan::{NodeId, NodeKind, Tree};

/// How many rings the sunburst shows around the center.
const RINGS: u16 = 3;
/// The empty center of the sunburst, as a share of its radius.
const HOLE: f32 = 0.3;
/// The ranked list beside the sunburst, when the map is wide enough for both.
const LIST_WIDTH: f32 = 272.0;
const LIST_MIN_MAP_WIDTH: f32 = 640.0;
const ROW_HEIGHT: f32 = 46.0;
const LIST_HEADER: f32 = 30.0;
const LIST_FOOTER: f32 = 44.0;
/// How strongly the rest of the circle fades while a branch is in focus.
const FADE: f32 = 0.68;
/// How long opening a folder or going up takes to play.
const MOTION_SECS: f32 = 0.32;

/// A zoom in progress: when it started, and where the folder that is opened (or left)
/// sits in the outer of the two circles, as fractions of the full turn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Motion {
    start: f64,
    from: (f32, f32),
    opening: bool,
}

impl Motion {
    /// Where the arc edge at `f` in the new circle is drawn, `u` of the way through.
    fn angle(&self, f: f32, u: f32) -> f32 {
        let (s, e) = self.from;
        let begin = if self.opening {
            // The new circle starts squeezed into the arc that was opened.
            s + f * (e - s)
        } else {
            // The new circle starts with the folder that was left filling the turn.
            ((f - s) / (e - s).max(1e-6)).clamp(0.0, 1.0)
        };
        begin + (f - begin) * u
    }
}

/// The branch in focus: a top-level arc and its angles.
#[derive(Clone, Copy)]
struct Focus {
    id: NodeId,
    kind: ArcKind,
    start: f32,
    end: f32,
    size: u64,
    count: u32,
}

impl Focus {
    fn of(arc: &Arc) -> Self {
        Focus {
            id: arc.id,
            kind: arc.kind,
            start: arc.start,
            end: arc.end,
            size: arc.size,
            count: arc.count,
        }
    }

    fn holds(&self, arc: &Arc) -> bool {
        arc.start >= self.start - 1e-5 && arc.end <= self.end + 1e-5
    }
}

/// One row of the list: an item in the shown folder, or the rest of them together.
struct Row {
    /// `None` for the row that sums up the smaller items left over.
    id: Option<NodeId>,
    kind: NodeKind,
    name: String,
    size: u64,
}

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
        suggested,
        ..
    } = scan;
    let p = theme::palette(ui.ctx());
    let (full, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
    let (rect, list_rect) = if full.width() >= LIST_MIN_MAP_WIDTH && full.height() >= 200.0 {
        let split = full.max.x - LIST_WIDTH;
        (
            Rect::from_min_max(full.min, pos2(split - 8.0, full.max.y)),
            Some(Rect::from_min_max(pos2(split, full.min.y), full.max).shrink2(vec2(6.0, 10.0))),
        )
    } else {
        (full, None)
    };
    let response = ui.interact(rect, ui.scope_id().with("sunburst"), Sense::CLICK);
    super::name(&response, "Sunburst", scan, view);
    let center = rect.center();
    let radius = (rect.width().min(rect.height()) / 2.0 - 6.0).max(0.0);
    let k = key(ui, view, version, full);
    let now = ui.input(|i| i.time);
    if cache.sunburst_zoom != Some(view.zoom) {
        let animate = ui.style().animation_time > 0.0;
        cache.sunburst_motion = cache
            .sunburst_zoom
            .filter(|&old| animate && tree.contains(old))
            .and_then(|old| start_motion(tree, old, view.zoom, now));
        cache.sunburst_zoom = Some(view.zoom);
    }
    // How far the zoom has played, eased to slow down at the end; `None` when still.
    let motion = cache.sunburst_motion.and_then(|m| {
        let t = ((now - m.start) as f32 / MOTION_SECS).clamp(0.0, 1.0);
        (t < 1.0).then(|| (m, 1.0 - (1.0 - t).powi(3)))
    });
    if motion.is_none() {
        cache.sunburst_motion = None;
    }
    if cache.sunburst.as_ref().is_none_or(|(old, _, _)| *old != k) {
        let arcs = sunburst::layout(tree, view.zoom, RINGS);
        let rings = arcs.iter().map(|a| a.depth).max().unwrap_or(1);
        let geometry = Geometry {
            center,
            hole: radius * HOLE,
            ring: radius * (1.0 - HOLE) / rings as f32,
        };
        let mut mesh = Mesh::default();
        for arc in &arcs {
            add_arc(&mut mesh, &geometry, arc, arc_color(arc, scan, p));
            if is_hidden(tree, arc) {
                add_stripes(&mut mesh, &geometry, arc, p.tm_stripe);
            }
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

    // The list first, so a row under the pointer can set the focus.
    let rows = list_rect.map(|r| list_rows(tree, view.zoom, max_rows(r)));
    let row_hits: Vec<(Rect, egui::Response)> = match (&rows, list_rect) {
        (Some(rows), Some(list)) => rows
            .iter()
            .enumerate()
            .map(|(i, row)| {
                let r = Rect::from_min_size(
                    pos2(list.min.x, list.min.y + LIST_HEADER + i as f32 * ROW_HEIGHT),
                    vec2(list.width(), ROW_HEIGHT - 2.0),
                );
                let sense = if row.id.is_some() {
                    Sense::click()
                } else {
                    Sense::hover()
                };
                let hit = ui.interact(r, ui.scope_id().with(("sunburst-row", i)), sense);
                if let Some(id) = row.id {
                    let name = format!("{}, {}", tree.name(id), format::bytes(tree.node(id).size));
                    hit.widget_info(|| {
                        let selected = view.selected == Some(id);
                        egui::WidgetInfo::selected(egui::Role::ListItem, true, selected, &name)
                    });
                }
                (r, hit)
            })
            .collect(),
        _ => Vec::new(),
    };

    let still = motion.is_none();
    let hovered = response
        .hover_pos()
        .filter(|_| still)
        .and_then(|pos| arc_at(arcs, &g, pos));
    let focus = hovered
        .map(|i| top_arc(arcs, &arcs[i]))
        .or_else(|| {
            let rows = rows.as_ref()?;
            let (i, _) = row_hits
                .iter()
                .enumerate()
                .find(|(_, (_, r))| r.hovered())?;
            let id = rows[i].id?;
            arcs.iter()
                .find(|a| a.depth == 1 && a.id == id && a.kind != ArcKind::Group)
        })
        .map(Focus::of)
        .filter(|_| still);

    let painter = ui.painter_at(rect);
    if let Some((m, u)) = motion {
        let mut moving = Mesh::default();
        for arc in arcs {
            let mut a = arc.clone();
            a.start = m.angle(arc.start, u);
            a.end = m.angle(arc.end, u);
            add_arc(&mut moving, &g, &a, arc_color(arc, scan, p));
        }
        painter.add(moving);
        ui.ctx().request_repaint();
    } else {
        painter.add(Shape::mesh(mesh.clone()));
    }
    if let Some(f) = focus {
        // Fade everything outside the branch with one sector over the rest of the circle.
        let mut fade = Mesh::default();
        add_sector(
            &mut fade,
            &g,
            g.hole,
            g.hole + rings as f32 * g.ring,
            f.end,
            f.start + 1.0,
            p.map_bg().gamma_multiply(FADE),
        );
        painter.add(fade);
    }
    if let Some(i) = hovered {
        let mut overlay = Mesh::default();
        add_arc(&mut overlay, &g, &arcs[i], p.bg.gamma_multiply(0.22));
        painter.add(overlay);
    }

    for arc in arcs.iter().filter(|a| {
        still
            && a.kind != ArcKind::Group
            && suggested.contains(&a.id)
            && !collected.contains(&a.id)
            && focus.is_none_or(|f| f.holds(a))
    }) {
        flows::paint_suggested(&painter, &outline(&g, arc), p);
    }
    for arc in arcs.iter().filter(|a| {
        still
            && a.kind != ArcKind::Group
            && collected.contains(&a.id)
            && focus.is_none_or(|f| f.holds(a))
    }) {
        painter.add(Shape::closed_line(
            outline(&g, arc),
            Stroke::new(2.5, p.got),
        ));
        // The tick, as on the map, at the arc's outer end where there is room.
        let (r0, r1) = g.radii(arc.depth);
        let mid = (arc.start + arc.end) / 2.0;
        if (arc.end - arc.start) * TAU * r1 >= 26.0 && r1 - r0 >= 22.0 {
            let at = g.point(mid, r1 - 12.0);
            widgets::paint_tick_badge(
                &painter,
                egui::Rect::from_center_size(at, egui::Vec2::splat(14.0)),
                p,
            );
        }
    }
    if let Some(f) = focus
        && let Some(arc) = arcs
            .iter()
            .find(|a| a.depth == 1 && a.id == f.id && a.kind == f.kind)
    {
        painter.add(Shape::closed_line(
            outline(&g, arc),
            Stroke::new(2.5, p.text),
        ));
    }
    if still && let Some(arc) = selected_arc(tree, arcs, view) {
        painter.add(Shape::closed_line(
            outline(&g, arc),
            Stroke::new(3.0, p.text),
        ));
    }

    // The center shows the folder's total, or the branch in focus; clicking it goes up.
    let over_center = response
        .hover_pos()
        .is_some_and(|pos| pos.distance(center) < g.hole - 3.0);
    painter.circle(
        center,
        (g.hole - 3.0).max(0.0),
        if over_center && view.zoom != Tree::ROOT {
            p.hover
        } else {
            p.map_bg()
        },
        Stroke::NONE,
    );
    // Level names: in the branch in focus, or on the first ring when nothing is.
    for arc in arcs.iter().filter(|a| still && a.kind != ArcKind::Group) {
        let show = match focus {
            Some(f) => f.holds(arc),
            None => arc.depth == 1,
        };
        if show {
            paint_label(&painter, &g, arc, tree, arc_color(arc, scan, p), p);
        }
    }

    let folder_name = scan.name(view.zoom);
    let shown = tree.node(view.zoom).size;
    let big = theme::heavy((g.hole * 0.3).clamp(16.0, 28.0));
    match focus {
        Some(f) => {
            let name = focus_name(tree, &f);
            let (value, unit) = format::split_bytes(f.size);
            let total = painter.layout_no_wrap(format!("{value} {unit}"), big, p.text);
            let h = total.size().y;
            let title = widgets::text_line(
                &painter,
                name,
                theme::text::small_strong(),
                p.text_muted,
                g.hole * 1.6,
            );
            let share = format!(
                "{} of {folder_name}",
                format::percent(f.size as f64 * 100.0 / shown.max(1) as f64)
            );
            let note = widgets::text_line(
                &painter,
                share,
                theme::text::caption(),
                p.text_muted,
                g.hole * 1.6,
            );
            let top = center.y - h / 2.0;
            painter.galley(
                pos2(center.x - title.size().x / 2.0, top - title.size().y - 1.0),
                title,
                p.text_muted,
            );
            painter.galley(pos2(center.x - total.size().x / 2.0, top), total, p.text);
            painter.galley(
                pos2(center.x - note.size().x / 2.0, top + h + 2.0),
                note,
                p.text_muted,
            );
        }
        None => {
            let (value, unit) = format::split_bytes(shown);
            // One line: "306 GB", then the folder's name under it.
            let total = painter.layout_no_wrap(format!("{value} {unit}"), big, p.text);
            let total_height = total.size().y;
            painter.galley(
                pos2(
                    center.x - total.size().x / 2.0,
                    center.y - total_height + 4.0,
                ),
                total,
                p.text,
            );
            let name = widgets::text_line(
                &painter,
                folder_name.clone(),
                theme::text::small(),
                p.text_muted,
                g.hole * 1.5,
            );
            painter.galley(
                pos2(center.x - name.size().x / 2.0, center.y + 6.0),
                name,
                p.text_muted,
            );
        }
    }
    if over_center && view.zoom != Tree::ROOT {
        let response = response
            .clone()
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if response.clicked() && !widgets::command_clicked(&response) {
            actions.push(Action::ZoomOut);
        }
    }

    if let (Some(rows), Some(list)) = (&rows, list_rect) {
        paint_list(
            ui,
            list,
            rows,
            &row_hits,
            tree,
            view,
            scan,
            focus,
            &folder_name,
            p,
        );
        for (row, (_, hit)) in rows.iter().zip(&row_hits) {
            let Some(id) = row.id else { continue };
            let hit = hit.clone().on_hover_cursor(egui::CursorIcon::PointingHand);
            if widgets::command_clicked(&hit) {
                actions.push(Action::ToggleCleanup(id));
                continue;
            }
            if hit.clicked() {
                actions.push(Action::Select(id));
            }
            if hit.double_clicked() && row.kind == NodeKind::Dir {
                actions.push(Action::ShowInMap(id));
            }
        }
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

/// The zoom from folder `old` to folder `new`, when one holds the other.
fn start_motion(tree: &Tree, old: NodeId, new: NodeId, now: f64) -> Option<Motion> {
    let (from, opening) = if let Some(r) = range_in(tree, old, new) {
        (r, true)
    } else {
        (range_in(tree, new, old)?, false)
    };
    // A sliver too thin to see grow from would only flash.
    (from.1 - from.0 > 1e-4).then_some(Motion {
        start: now,
        from,
        opening,
    })
}

/// Where `node` sits in the sunburst of `root`, as fractions of the full turn; `None`
/// when `root` does not hold it. Children are laid out largest first, as stored.
fn range_in(tree: &Tree, root: NodeId, node: NodeId) -> Option<(f32, f32)> {
    if root == node {
        return None;
    }
    let mut path = vec![node];
    let mut at = node;
    while at != root {
        at = tree.node(at).parent?;
        path.push(at);
    }
    path.reverse();
    let (mut start, mut end) = (0.0f64, 1.0f64);
    for pair in path.windows(2) {
        let (parent, child) = (tree.node(pair[0]), pair[1]);
        if parent.size == 0 {
            return None;
        }
        let before: u64 = parent
            .children
            .iter()
            .take_while(|&&c| c != child)
            .map(|&c| tree.node(c).size)
            .sum();
        let span = end - start;
        start += span * before as f64 / parent.size as f64;
        end = start + span * tree.node(child).size as f64 / parent.size as f64;
    }
    Some((start as f32, end as f32))
}

/// The first-ring arc that `arc` sits under (itself, on the first ring).
fn top_arc<'a>(arcs: &'a [Arc], arc: &'a Arc) -> &'a Arc {
    let mid = (arc.start + arc.end) / 2.0;
    arcs.iter()
        .find(|a| a.depth == 1 && a.start <= mid && mid < a.end)
        .unwrap_or(arc)
}

fn focus_name(tree: &Tree, f: &Focus) -> String {
    if f.kind == ArcKind::Group {
        format::plural(f.count as u64, "small item")
    } else {
        tree.name(f.id).to_string()
    }
}

/// How many rows fit in the list.
fn max_rows(list: Rect) -> usize {
    (((list.height() - LIST_HEADER - LIST_FOOTER) / ROW_HEIGHT).floor() as usize).max(1)
}

/// What the shown folder holds, largest first; past `max`, the rest share one row.
fn list_rows(tree: &Tree, folder: NodeId, max: usize) -> Vec<Row> {
    let children: Vec<NodeId> = tree
        .node(folder)
        .children
        .iter()
        .copied()
        .filter(|&c| tree.node(c).size > 0)
        .collect();
    let row = |id: NodeId| {
        let n = tree.node(id);
        Row {
            id: Some(id),
            kind: n.kind,
            name: tree.name(id).to_string(),
            size: n.size,
        }
    };
    if children.len() <= max {
        return children.into_iter().map(row).collect();
    }
    let keep = max.saturating_sub(1);
    let rest = &children[keep..];
    let mut rows: Vec<Row> = children[..keep].iter().copied().map(row).collect();
    rows.push(Row {
        id: None,
        kind: NodeKind::File,
        name: format::plural(rest.len() as u64, "smaller item"),
        size: rest.iter().map(|&c| tree.node(c).size).sum(),
    });
    rows
}

#[allow(clippy::too_many_arguments)]
fn paint_list(
    ui: &Ui,
    list: Rect,
    rows: &[Row],
    hits: &[(Rect, egui::Response)],
    tree: &Tree,
    view: &View,
    scan: Scan,
    focus: Option<Focus>,
    folder_name: &str,
    p: &theme::Palette,
) {
    let painter = ui.painter_at(list.expand(2.0));
    let pad = 10.0;
    let count = tree
        .node(view.zoom)
        .children
        .iter()
        .filter(|&&c| tree.node(c).size > 0)
        .count();
    let items = painter.layout_no_wrap(
        format::plural(count as u64, "item"),
        theme::text::caption(),
        p.text_muted,
    );
    let head_y = list.min.y + 4.0;
    let items_w = items.size().x;
    painter.galley(
        pos2(list.max.x - pad - items_w, head_y + 1.0),
        items,
        p.text_muted,
    );
    let title = widgets::text_line(
        &painter,
        format!("In {folder_name}"),
        theme::text::small_strong(),
        p.text_muted,
        list.width() - 2.0 * pad - items_w - 8.0,
    );
    painter.galley(pos2(list.min.x + pad, head_y), title, p.text_muted);

    let biggest = rows.iter().map(|r| r.size).max().unwrap_or(1).max(1);
    let shown = tree.node(view.zoom).size.max(1);
    for (row, (r, hit)) in rows.iter().zip(hits) {
        let focused = focus.is_some_and(|f| row.id == Some(f.id) && f.kind != ArcKind::Group);
        if focused {
            painter.rect_filled(*r, CornerRadius::same(8), p.selection);
        } else if hit.hovered() && row.id.is_some() {
            painter.rect_filled(*r, CornerRadius::same(8), p.hover);
        }
        let line = r.min.y + 15.0;
        let mark = Rect::from_center_size(pos2(r.min.x + pad + 8.0, line), vec2(16.0, 16.0));
        match row.id {
            Some(_) if row.kind == NodeKind::Dir => {
                icons::paint(&painter, mark, Icon::Folder, p.text)
            }
            Some(id) if tree.node(id).flags.hidden_space => widgets::paint_hatch_swatch(
                &painter,
                Rect::from_center_size(mark.center(), vec2(12.0, 12.0)),
                p,
            ),
            Some(id) => widgets::paint_swatch(
                &painter,
                Rect::from_center_size(mark.center(), vec2(10.0, 10.0)),
                scan.coloring.item(id),
                p,
            ),
            None => widgets::paint_swatch(
                &painter,
                Rect::from_center_size(mark.center(), vec2(10.0, 10.0)),
                p.tm_group,
                p,
            ),
        }
        let size = painter.layout_no_wrap(format::bytes(row.size), theme::text::strong(), p.text);
        let size_w = size.size().x;
        let right = r.max.x - pad;
        painter.galley(
            pos2(right - size_w, line - size.size().y / 2.0),
            size,
            p.text,
        );
        let pct = painter.layout_no_wrap(
            format::percent(row.size as f64 * 100.0 / shown as f64),
            theme::text::small(),
            p.text_muted,
        );
        let pct_x = right - size_w.max(62.0) - 10.0 - pct.size().x;
        painter.galley(pos2(pct_x, line - pct.size().y / 2.0), pct, p.text_muted);
        let name_x = mark.max.x + 8.0;
        let name = widgets::text_line(
            &painter,
            row.name.clone(),
            if focused {
                theme::bold(14.0)
            } else {
                theme::text::strong()
            },
            p.text,
            (pct_x - 8.0 - name_x).max(10.0),
        );
        painter.galley(pos2(name_x, line - name.size().y / 2.0), name, p.text);
        // A bar for its share, against the biggest item.
        let bar = Rect::from_min_max(pos2(name_x, r.min.y + 31.0), pos2(right, r.min.y + 35.0));
        painter.rect_filled(bar, CornerRadius::same(2), p.track);
        let w = (bar.width() * row.size as f32 / biggest as f32).max(3.0);
        let fill = if focused {
            p.text
        } else {
            p.text.gamma_multiply(0.55)
        };
        painter.rect_filled(
            Rect::from_min_size(bar.min, vec2(w, bar.height())),
            CornerRadius::same(2),
            fill,
        );
    }

    let hint = painter.layout(
        "Point at a ring or a row to follow it. Double-click a folder to open it.".into(),
        theme::text::caption(),
        p.text_muted,
        list.width() - 2.0 * pad,
    );
    let hint_y = list.max.y - hint.size().y;
    if hint_y > list.min.y + LIST_HEADER + rows.len() as f32 * ROW_HEIGHT {
        painter.galley(pos2(list.min.x + pad, hint_y), hint, p.text_muted);
    }
}

/// Files, and folders on the outer ring (whose insides aren't drawn), in their size color;
/// the folders inside in quiet rings, a shade per level.
fn arc_color(arc: &Arc, scan: Scan, p: &theme::Palette) -> Color32 {
    match arc.kind {
        ArcKind::Group => p.tm_group,
        _ if is_hidden(scan.tree, arc) => p.tm_group,
        _ if in_size_color(arc) => scan.coloring.size(arc.size),
        _ => p.folder_ring[(arc.depth as usize).saturating_sub(1).min(2)],
    }
}

/// Whether the arc stands for space in use that is in no folder.
fn is_hidden(tree: &Tree, arc: &Arc) -> bool {
    arc.kind != ArcKind::Group && tree.node(arc.id).flags.hidden_space
}

/// Slanted stripes across an arc, as on the map's tile for the hidden space.
fn add_stripes(mesh: &mut Mesh, g: &Geometry, arc: &Arc, color: Color32) {
    let (r0, r1) = g.radii(arc.depth);
    // A stripe is 4 wide, one every 12, and leans by the ring's own width.
    let turn = |points: f32| points / (r1 * TAU);
    let (step, wide, lean) = (turn(12.0), turn(4.0), turn(r1 - r0));
    let inside = |f: f32| f.clamp(arc.start, arc.end);
    let mut at = arc.start - lean;
    while at < arc.end {
        let base = mesh.vertices.len() as u32;
        // Cut where it would leave the arc: each corner moves along the stripe's side.
        for from in [at, at + wide] {
            for f in [inside(from), inside(from + lean)] {
                let r = r0 + (r1 - r0) * ((f - from) / lean).clamp(0.0, 1.0);
                mesh.colored_vertex(g.point(f, r), color);
            }
        }
        mesh.add_triangle(base, base + 1, base + 2);
        mesh.add_triangle(base + 1, base + 3, base + 2);
        at += step;
    }
}

/// Whether the arc shows its size color: a file, or a folder on the outer ring, which
/// stands for everything in it.
fn in_size_color(arc: &Arc) -> bool {
    match arc.kind {
        ArcKind::File => true,
        ArcKind::Dir => arc.depth >= RINGS,
        ArcKind::Group => false,
    }
}

/// The arc's name, level and centered, with its size under it when there is room: only
/// when the whole label fits inside the arc, so nothing is cut off or turned.
fn paint_label(
    painter: &egui::Painter,
    g: &Geometry,
    arc: &Arc,
    tree: &Tree,
    fill: Color32,
    p: &theme::Palette,
) {
    let (r0, r1) = g.radii(arc.depth);
    let at = g.point((arc.start + arc.end) / 2.0, (r0 + r1) / 2.0);
    let ink = if arc.kind == ArcKind::Dir && !in_size_color(arc) {
        p.text
    } else {
        p.ink_on(fill)
    };
    let name = painter.layout_no_wrap(tree.name(arc.id).to_string(), theme::bold(12.0), ink);
    let size = painter.layout_no_wrap(format::bytes(arc.size), theme::medium(11.5), ink);
    let both = vec2(
        name.size().x.max(size.size().x),
        name.size().y + size.size().y + 1.0,
    );
    if fits(g, arc, Rect::from_center_size(at, both)) {
        let top = at.y - both.y / 2.0;
        painter.galley(pos2(at.x - name.size().x / 2.0, top), name.clone(), ink);
        painter.galley(
            pos2(at.x - size.size().x / 2.0, top + name.size().y + 1.0),
            size,
            ink.gamma_multiply(0.85),
        );
    } else if fits(g, arc, Rect::from_center_size(at, name.size())) {
        painter.galley(
            pos2(at.x - name.size().x / 2.0, at.y - name.size().y / 2.0),
            name,
            ink,
        );
    }
}

/// Whether `label` lies inside the arc, a few points in from its edges: its corners and
/// the middles of its sides are all checked, which is enough for boxes this small.
fn fits(g: &Geometry, arc: &Arc, label: Rect) -> bool {
    const MARGIN: f32 = 3.0;
    let (r0, r1) = g.radii(arc.depth);
    let whole = arc.end - arc.start >= 0.999;
    let label = label.expand2(vec2(2.0, 0.0));
    [
        label.left_top(),
        label.center_top(),
        label.right_top(),
        label.left_center(),
        label.right_center(),
        label.left_bottom(),
        label.center_bottom(),
        label.right_bottom(),
    ]
    .into_iter()
    .all(|pt| {
        let d = pt - g.center;
        let r = d.length();
        if r < r0 + MARGIN || r > r1 - MARGIN {
            return false;
        }
        if whole {
            return true;
        }
        let f = (d.x.atan2(-d.y) / TAU).rem_euclid(1.0);
        let pad = MARGIN / (r * TAU);
        f >= arc.start + pad && f <= arc.end - pad
    })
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
    add_sector(mesh, g, r0, r1, arc.start + gap, arc.end - gap, color);
}

/// Adds the part of a ring between radii `r0` and `r1` and the fractions `start` and `end`.
fn add_sector(
    mesh: &mut Mesh,
    g: &Geometry,
    r0: f32,
    r1: f32,
    start: f32,
    end: f32,
    color: Color32,
) {
    if end <= start {
        return;
    }
    let n = (((end - start) * TAU * r1 / 4.0).ceil() as usize).clamp(1, 256);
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
    use std::path::PathBuf;
    use sweep::scan::Flags;
    use sweep::scan::scanner::ScannedEntry;

    fn entry(name: &str, size: u64, children: Vec<ScannedEntry>) -> ScannedEntry {
        ScannedEntry {
            name: name.into(),
            kind: if children.is_empty() {
                NodeKind::File
            } else {
                NodeKind::Dir
            },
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

    /// root 100: big 60 (a 30, b 30), small 40.
    fn sample() -> Tree {
        Tree::from_scan(
            PathBuf::from("/x"),
            entry(
                "root",
                100,
                vec![
                    entry(
                        "big",
                        60,
                        vec![entry("a", 30, vec![]), entry("b", 30, vec![])],
                    ),
                    entry("small", 40, vec![]),
                ],
            ),
        )
    }

    #[test]
    fn a_folder_is_found_where_the_sunburst_draws_it() {
        let tree = sample();
        let big = id_of(&tree, "big");
        let small = id_of(&tree, "small");
        let b = id_of(&tree, "b");
        let close = |(s, e): (f32, f32), (s2, e2): (f32, f32)| {
            (s - s2).abs() < 1e-5 && (e - e2).abs() < 1e-5
        };
        assert!(close(range_in(&tree, Tree::ROOT, big).unwrap(), (0.0, 0.6)));
        assert!(close(
            range_in(&tree, Tree::ROOT, small).unwrap(),
            (0.6, 1.0)
        ));
        // Two levels down: the second half of the first 60%.
        assert!(close(range_in(&tree, Tree::ROOT, b).unwrap(), (0.3, 0.6)));
        assert!(close(range_in(&tree, big, b).unwrap(), (0.5, 1.0)));
        // Not inside: no range, so no animation between unrelated folders.
        assert_eq!(range_in(&tree, small, b), None);
        assert_eq!(range_in(&tree, big, big), None);
    }

    #[test]
    fn opening_grows_out_of_the_arc_and_going_up_shrinks_into_it() {
        let tree = sample();
        let big = id_of(&tree, "big");
        let open = start_motion(&tree, Tree::ROOT, big, 0.0).unwrap();
        assert!(open.opening);
        // At the start the whole new circle sits inside big's arc; at the end, in place.
        assert!((open.angle(0.0, 0.0) - 0.0).abs() < 1e-5);
        assert!((open.angle(1.0, 0.0) - 0.6).abs() < 1e-5);
        assert!((open.angle(0.5, 1.0) - 0.5).abs() < 1e-5);
        let up = start_motion(&tree, big, Tree::ROOT, 0.0).unwrap();
        assert!(!up.opening);
        // Going up, big's arc starts as the full turn and the rest starts squeezed out.
        assert!((up.angle(0.6, 0.0) - 1.0).abs() < 1e-5);
        assert!((up.angle(0.8, 0.0) - 1.0).abs() < 1e-5);
        assert!((up.angle(0.8, 1.0) - 0.8).abs() < 1e-5);
        let small = id_of(&tree, "small");
        assert_eq!(start_motion(&tree, small, id_of(&tree, "b"), 0.0), None);
    }

    fn arc(depth: u16, start: f32, end: f32) -> Arc {
        Arc {
            id: 1,
            kind: ArcKind::File,
            file_type: sweep::scan::file_types::FileType::Other,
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
