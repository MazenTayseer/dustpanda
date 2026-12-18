//! The cleanup bar's contents: the gathered items as chips in their chart colors, how
//! many and how much, and the button that opens the review. Shown inside
//! `kit::frame::cleanup_bar`.

use crate::{Collector, Event, Marks};
use egui::{self, Rect, RichText, Sense, Ui, Vec2, pos2, vec2};
use kit::widgets::icons::{self, Icon};
use kit::widgets::{self, Kind};
use kit::{format, theme};
use sweep::scan::{NodeId, Tree};

/// The bar at the bottom where items are gathered before moving them to the Trash
/// together. `hint` says what to gather while it is empty; `noun` names what is
/// gathered ("item", "folder").
#[allow(clippy::too_many_arguments)]
pub fn bar(
    ui: &mut Ui,
    hint: &str,
    noun: &str,
    tree: &Tree,
    marks: &dyn Marks,
    collector: &Collector,
    scanning: bool,
    events: &mut Vec<Event>,
) {
    let p = theme::palette_in(ui);
    ui.horizontal_centered(|ui| {
        ui.add_space(24.0);
        ui.label(RichText::new("Cleanup").font(theme::bold(16.0)));
        ui.add_space(14.0);

        let items = collector.items();
        let summary_width = if items.is_empty() { 230.0 } else { 400.0 };
        let chips_width = (ui.available_width() - summary_width).max(0.0);
        if items.is_empty() {
            ui.scope(|ui| {
                ui.set_max_width(chips_width);
                ui.add(egui::Label::new(RichText::new(hint).color(p.text)).truncate());
            });
        } else {
            chips(ui, tree, marks, items, chips_width, events);
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(16.0);
            let label = marks.remove_labels(items).map(|(bar, _)| bar);
            let review = widgets::button_sized(
                ui,
                label.as_deref().unwrap_or("Review & Move to Trash…"),
                Kind::Primary,
                !items.is_empty() && !scanning,
                40.0,
            );
            if review.clicked() {
                events.push(Event::Review(items.to_vec()));
            }
            if !items.is_empty() {
                ui.add_space(8.0);
                ui.label(
                    RichText::new(format::bytes(
                        items
                            .iter()
                            .map(|&id| crate::size_of(marks, tree, id))
                            .sum(),
                    ))
                    .font(theme::heavy(26.0)),
                );
                ui.label(
                    RichText::new(format::plural(items.len() as u64, noun)).color(p.text_muted),
                );
            }
        });
    });
}

/// The gathered items in a row, cut off at the right edge (hovering the row lists them all).
fn chips(
    ui: &mut Ui,
    tree: &Tree,
    marks: &dyn Marks,
    items: &[NodeId],
    width: f32,
    events: &mut Vec<Event>,
) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 30.0), Sense::hover());
    let mut row = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    row.set_clip_rect(rect.intersect(ui.clip_rect()));
    row.spacing_mut().item_spacing.x = 6.0;
    for &id in items {
        chip(&mut row, tree, marks, id, events);
    }
}

/// One gathered item: filled with its chart color (a quiet fill when it has none), its
/// name, size, and an × that takes it out.
fn chip(ui: &mut Ui, tree: &Tree, marks: &dyn Marks, id: NodeId, events: &mut Vec<Event>) {
    let p = theme::palette_in(ui);
    let fill = marks.color(id).unwrap_or(p.shell_raised);
    let ink = p.ink_on(fill);
    let name = widgets::text_line(
        ui.painter(),
        crate::name_of(marks, tree, id),
        theme::semibold(13.0),
        ink,
        170.0,
    );
    let size = ui.painter().layout_no_wrap(
        format::bytes(crate::size_of(marks, tree, id)),
        theme::regular(13.0),
        ink,
    );
    let width = 10.0 + name.size().x + 8.0 + size.size().x + 4.0 + 18.0 + 4.0;
    let (rect, response) = ui.allocate_exact_size(vec2(width, 30.0), Sense::click());
    let painter = ui.painter();
    painter.rect_filled(rect, p.r_control.min(6), fill);
    if response.hovered() {
        painter.rect_filled(rect, p.r_control.min(6), ink.gamma_multiply(0.08));
    }
    let mut x = rect.left() + 10.0;
    let name_width = name.size().x;
    painter.galley(pos2(x, rect.center().y - name.size().y / 2.0), name, ink);
    x += name_width + 8.0;
    let size_width = size.size().x;
    painter.galley(pos2(x, rect.center().y - size.size().y / 2.0), size, ink);
    x += size_width + 4.0;

    let close = Rect::from_min_size(pos2(x, rect.center().y - 9.0), Vec2::splat(18.0));
    let remove = ui.interact(close, ui.scope_id().with(("remove", id)), Sense::click());
    if remove.hovered() {
        ui.painter().rect_filled(close, 3, ink.gamma_multiply(0.16));
    }
    icons::paint(ui.painter(), close.shrink(5.0), Icon::Close, ink);
    let label = format!("Remove {} from Cleanup", crate::name_of(marks, tree, id));
    remove.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
    if remove.on_hover_text(label.clone()).clicked() {
        events.push(Event::RemoveFromCleanup(id));
    } else if response
        .on_hover_text(format!("Select {}", crate::name_of(marks, tree, id)))
        .clicked()
    {
        events.push(Event::Select(id));
    }
}
