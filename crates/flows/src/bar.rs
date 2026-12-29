//! The cleanup bar's contents: the gathered items as chips in their chart colors, how
//! many and how much, and the button that opens the review. Shown inside
//! `kit::frame::cleanup_bar`.

use crate::{Collector, Event, Marks, Picks};
use egui::{self, RectAlign, RichText, Sense, Ui, vec2};
use kit::theme::space;
use kit::widgets::icons::Icon;
use kit::widgets::{self, Kind, menu};
use kit::{format, theme};
use sweep::scan::{NodeId, NodeKind, Tree};

/// An item on the bar: the index of its app in the hub's basket (0 in a bar of one app),
/// that app's picks, and its id there.
type Gathered<'a> = (usize, Picks<'a>, NodeId);

/// The space kept for "+12 more" after the chips.
const MORE_WIDTH: f32 = 96.0;
/// How wide the list of the other gathered items is, and how tall before it scrolls.
const MORE_LIST: egui::Vec2 = vec2(280.0, 320.0);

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
    let picks = Picks {
        tree,
        marks,
        collector,
        open: None,
    };
    let mut tagged = Vec::new();
    if gathered(ui, hint, noun, &[Some(picks)], scanning, &mut tagged) {
        events.push(Event::Review(collector.items().to_vec()));
    }
    events.extend(tagged.into_iter().map(|(_, event)| event));
}

