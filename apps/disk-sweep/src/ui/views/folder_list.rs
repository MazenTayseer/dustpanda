//! The folder list: open folders flattened into rows, with size and share.

use super::colors::ColorBy;
use super::outline::Row;
use crate::ui::views::View;
use crate::ui::widgets;
use crate::ui::widgets::icons::{self, Icon};
use crate::ui::{Action, Scan, format, theme};
use eframe::egui::{self, Align2, Color32, Key, Rect, Sense, Stroke, Ui, Vec2, pos2, vec2};
use sweep::scan::{NodeId, NodeKind, SortBy, Tree};

const ROW_HEIGHT: f32 = 32.0;

pub fn list(ui: &mut Ui, scan: Scan, view: &mut View, actions: &mut Vec<Action>) {
    let Scan { tree, version, .. } = scan;
    let p = theme::palette(ui.ctx());

    // Column headers; Name and Size change the order.
    let (header, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
    let cols = columns(header);
    for (label, sort, rect, align) in [
        ("Name", SortBy::Name, cols.name, Align2::LEFT_CENTER),
        ("Size", SortBy::Size, cols.size, Align2::RIGHT_CENTER),
    ] {
        let response = ui.interact(rect, ui.scope_id().with(label), Sense::click());
        let active = view.sort == sort;
        let color = if active || response.hovered() {
            p.text
        } else {
            p.text_faint
        };
        // The active column shows a drawn arrow beside its name: up for A to Z, down for
        // largest first. The size column's arrow sits left of its right-aligned name.
        let arrow = if active { 14.0 } else { 0.0 };
        let galley =
            ui.painter()
                .layout_no_wrap(label.to_uppercase(), theme::condensed(12.0), color);
        let text_x = if align == Align2::LEFT_CENTER {
            rect.left()
        } else {
            rect.right() - galley.size().x
        };
        let icon_x = if align == Align2::LEFT_CENTER {
            text_x + galley.size().x + 2.0
        } else {
            text_x - arrow
        };
        let text_y = rect.center().y - galley.size().y / 2.0;
        ui.painter().galley(pos2(text_x, text_y), galley, color);
        if active {
            let icon = if sort == SortBy::Name {
                Icon::SortUp
            } else {
                Icon::SortDown
            };
            icons::paint(
                ui.painter(),
                Rect::from_center_size(
                    pos2(icon_x + arrow / 2.0, rect.center().y),
                    Vec2::splat(11.0),
                ),
                icon,
                color,
            );
        }
        if response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            view.sort = sort;
        }
    }
    ui.painter().text(
        pos2(cols.share.right(), header.center().y),
        Align2::RIGHT_CENTER,
        "SHARE",
        theme::condensed(12.0),
        p.text_faint,
    );
    ui.painter().hline(
        header.x_range(),
        header.bottom() - 0.5,
        Stroke::new(1.0, p.border),
    );

    let rows = view.rows(tree, version).to_vec();
    let selected_index = view.selected.and_then(|sel| {
        rows.iter()
            .position(|r| matches!(r, Row::Node { id, .. } if *id == sel))
    });

    let mut scroll = egui::ScrollArea::vertical()
        .id_salt("list")
        .auto_shrink(false);
    if view.scroll_to_selection {
        if let Some(index) = selected_index {
            let height = ui.available_height();
            let top = index as f32 * ROW_HEIGHT;
            let current = ui
                .ctx()
                .data(|d| d.get_temp::<f32>(ui.scope_id().with("list-offset")))
                .unwrap_or(0.0);
            if top < current || top + ROW_HEIGHT > current + height - 8.0 {
                scroll = scroll.vertical_scroll_offset((top - height / 3.0).max(0.0));
            }
        }
        view.scroll_to_selection = false;
    }

    let output = scroll.show_rows(ui, ROW_HEIGHT, rows.len(), |ui, range| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for row in &rows[range] {
            match *row {
                Row::Node {
                    id,
                    depth,
                    expanded,
                } => node_row(ui, scan, view, id, depth, expanded, actions),
                Row::More {
                    parent,
                    depth,
                    remaining,
                } => {
                    let (rect, _) = ui.allocate_exact_size(
                        vec2(ui.available_width(), ROW_HEIGHT),
                        Sense::hover(),
                    );
                    let x = rect.left() + 10.0 + depth as f32 * 16.0 + 40.0;
                    let mut child = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(Rect::from_min_max(pos2(x, rect.top() + 6.0), rect.max)),
                    );
                    if widgets::link(
                        &mut child,
                        &format!(
                            "Show more ({} not shown)",
                            format::plural(remaining as u64, "item")
                        ),
                        12.0,
                    )
                    .clicked()
                    {
                        view.outline.show_more(parent);
                        view.outline_changes += 1;
                    }
                }
            }
        }
    });
    ui.ctx().data_mut(|d| {
        d.insert_temp(
            ui.scope_id().with("list-offset"),
            output.state.clamped_offset().y,
        )
    });

    if view.list_has_focus {
        keyboard(ui, tree, view, &rows, selected_index, actions);
    }
}

