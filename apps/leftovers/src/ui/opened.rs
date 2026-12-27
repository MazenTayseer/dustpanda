//! One app taken apart: a ring of its pieces in its age color, sized by their space, the
//! list of what goes with it (each with a tick box to leave it), and a banner while the
//! app is open, since its files are in use until it quits.

use super::screen::{Action, Selected, Shown};
use crate::find::{Domain, Kind as PieceKind};
use crate::inventory::Entry;
use eframe::egui::{self, Align2, Color32, Pos2, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use kit::widgets::{self, Kind, Tick};
use kit::{format, theme};
use std::f32::consts::TAU;

/// How wide the list of pieces is.
const LIST_WIDTH: f32 = 330.0;
const ROW_HEIGHT: f32 = 46.0;
/// Slices at least this share of the ring get a label.
const LABELED: f32 = 0.03;

pub fn opened(ui: &mut Ui, shown: &Shown, entry: &Entry, actions: &mut Vec<Action>) {
    let area = ui.max_rect();
    ui.allocate_rect(area, Sense::hover());
    let banner_height = if shown.is_running(entry) { 64.0 } else { 0.0 };
    let body = Rect::from_min_max(area.min, pos2(area.right(), area.bottom() - banner_height));
    let list_width = LIST_WIDTH.min(body.width() * 0.45);
    let ring_area = Rect::from_min_max(
        body.min,
        pos2(body.right() - list_width - 16.0, body.bottom()),
    );
    let list_area = Rect::from_min_max(pos2(body.right() - list_width, body.top()), body.max);
    ring(ui, shown, entry, ring_area, actions);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(list_area));
    pieces(&mut child, shown, entry, actions);
    if banner_height > 0.0 {
        let banner = Rect::from_min_max(
            pos2(area.left(), area.bottom() - banner_height + 12.0),
            area.max,
        );
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(banner));
        still_open(&mut child, shown, entry, actions);
    }
}

