//! The bar at the bottom where items are gathered before removing them together.

use super::Collector;
use crate::ui::views::colors::Coloring;
use crate::ui::widgets::icons::{self, Icon};
use crate::ui::widgets::{self, Kind};
use crate::ui::{Action, format, theme};
use eframe::egui::{self, Rect, RichText, Sense, Stroke, Ui, Vec2, pos2, vec2};
use sweep::scan::{NodeId, NodeKind, Tree};

/// The bar at the bottom where items are gathered before moving them to the Trash
/// together. It sits on the shell; what is gathered goes in the blue Trash bin.
pub fn tray(
    ui: &mut Ui,
    tree: &Tree,
    coloring: &Coloring,
    collector: &Collector,
    scanning: bool,
    actions: &mut Vec<Action>,
) {
    let p = theme::palette_in(ui);
    ui.horizontal_centered(|ui| {
        ui.add_space(24.0);
        let (icon, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
        icons::paint(ui.painter(), icon, Icon::Trash, p.text_muted);
        ui.label(
            RichText::new("CLEANUP")
                .font(theme::condensed(14.0))
                .color(p.text_muted),
        );
        ui.add_space(8.0);

        let items = collector.items();
        let summary_width = if items.is_empty() { 230.0 } else { 360.0 };
        let bin_width = (ui.available_width() - summary_width).max(0.0);
        if items.is_empty() {
            let hint =
                "Add files and folders you no longer need, then move them to the Trash together.";
            ui.scope(|ui| {
                ui.set_max_width(bin_width);
                ui.add(egui::Label::new(RichText::new(hint).color(p.text_muted)).truncate());
            });
        } else {
            trash_bin(ui, tree, coloring, items, bin_width, actions);
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(16.0);
            let review = widgets::button_sized(
                ui,
                "Review & Move to Trash…",
                Kind::Primary,
                !items.is_empty() && !scanning,
                40.0,
            );
            if review.clicked() {
                actions.push(Action::AskToRemove(items.to_vec()));
            }
            if !items.is_empty() {
                ui.add_space(8.0);
                ui.label(
                    RichText::new(format::bytes(collector.total(tree))).font(theme::bold(26.0)),
                );
                ui.label(
                    RichText::new(format::plural(items.len() as u64, "item")).color(p.text_muted),
                );
            }
        });
    });
}

/// The blue bin: how many items, that the Trash keeps a way back, and the items as chips.
fn trash_bin(
    ui: &mut Ui,
    tree: &Tree,
    coloring: &Coloring,
    items: &[NodeId],
    width: f32,
    actions: &mut Vec<Action>,
) {
    // The bin is the work area's accent fill: blue means "toward cleanup" everywhere.
    let blue = theme::palette(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(width, 48.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, theme::RADIUS_PANEL, blue.accent_fill);
    let ink = blue.accent_fill_text;

    let lid = Rect::from_min_size(pos2(rect.left() + 6.0, rect.top() + 6.0), vec2(32.0, 36.0));
    ui.painter().rect_filled(lid, 3, ink.gamma_multiply(0.18));
    ui.painter().text(
        lid.center(),
        egui::Align2::CENTER_CENTER,
        items.len().to_string(),
        theme::condensed(20.0),
        ink,
    );
    let label = ui.painter().text(
        pos2(lid.right() + 10.0, rect.top() + 7.0),
        egui::Align2::LEFT_TOP,
        "TRASH BIN · CAN BE RESTORED",
        theme::condensed(12.0),
        ink,
    );

    // The chips run along the bottom of the bin, cut off at its right edge.
    let row = Rect::from_x_y_ranges(
        label.left()..=rect.right() - 8.0,
        label.bottom() + 3.0..=rect.bottom() - 4.0,
    );
    let mut chips = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(row)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    chips.set_clip_rect(row.intersect(ui.clip_rect()));
    chips.spacing_mut().item_spacing.x = 6.0;
    for &id in items {
        chip(&mut chips, tree, coloring, id, ink, actions);
    }
}

/// One gathered item on the bin, in `ink` (the bin's text color), led by the same bin
/// plate it has in the list and the map (a folder icon, or a plain mark, when it has none).
fn chip(
    ui: &mut Ui,
    tree: &Tree,
    coloring: &Coloring,
    id: NodeId,
    ink: egui::Color32,
    actions: &mut Vec<Action>,
) {
    let p = theme::palette(ui.ctx());
    let node = tree.node(id);
    let name = widgets::text_line(ui.painter(), tree.name(id), theme::medium(12.0), ink, 150.0);
    let size = ui
        .painter()
        .layout_no_wrap(format::bytes(node.size), theme::mono(11.0), ink);
    let width = 3.0 + 14.0 + 6.0 + name.size().x + 6.0 + size.size().x + 4.0 + 16.0 + 4.0;
    let (rect, response) = ui.allocate_exact_size(vec2(width, 20.0), Sense::click());
    let painter = ui.painter();
    painter.rect(
        rect,
        3,
        ink.gamma_multiply(if response.hovered() { 0.24 } else { 0.14 }),
        Stroke::NONE,
        egui::StrokeKind::Inside,
    );
    let mut x = rect.left() + 3.0;
    let plate = Rect::from_min_size(pos2(x, rect.center().y - 7.0), Vec2::splat(14.0));
    match coloring.bin(id) {
        Some(bin) => {
            widgets::paint_plate(painter, plate, bin, coloring.item(id, None), p);
            // An outline keeps a blue plate apart from the blue bin.
            painter.rect_stroke(
                plate,
                3,
                Stroke::new(1.0, ink.gamma_multiply(0.6)),
                egui::StrokeKind::Inside,
            );
        }
        None if node.kind == NodeKind::Dir => {
            icons::paint(painter, plate.shrink(1.0), Icon::Folder, ink)
        }
        None => {
            painter.rect_filled(plate.shrink(4.0), 2, ink.gamma_multiply(0.7));
        }
    }
    x += 20.0;
    let name_width = name.size().x;
    painter.galley(pos2(x, rect.center().y - name.size().y / 2.0), name, ink);
    x += name_width + 6.0;
    let size_width = size.size().x;
    painter.galley(pos2(x, rect.center().y - size.size().y / 2.0), size, ink);
    x += size_width + 4.0;

    let close = Rect::from_min_size(pos2(x, rect.center().y - 8.0), Vec2::splat(16.0));
    let remove = ui.interact(close, ui.scope_id().with(("remove", id)), Sense::click());
    if remove.hovered() {
        ui.painter().rect_filled(close, 3, ink.gamma_multiply(0.24));
    }
    icons::paint(ui.painter(), close.shrink(4.0), Icon::Close, ink);
    let label = format!("Remove {} from Cleanup", tree.name(id));
    remove.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
    if remove.on_hover_text(label.clone()).clicked() {
        actions.push(Action::RemoveFromCleanup(id));
    } else if response
        .on_hover_text(format!("Select {}", tree.name(id)))
        .clicked()
    {
        actions.push(Action::Select(id));
    }
}