struct Columns {
    name: Rect,
    size: Rect,
    share: Rect,
}

/// A list narrower than this shows the share as a number only, to leave room for names.
const NARROW: f32 = 440.0;

fn columns(row: Rect) -> Columns {
    let right = row.right() - 16.0;
    let share_width = if row.width() < NARROW { 48.0 } else { 104.0 };
    let share = Rect::from_x_y_ranges(right - share_width..=right, row.y_range());
    let size = Rect::from_x_y_ranges(share.left() - 84.0..=share.left() - 4.0, row.y_range());
    let name = Rect::from_x_y_ranges(row.left() + 16.0..=size.left() - 8.0, row.y_range());
    Columns { name, size, share }
}

fn node_row(
    ui: &mut Ui,
    scan: Scan,
    view: &mut View,
    id: NodeId,
    depth: usize,
    expanded: bool,
    actions: &mut Vec<Action>,
) {
    let Scan {
        tree, collected, ..
    } = scan;
    let p = theme::palette(ui.ctx());
    let node = tree.node(id);
    let (outer, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), Sense::click());
    let rect = outer.shrink2(vec2(6.0, 0.0));
    let selected = view.selected == Some(id);
    let painter = ui.painter_at(outer);
    if selected {
        painter.rect_filled(rect, theme::RADIUS_CONTROL, p.selection);
    } else if response.hovered() {
        painter.rect_filled(rect, theme::RADIUS_CONTROL, p.hover);
    }

    let cols = columns(outer);
    let mut x = rect.left() + 4.0 + depth as f32 * 16.0;
    let mid = rect.center().y;
    let is_dir = node.kind == NodeKind::Dir;

    // The disclosure triangle opens and closes the folder.
    let chevron = Rect::from_center_size(pos2(x + 8.0, mid), Vec2::splat(16.0));
    if is_dir && !node.children.is_empty() {
        let toggle = ui.interact(chevron, ui.scope_id().with(("chevron", id)), Sense::click());
        let color = if toggle.hovered() {
            p.text
        } else {
            p.text_faint
        };
        icons::paint(
            &painter,
            chevron.shrink(3.0),
            if expanded {
                Icon::ChevronOpen
            } else {
                Icon::Chevron
            },
            color,
        );
        if toggle.clicked() {
            view.outline.toggle(id);
            view.outline_changes += 1;
        }
    }
    x += 22.0;
    // Items with a bin show its numbered plate in the map's color; the rest a plain icon.
    let color = scan.coloring.item(id, None);
    let tinted = scan.coloring.by() == ColorBy::Folder && scan.coloring.branch(id).is_some();
    let plate_rect = Rect::from_center_size(pos2(x + 10.0, mid), Vec2::splat(20.0));
    let icon_rect = Rect::from_center_size(plate_rect.center(), Vec2::splat(14.0));
    match (node.kind, scan.coloring.bin(id)) {
        (NodeKind::Symlink, _) => icons::paint(&painter, icon_rect, Icon::Link, p.text_muted),
        (_, Some(bin)) => widgets::paint_plate(&painter, plate_rect, bin, color, p),
        (NodeKind::Dir, None) => icons::paint(&painter, icon_rect, Icon::Folder, p.text_muted),
        _ => {
            painter.rect_filled(
                Rect::from_center_size(icon_rect.center(), Vec2::splat(10.0)),
                2,
                color,
            );
        }
    }
    x += 28.0;

    // Name, then small labels for special cases.
    let mut badges: Vec<(&str, Color32, Color32)> = Vec::new();
    if collected.contains(&id) {
        badges.push(("Cleanup", p.accent, Color32::TRANSPARENT));
    }
    if node.flags.unreadable {
        badges.push((
            if node.flags.privacy_blocked {
                "needs Full Disk Access"
            } else {
                "unreadable"
            },
            p.caution,
            p.warning_bg,
        ));
    }
    if node.flags.other_volume {
        badges.push(("other volume", p.text_muted, p.sunk));
    }
    if node.flags.hard_link_duplicate {
        badges.push(("hard link", p.text_muted, p.sunk));
    }
    if node.kind == NodeKind::Symlink {
        badges.push(("symlink", p.text_muted, p.sunk));
    }
    let badge_galleys: Vec<_> = badges
        .iter()
        .map(|(t, c, _)| painter.layout_no_wrap(t.to_string(), theme::medium(11.0), *c))
        .collect();
    let badges_width: f32 = badge_galleys.iter().map(|g| g.size().x + 16.0).sum();
    let name_space = (cols.name.right() - x - badges_width).max(24.0);
    let name = if id == Tree::ROOT {
        crate::ui::file_name(&tree.root_path)
    } else {
        tree.name(id)
    };
    let name = widgets::text_line(&painter, name, theme::regular(14.0), p.text, name_space);
    let name_width = name.size().x;
    painter.galley(pos2(x, mid - name.size().y / 2.0), name, p.text);
    let mut bx = x + name_width + 6.0;
    for ((_, color, fill), galley) in badges.iter().zip(badge_galleys) {
        let r = Rect::from_min_size(pos2(bx, mid - 8.0), vec2(galley.size().x + 10.0, 16.0));
        painter.rect(
            r,
            4,
            *fill,
            if *fill == Color32::TRANSPARENT {
                Stroke::new(1.0, *color)
            } else {
                Stroke::NONE
            },
            egui::StrokeKind::Inside,
        );
        painter.galley(
            pos2(r.left() + 5.0, mid - galley.size().y / 2.0),
            galley,
            *color,
        );
        bx = r.right() + 6.0;
    }

    painter.text(
        pos2(cols.size.right(), mid),
        Align2::RIGHT_CENTER,
        format::bytes(node.size),
        theme::mono(12.0),
        p.text,
    );
    let parent_size = node
        .parent
        .map_or(node.size, |parent| tree.node(parent).size);
    let share = if parent_size == 0 {
        0.0
    } else {
        node.size as f64 * 100.0 / parent_size as f64
    };
    painter.text(
        pos2(cols.share.right(), mid),
        Align2::RIGHT_CENTER,
        format::percent(share),
        theme::mono(11.0),
        p.text_muted,
    );
    if outer.width() >= NARROW {
        let bar = Rect::from_min_size(pos2(cols.share.right() - 92.0, mid - 2.0), vec2(44.0, 4.0));
        widgets::paint_meter(
            &painter,
            bar,
            share as f32 / 100.0,
            p.track,
            if selected {
                p.accent
            } else if tinted {
                color
            } else {
                p.text_muted
            },
        );
    }

    if response.clicked() || response.secondary_clicked() {
        view.selected = Some(id);
        view.list_has_focus = true;
    }
    if response.double_clicked() && is_dir {
        actions.push(Action::ShowInMap(id));
    }
    crate::ui::cleanup::context_menu(&response, scan, id, actions);
}

