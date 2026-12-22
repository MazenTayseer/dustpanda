//! The folder list: open folders flattened into rows, each with its size. Clicking a
//! folder opens it in the map.

use super::outline::Row;
use crate::ui::views::View;
use crate::ui::widgets;
use crate::ui::widgets::icons::{self, Icon};
use crate::ui::{Action, Scan, format, theme};
use eframe::egui::{self, Align2, Color32, Key, Rect, Sense, Stroke, Ui, Vec2, pos2, vec2};
use kit::theme::space;
use sweep::scan::{NodeId, NodeKind, Tree};
use sweep::system::locks::Lock;

const ROW_HEIGHT: f32 = 28.0;

pub fn list(ui: &mut Ui, scan: Scan, view: &mut View, actions: &mut Vec<Action>) {
    let Scan { tree, version, .. } = scan;
    let p = theme::palette(ui.ctx());

    // The panel's title.
    let (title, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
    ui.painter().text(
        pos2(title.left() + space::INSET, title.center().y + 2.0),
        Align2::LEFT_CENTER,
        "Folders",
        theme::text::label(),
        p.text_muted,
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
}

fn columns(row: Rect) -> Columns {
    let right = row.right() - space::INSET;
    let size = Rect::from_x_y_ranges(right - 72.0..=right, row.y_range());
    let name = Rect::from_x_y_ranges(row.left() + 16.0..=size.left() - 8.0, row.y_range());
    Columns { name, size }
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
    let selected = view.selected == Some(id);
    let (outer, response) = widgets::list_row(ui, ROW_HEIGHT, selected, &tree.name(id));
    let painter = ui.painter_at(outer);

    let cols = columns(outer);
    // The chevron is drawn 3 inside its square.
    let mut x = outer.left() + space::INSET - 3.0 + depth as f32 * 16.0;
    let mid = outer.center().y;
    let is_dir = node.kind == NodeKind::Dir;

    // The disclosure triangle opens and closes the folder.
    let chevron = Rect::from_center_size(pos2(x + 8.0, mid), Vec2::splat(16.0));
    if is_dir && !node.children.is_empty() {
        let toggle = ui
            .interact(chevron, ui.scope_id().with(("chevron", id)), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let color = if toggle.hovered() {
            p.text
        } else {
            p.text_muted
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
    x += 20.0;
    // Items in Cleanup show a tick; folders a folder (the scan's top its own icon);
    // files a square in their size color.
    let mark = Rect::from_center_size(pos2(x + 8.0, mid), Vec2::splat(14.0));
    if collected.contains(&id) {
        widgets::paint_checkbox(&painter, mark, widgets::Tick::On, p);
    } else if node.flags.hidden_space {
        let square = Rect::from_center_size(mark.center(), Vec2::splat(12.0));
        widgets::paint_hatch_swatch(&painter, square, p);
    } else if node.kind == NodeKind::Symlink {
        icons::paint(&painter, mark, Icon::Link, p.text_muted);
    } else if id == Tree::ROOT {
        let icon = if tree.root_path.parent().is_none() {
            Icon::Disk
        } else if std::env::var_os("HOME")
            .is_some_and(|h| tree.root_path == std::path::Path::new(&h))
        {
            Icon::Home
        } else {
            Icon::Folder
        };
        icons::paint(&painter, mark, icon, p.text);
    } else if is_dir {
        let (icon, ink) = if node.flags.unreadable {
            (Icon::Lock, p.text_muted)
        } else {
            (Icon::Folder, p.text)
        };
        icons::paint(&painter, mark, icon, ink);
    } else {
        widgets::paint_swatch(
            &painter,
            Rect::from_center_size(mark.center(), Vec2::splat(10.0)),
            scan.coloring.item(id),
            p,
        );
    }
    x += 24.0;

    // Name, then small labels for special cases.
    let mut badges: Vec<(&str, Color32, Color32)> = Vec::new();
    if node.flags.unreadable {
        // Only what the person can open stands out.
        let quiet = |text| (text, p.text_muted, p.sunk);
        badges.push(match node.flags.lock {
            Some(Lock::NeedsAccess) => ("Needs access", p.caution, p.warning_bg),
            Some(Lock::MayNeedAccess) => quiet("May need access"),
            Some(Lock::Administrator) => quiet("Administrator only"),
            Some(Lock::System) => quiet("Locked by macOS"),
            None => quiet("Could not be read"),
        });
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
    // A locked folder has no size to show: it is not known, rather than nothing.
    let locked = node.flags.unreadable && node.size == 0;
    let end = if locked { cols.size } else { cols.name }.right();
    let ink = if locked { p.text_muted } else { p.text };
    let name_space = (end - x - badges_width).max(24.0);
    let name = if id == Tree::ROOT {
        crate::ui::file_name(&tree.root_path)
    } else {
        tree.name(id)
    };
    let weight = if selected {
        theme::semibold(13.5)
    } else {
        theme::medium(13.5)
    };
    let name = widgets::text_line(&painter, name, weight, ink, name_space);
    let name_width = name.size().x;
    painter.galley(pos2(x, mid - name.size().y / 2.0), name, ink);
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

    if !locked {
        painter.text(
            pos2(cols.size.right(), mid),
            Align2::RIGHT_CENTER,
            format::bytes(node.size),
            theme::text::label(),
            p.text,
        );
    }

    let to_cleanup = widgets::command_clicked(&response) && id != Tree::ROOT;
    if to_cleanup {
        actions.push(Action::ToggleCleanup(id));
    } else if response.clicked() || response.secondary_clicked() {
        view.selected = Some(id);
        view.list_has_focus = true;
    }
    // A folder opens in the map, as in Finder's column view.
    if response.clicked() && is_dir && !to_cleanup {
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