/// The ring: the bundle first from the top, then the leftovers clockwise, largest first.
/// Pieces left out are drawn faint. The app's tile, size and name sit in the middle.
fn ring(ui: &mut Ui, shown: &Shown, entry: &Entry, area: Rect, actions: &mut Vec<Action>) {
    let p = shown.palette;
    let tree = &shown.inventory.tree;
    let center = area.center();
    let outer = (area.width().min(area.height()) / 2.0 - 46.0).max(40.0);
    let inner = outer * 0.56;
    let total: u64 = entry
        .pieces
        .iter()
        .map(|x| tree.node(x.id).size)
        .sum::<u64>()
        .max(1);
    let color = shown.color(entry);
    let panel = if p.map_on_panel { p.bg } else { p.ground };
    let painter = ui.painter();

    let mut start = -TAU / 4.0;
    let mut labels = Vec::new();
    let mut hovered = None;
    let pointer = ui.input(|i| i.pointer.hover_pos());
    for piece in &entry.pieces {
        let share = tree.node(piece.id).size as f32 / total as f32;
        let sweep = share * TAU;
        let end = start + sweep;
        let left_out = shown.left_out.contains(&piece.id);
        let fill = if left_out { p.track } else { color };
        let is_hovered = pointer.is_some_and(|pos| in_slice(pos, center, inner, outer, start, end));
        let fill = if is_hovered {
            theme::mix(fill, p.ink_on(fill), 0.12)
        } else {
            fill
        };
        painter.add(slice(center, inner, outer, start, end, fill));
        if is_hovered {
            hovered = Some(piece.id);
        }
        if share >= LABELED {
            labels.push((piece.kind, piece.id, (start + end) / 2.0));
        }
        start = end;
    }
    // Thin gaps between the slices, in the panel's color.
    if entry.pieces.len() > 1 {
        let mut angle = -TAU / 4.0;
        for piece in &entry.pieces {
            let (s, c) = angle.sin_cos();
            painter.line_segment(
                [
                    center + vec2(c, s) * (inner - 1.0),
                    center + vec2(c, s) * (outer + 1.0),
                ],
                Stroke::new(2.0, panel),
            );
            angle += tree.node(piece.id).size as f32 / total as f32 * TAU;
        }
    }
    // The middle: the app's tile, its size and name.
    painter.circle_filled(center, inner - 6.0, p.sunk);
    let tile = Rect::from_center_size(center - vec2(0.0, inner * 0.36), vec2(34.0, 34.0));
    super::paint_tile(
        painter,
        tile,
        &entry.name,
        shown.is_removed(entry),
        shown.icon(entry),
    );
    painter.text(
        center + vec2(0.0, 6.0),
        Align2::CENTER_CENTER,
        format::bytes(shown.size(entry)),
        theme::text::heading(),
        p.text,
    );
    let name = widgets::text_line(
        painter,
        &entry.name,
        theme::text::small(),
        p.text_muted,
        inner * 1.5,
    );
    painter.galley(
        center + vec2(-name.size().x / 2.0, 22.0),
        name,
        p.text_muted,
    );

    // Labels for the big slices, outside the ring with a short leader.
    for (kind, id, angle) in labels {
        let (s, c) = angle.sin_cos();
        let from = center + vec2(c, s) * (outer + 4.0);
        let to = center + vec2(c, s) * (outer + 18.0);
        let right = c >= 0.0;
        let end = to + vec2(if right { 10.0 } else { -10.0 }, 0.0);
        painter.line_segment([from, to], Stroke::new(1.0, p.text_muted));
        painter.line_segment([to, end], Stroke::new(1.0, p.text_muted));
        let align = if right {
            Align2::LEFT_BOTTOM
        } else {
            Align2::RIGHT_BOTTOM
        };
        let x = end.x + if right { 4.0 } else { -4.0 };
        painter.text(
            pos2(x, end.y + 1.0),
            align,
            kind.label(),
            theme::text::small_strong(),
            p.text,
        );
        let align = if right {
            Align2::LEFT_TOP
        } else {
            Align2::RIGHT_TOP
        };
        painter.text(
            pos2(x, end.y + 2.0),
            align,
            format::bytes(tree.node(id).size),
            theme::text::caption(),
            p.text_muted,
        );
    }

    let response = ui.interact(area, ui.scope_id().with("ring"), Sense::CLICK);
    let pieces = entry
        .pieces
        .iter()
        .map(|piece| (piece.kind.label().to_string(), tree.node(piece.id).size));
    kit::a11y::name_chart(
        &response,
        format!(
            "What {} takes, by kind: {}",
            entry.name,
            kit::a11y::largest(pieces, entry.pieces.len())
        ),
    );
    if let Some(id) = hovered {
        let text = format!("{} · {}", tree.name(id), format::bytes(tree.node(id).size));
        response
            .clone()
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text_at_pointer(text);
        if response.clicked() {
            actions.push(Action::Select(Selected::Piece(id)));
        }
    }
}

/// Whether `pos` is inside the ring between two angles.
fn in_slice(pos: Pos2, center: Pos2, inner: f32, outer: f32, start: f32, end: f32) -> bool {
    let d = pos - center;
    let r = d.length();
    if r < inner || r > outer {
        return false;
    }
    let mut angle = d.y.atan2(d.x);
    while angle < start {
        angle += TAU;
    }
    angle <= end
}

/// A slice of the ring as one filled shape.
fn slice(center: Pos2, inner: f32, outer: f32, start: f32, end: f32, fill: Color32) -> egui::Shape {
    let steps = (((end - start) / TAU) * 180.0).ceil().max(1.0) as usize;
    let mut mesh = egui::Mesh::default();
    for i in 0..=steps {
        let angle = start + (end - start) * i as f32 / steps as f32;
        let (s, c) = angle.sin_cos();
        mesh.colored_vertex(center + vec2(c, s) * inner, fill);
        mesh.colored_vertex(center + vec2(c, s) * outer, fill);
        if i > 0 {
            let k = (2 * i) as u32;
            mesh.add_triangle(k - 2, k - 1, k);
            mesh.add_triangle(k - 1, k + 1, k);
        }
    }
    egui::Shape::mesh(mesh)
}