/// Arrow keys move through the list, Right and Left open and close folders, Return shows a folder in the map.
fn keyboard(
    ui: &Ui,
    tree: &Tree,
    view: &mut View,
    rows: &[Row],
    index: Option<usize>,
    actions: &mut Vec<Action>,
) {
    let pressed = |key| ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, key));
    let node_at = |i: usize| match rows.get(i) {
        Some(Row::Node { id, .. }) => Some(*id),
        _ => None,
    };
    let step = |from: Option<usize>, dir: isize| -> Option<NodeId> {
        let mut i = from.map_or(if dir > 0 { 0 } else { rows.len() as isize - 1 }, |i| {
            i as isize + dir
        });
        while i >= 0 && (i as usize) < rows.len() {
            if let Some(id) = node_at(i as usize) {
                return Some(id);
            }
            i += dir;
        }
        None
    };
    let mut select = |id: Option<NodeId>| {
        if let Some(id) = id {
            view.selected = Some(id);
            view.scroll_to_selection = true;
        }
    };
    if pressed(Key::ArrowDown) {
        select(step(index, 1));
    } else if pressed(Key::ArrowUp) {
        select(step(index, -1));
    } else if let Some(Row::Node { id, expanded, .. }) = index.and_then(|i| rows.get(i)).cloned() {
        let node = tree.node(id);
        if pressed(Key::ArrowRight) && !node.children.is_empty() {
            if expanded {
                select(step(index, 1));
            } else {
                view.outline.toggle(id);
                view.outline_changes += 1;
            }
        } else if pressed(Key::ArrowLeft) {
            if expanded {
                view.outline.toggle(id);
                view.outline_changes += 1;
            } else {
                select(node.parent);
            }
        } else if pressed(Key::Enter) && node.kind == NodeKind::Dir {
            actions.push(Action::ShowInMap(id));
        }
    }
}