/// The hub's cleanup bar: what is gathered in several apps as one basket. `picks` has
/// one entry per app (None for an app with nothing to pick from yet). Returns true when
/// the button for the review of them all was clicked; what is done to a chip comes back
/// in `events` with the index of its app.
pub fn basket(
    ui: &mut Ui,
    hint: &str,
    picks: &[Option<Picks<'_>>],
    busy: bool,
    events: &mut Vec<(usize, Event)>,
) -> bool {
    gathered(ui, hint, "item", picks, busy, events)
}

/// The bar's contents: the items as chips (or `hint` when there are none), the total, and
/// the button that opens the review. Returns whether that was clicked.
fn gathered(
    ui: &mut Ui,
    hint: &str,
    noun: &str,
    picks: &[Option<Picks<'_>>],
    busy: bool,
    events: &mut Vec<(usize, Event)>,
) -> bool {
    let p = theme::palette_in(ui);
    let items: Vec<Gathered<'_>> = picks
        .iter()
        .enumerate()
        .filter_map(|(part, picks)| picks.map(|picks| (part, picks)))
        .flat_map(|(part, picks)| {
            let ids = picks.collector.items().iter();
            ids.map(move |&id| (part, picks, id))
        })
        .collect();
    let mut review = false;
    ui.horizontal_centered(|ui| {
        ui.add_space(space::INSET);
        ui.label(RichText::new("Cleanup").font(theme::bold(16.0)));
        ui.add_space(14.0);

        let summary_width = if items.is_empty() { 230.0 } else { 400.0 };
        let chips_width = (ui.available_width() - summary_width).max(0.0);
        if items.is_empty() {
            ui.scope(|ui| {
                ui.set_max_width(chips_width);
                ui.add(egui::Label::new(RichText::new(hint).color(p.text)).truncate());
            });
        } else {
            chips(ui, &items, chips_width, events);
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(space::INSET);
            let per_part: Vec<(&dyn Marks, Vec<NodeId>)> = picks
                .iter()
                .flatten()
                .map(|picks| (picks.marks, picks.collector.items().to_vec()))
                .collect();
            let label = crate::review::remove_labels(&per_part).map(|(bar, _)| bar);
            review = widgets::button_sized(
                ui,
                label.as_deref().unwrap_or("Review & Move to Trash…"),
                Kind::Primary,
                !items.is_empty() && !busy,
                40.0,
            )
            .clicked();
            if !items.is_empty() {
                ui.add_space(8.0);
                // What can't go yet isn't promised: an open app frees nothing.
                let (held, ready): (Vec<_>, Vec<_>) = items
                    .iter()
                    .partition(|(_, picks, id)| picks.marks.held(*id).is_some());
                let total: u64 = ready
                    .iter()
                    .map(|(_, picks, id)| crate::size_of(picks.marks, picks.tree, *id))
                    .sum();
                ui.label(RichText::new(format::bytes(total)).font(theme::heavy(26.0)));
                let mut count = format::plural(items.len() as u64, noun);
                if !held.is_empty() {
                    count.push_str(&format!(", {} open", held.len()));
                }
                ui.label(RichText::new(count).color(p.text_muted));
            }
        });
    });
    review
}

/// The gathered items in a row: as many as fit in `width`, then "+N more", which lists
/// the rest.
fn chips(ui: &mut Ui, items: &[Gathered<'_>], width: f32, events: &mut Vec<(usize, Event)>) {
    const GAP: f32 = 6.0;
    let (rect, _) = ui.allocate_exact_size(vec2(width, 30.0), Sense::hover());
    let mut row = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    row.set_clip_rect(rect.intersect(ui.clip_rect()));
    row.spacing_mut().item_spacing.x = GAP;
    let all: Vec<_> = items
        .iter()
        .map(|&(_, picks, id)| (picks.marks, picks.tree, id))
        .collect();
    let names = crate::names::names_of(&all);
    let widths: Vec<f32> = items
        .iter()
        .zip(&names)
        .map(|((_, picks, id), name)| widgets::color_chip_width(ui, name, &size(picks, *id)))
        .collect();
    let shown = how_many_fit(&widths, width, GAP, MORE_WIDTH);
    for (&(part, picks, id), name) in items.iter().zip(&names).take(shown) {
        row.push_id(part, |ui| {
            if let Some(event) = chip(ui, picks, id, name) {
                events.push((part, event));
            }
        });
    }
    let rest = &items[shown..];
    if rest.is_empty() {
        return;
    }
    let more = format!("+{} more", format::count(rest.len() as u64));
    let label = format!("Show {more}");
    let button = widgets::menu_button(&mut row, &more, "", &label);
    menu::dropdown(&button, RectAlign::TOP_START, MORE_LIST.x, |ui| {
        egui::ScrollArea::vertical()
            .max_height(MORE_LIST.y)
            .show(ui, |ui| {
                for (&(part, picks, id), name) in rest.iter().zip(&names[shown..]) {
                    let size = size(&picks, id);
                    let icon = match picks.tree.node(id).kind {
                        NodeKind::Dir => Icon::Folder,
                        _ => Icon::File,
                    };
                    if menu::Item::new(icon, name).value(&size).show(ui).clicked() {
                        events.push((part, Event::Select(id)));
                    }
                }
            });
    });
}

/// How many of the chips fit in `room` with `gap` between them. When not all do, `more` is
/// kept free after them for the button that lists the rest.
fn how_many_fit(widths: &[f32], room: f32, gap: f32, more: f32) -> usize {
    let taken = |n: usize| widths[..n].iter().sum::<f32>() + gap * n.saturating_sub(1) as f32;
    if taken(widths.len()) <= room {
        return widths.len();
    }
    (0..widths.len())
        .rev()
        .find(|&n| n == 0 || taken(n) + gap + more <= room)
        .unwrap_or(0)
}

/// An item's size as its chip says it.
fn size(picks: &Picks<'_>, id: NodeId) -> String {
    format::bytes(crate::size_of(picks.marks, picks.tree, id))
}

/// One gathered item: filled with its chart color (a quiet fill when it has none), its
/// name, size, and an × that takes it out.
fn chip(ui: &mut Ui, picks: Picks<'_>, id: NodeId, name: &str) -> Option<Event> {
    let p = theme::palette_in(ui);
    let fill = picks.marks.color(id).unwrap_or(p.shell_raised);
    let size = size(&picks, id);
    let words = widgets::ChipWords {
        select: &format!("Select {name}"),
        remove: &format!("Remove {name} from Cleanup"),
    };
    match widgets::color_chip(ui, id, fill, name, &size, &words)? {
        widgets::ChipClick::Remove => Some(Event::RemoveFromCleanup(id)),
        widgets::ChipClick::Select => Some(Event::Select(id)),
    }
}

#[cfg(test)]
mod tests {
    use super::how_many_fit;

    #[test]
    fn chips_that_all_fit_need_no_more_button() {
        assert_eq!(how_many_fit(&[100.0, 100.0], 206.0, 6.0, 96.0), 2);
        assert_eq!(how_many_fit(&[], 0.0, 6.0, 96.0), 0);
    }

    #[test]
    fn chips_leave_room_for_the_button_that_lists_the_rest() {
        assert_eq!(how_many_fit(&[100.0; 5], 310.0, 6.0, 96.0), 2);
        // Not even one fits beside it: the button alone, never a chip cut in half.
        assert_eq!(how_many_fit(&[250.0, 100.0], 260.0, 6.0, 96.0), 0);
    }
}
