//! The bar at the bottom where items are gathered before removing them together.

use super::Collector;
use crate::scan::{NodeId, NodeKind, Tree};
use crate::ui::theme::TypeColor as _;
use crate::ui::widgets::icons::{self, Icon};
use crate::ui::widgets::{self, Kind};
use crate::ui::{Action, format, theme};
use eframe::egui::{self, Rect, RichText, Sense, Stroke, Ui, Vec2, pos2, vec2};

/// The bar at the bottom where items are gathered before moving them to the Trash together.
pub fn tray(
    ui: &mut Ui,
    tree: &Tree,
    collector: &Collector,
    scanning: bool,
    actions: &mut Vec<Action>,
) {
    let p = theme::palette(ui.ctx());
    ui.horizontal_centered(|ui| {
        ui.add_space(24.0);
        let (icon, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
        icons::paint(ui.painter(), icon, Icon::Trash, p.text_muted);
        ui.label(RichText::new("Cleanup").font(theme::medium(13.0)));
        ui.add_space(4.0);

        let items = collector.items();
        let summary_width = if items.is_empty() { 210.0 } else { 330.0 };
        let chips_width = (ui.available_width() - summary_width).max(0.0);
        if items.is_empty() {
            let hint =
                "Add files and folders you no longer need, then move them to the Trash together.";
            ui.scope(|ui| {
                ui.set_max_width(chips_width);
                ui.add(egui::Label::new(RichText::new(hint).color(p.text_muted)).truncate());
            });
        } else {
            ui.scope(|ui| {
                ui.set_max_width(chips_width);
                ui.set_clip_rect(ui.max_rect().intersect(ui.clip_rect()));
                ui.spacing_mut().item_spacing.x = 6.0;
                for &id in items {
                    chip(ui, tree, id, actions);
                }
            });
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(16.0);
            let review = widgets::button_sized(
                ui,
                "Review & Move to Trash…",
                Kind::Accent,
                !items.is_empty() && !scanning,
                34.0,
            );
            if review.clicked() {
                actions.push(Action::AskToRemove(items.to_vec()));
            }
            if !items.is_empty() {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(format::bytes(collector.total(tree))).font(theme::medium(20.0)),
                );
                ui.label(
                    RichText::new(format::plural(items.len() as u64, "item")).color(p.text_muted),
                );
            }
        });
    });
}

fn chip(ui: &mut Ui, tree: &Tree, id: NodeId, actions: &mut Vec<Action>) {
    let p = theme::palette(ui.ctx());
    let node = tree.node(id);
    let name = widgets::text_line(
        ui.painter(),
        tree.name(id),
        theme::regular(12.0),
        p.text,
        150.0,
    );
    let size =
        ui.painter()
            .layout_no_wrap(format::bytes(node.size), theme::mono(11.0), p.text_muted);
    let width = 10.0 + 8.0 + 6.0 + name.size().x + 6.0 + size.size().x + 4.0 + 20.0 + 4.0;
    let (rect, response) = ui.allocate_exact_size(vec2(width, 28.0), Sense::click());
    let painter = ui.painter();
    painter.rect(
        rect,
        14,
        p.bg,
        Stroke::new(
            1.0,
            if response.hovered() {
                p.border_strong
            } else {
                p.border
            },
        ),
        egui::StrokeKind::Inside,
    );
    let mut x = rect.left() + 10.0;
    let color = if node.kind == NodeKind::Dir {
        p.text_faint
    } else {
        p.type_color(node.file_type)
    };
    painter.rect_filled(
        Rect::from_min_size(pos2(x, rect.center().y - 4.0), Vec2::splat(8.0)),
        2,
        color,
    );
    x += 14.0;
    let name_width = name.size().x;
    painter.galley(pos2(x, rect.center().y - name.size().y / 2.0), name, p.text);
    x += name_width + 6.0;
    let size_width = size.size().x;
    painter.galley(
        pos2(x, rect.center().y - size.size().y / 2.0),
        size,
        p.text_muted,
    );
    x += size_width + 4.0;

    let close = Rect::from_min_size(pos2(x, rect.center().y - 10.0), Vec2::splat(20.0));
    let remove = ui.interact(close, ui.scope_id().with(("remove", id)), Sense::click());
    ui.painter().circle_filled(
        close.center(),
        10.0,
        if remove.hovered() { p.border } else { p.sunk },
    );
    icons::paint(ui.painter(), close.shrink(6.0), Icon::Close, p.text_muted);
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