/// "What goes with Docker": every piece with where it is and its size, ticked unless it
/// is left out. The app itself is always ticked.
fn pieces(ui: &mut Ui, shown: &Shown, entry: &Entry, actions: &mut Vec<Action>) {
    let p = shown.palette;
    let tree = &shown.inventory.tree;
    ui.horizontal(|ui| {
        ui.set_height(30.0);
        let title = if shown.is_removed(entry) {
            format!("What {} left", entry.name)
        } else {
            format!("What goes with {}", entry.name)
        };
        ui.add(egui::Label::new(RichText::new(title).font(theme::bold(15.0))).truncate());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                RichText::new(format::plural(entry.pieces.len() as u64, "item"))
                    .font(theme::text::caption())
                    .color(p.text_muted),
            );
        });
    });
    egui::ScrollArea::vertical()
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for piece in &entry.pieces {
                let id = piece.id;
                let (rect, response) =
                    ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), Sense::click());
                let name = tree.name(id);
                let selected = shown.view.selected == Some(Selected::Piece(id));
                let label = match piece.domain {
                    Domain::System => format!("{name}, in /Library: asks for your password"),
                    Domain::User => name.clone(),
                };
                let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
                response.widget_info(|| {
                    egui::WidgetInfo::selected(egui::Role::ListItem, true, selected, &label)
                });
                let painter = ui.painter();
                painter.hline(rect.x_range(), rect.top(), Stroke::new(1.0, p.border));
                if selected {
                    painter.rect_filled(rect.shrink(1.0), p.r_control, p.selection);
                } else if response.hovered() {
                    painter.rect_filled(rect.shrink(1.0), p.r_control, p.hover);
                }
                let is_bundle = piece.kind == PieceKind::App;
                let left_out = shown.left_out.contains(&id);
                let check = Rect::from_center_size(
                    pos2(rect.left() + 16.0, rect.center().y - 6.0),
                    vec2(16.0, 16.0),
                );
                let tick = if left_out { Tick::Off } else { Tick::On };
                if is_bundle {
                    // The app itself always goes.
                    widgets::paint_checkbox(painter, check, tick, p);
                    painter.rect_filled(check, 3, p.bg.gamma_multiply(0.45));
                } else {
                    let words = widgets::TickWords {
                        label: &format!("Remove {name} with the app"),
                        tick: "Remove it with the app",
                        untick: "Leave it when the app is removed",
                    };
                    if widgets::tick_box(ui, check.center(), ("leave", id), tick, &words) {
                        actions.push(Action::ToggleLeftOut(id));
                    }
                }
                let painter = ui.painter();
                let ink = if left_out { p.text_faint } else { p.text };
                let size = painter.text(
                    pos2(rect.right() - 8.0, rect.top() + 15.0),
                    Align2::RIGHT_CENTER,
                    format::bytes(tree.node(id).size),
                    theme::text::small_strong(),
                    ink,
                );
                let mut right = size.left() - 10.0;
                if piece.domain == Domain::System {
                    let tag = painter.text(
                        pos2(right, rect.top() + 15.0),
                        Align2::RIGHT_CENTER,
                        "Password",
                        theme::text::caption(),
                        p.caution,
                    );
                    right = tag.left() - 8.0;
                }
                let x = check.right() + 10.0;
                let title =
                    widgets::text_line(painter, &name, theme::text::small_strong(), ink, right - x);
                painter.galley(pos2(x, rect.top() + 7.0), title, ink);
                let folder = widgets::text_line(
                    painter,
                    shown.piece_folder(id),
                    theme::text::caption(),
                    p.text_muted,
                    rect.right() - x - 8.0,
                );
                painter.galley(pos2(x, rect.top() + 25.0), folder, p.text_muted);
                if response.clicked() {
                    actions.push(Action::Select(Selected::Piece(id)));
                }
            }
        });
}

/// "Docker is open": it has to quit before its files can go, with a button to quit it.
fn still_open(ui: &mut Ui, shown: &Shown, entry: &Entry, actions: &mut Vec<Action>) {
    let p = shown.palette;
    kit::frame::banner_frame(p, kit::frame::Tone::Caution)
        .corner_radius(p.r_panel)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.label(RichText::new(format!("{} is open", entry.name)).font(theme::bold(14.0)).color(p.caution));
                    ui.label(
                        RichText::new("Quit it first. Its files are in use, so it can’t go to the Trash while it runs.")
                            .font(theme::text::small())
                            .color(p.caution),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let label = format!("Quit {}", entry.name);
                    if widgets::button_sized(ui, &label, Kind::Normal, entry.bundle_id.is_some(), 34.0).clicked()
                        && let Some(anchor) = entry.anchor()
                    {
                        actions.push(Action::Quit(anchor));
                    }
                });
            });
        });
}
