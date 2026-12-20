//! The review before anything is removed: the items, with warnings for delicate ones and
//! protected ones refused, then a choice between the Trash and deleting permanently.
//! Deleting permanently always asks once more, and so does an item that couldn't go to the Trash.
//!
//! A review usually holds one app's items. The hub's holds several apps' at once (its
//! shared Cleanup basket): each app is a `Part`, and what the person does is reported
//! with the index of the part it is for.

use crate::{Event, Marks, Picks};
use egui::{self, Frame, Margin, RichText, Stroke, Vec2};
use kit::widgets::icons::{self, Icon};
use kit::widgets::{self, Kind};
use kit::{format, theme};
use std::collections::HashSet;
use sweep::scan::{NodeId, NodeKind, Tree};
use sweep::system::protection::{self, Context, Protection};
use sweep::system::removal::Removal;

/// One app's share of a review: its scan, and how it names and colors its items.
/// `name` heads its rows when a review holds more than one app.
#[derive(Clone, Copy)]
pub struct Part<'a> {
    pub name: &'a str,
    pub tree: &'a Tree,
    pub marks: &'a dyn Marks,
}

/// An item: the part (app) it is from, and its id in that part's scan.
type Item = (usize, NodeId);

/// Items waiting for the user to choose how to remove them.
pub struct Review {
    rows: Vec<(Item, Protection)>,
    unchecked: HashSet<Item>,
    /// True when the items come from the collector (they can be taken out of it here).
    from_collector: bool,
    /// Set while asking "Delete permanently?": the items about to be deleted.
    confirm_delete: Option<Vec<Item>>,
    /// True when the user asked to delete straight away (the list is skipped).
    delete_only: bool,
    /// Set when these items couldn't go to the Trash: why, to show while offering to
    /// delete them permanently instead.
    trash_failed: Option<String>,
}

impl Review {
    /// `delete` opens straight at the "Delete permanently?" question.
    pub fn new(tree: &Tree, ids: &[NodeId], from_collector: bool, delete: bool) -> Self {
        Review::of_rows(
            rows(0, tree, ids, &Context::here()),
            from_collector,
            delete,
        )
    }

    /// Reviews everything picked in several apps (the hub's basket): one part per entry of
    /// `picks`, in the same order as the `Part`s the review is then drawn with.
    pub fn of_picks(picks: &[Picks<'_>]) -> Self {
        let context = Context::here();
        let rows = picks
            .iter()
            .enumerate()
            .flat_map(|(part, p)| rows(part, p.tree, p.collector.items(), &context))
            .collect();
        Review::of_rows(rows, true, false)
    }

    fn of_rows(rows: Vec<(Item, Protection)>, from_collector: bool, delete: bool) -> Self {
        let mut review = Review {
            rows,
            unchecked: HashSet::new(),
            from_collector,
            confirm_delete: None,
            delete_only: false,
            trash_failed: None,
        };
        if delete && !review.chosen().is_empty() {
            review.confirm_delete = Some(review.chosen());
            review.delete_only = true;
        }
        review
    }

    /// Asks whether to delete permanently the items that couldn't go to the Trash.
    pub fn after_trash_failed(tree: &Tree, ids: &[NodeId], reason: String) -> Self {
        let mut review = Review::new(tree, ids, false, true);
        review.trash_failed = Some(reason);
        review
    }

    /// Keeps only the rows `keep` says are still picked; returns false when any had to go
    /// (a section scanned again, so what the person is looking at changed under them).
    pub fn keep_only(&mut self, keep: impl Fn(usize, NodeId) -> bool) -> bool {
        let before = self.rows.len();
        self.rows.retain(|&((part, id), _)| keep(part, id));
        self.rows.len() == before
    }

    fn chosen(&self) -> Vec<Item> {
        self.rows
            .iter()
            .filter(|(item, protection)| {
                !matches!(protection, Protection::Blocked(_)) && !self.unchecked.contains(item)
            })
            .map(|(item, _)| *item)
            .collect()
    }
}

/// The rows for `ids` of one part: each with whether it may be removed, checked with
/// the disks `context` read once for all of them.
fn rows(part: usize, tree: &Tree, ids: &[NodeId], context: &Context) -> Vec<(Item, Protection)> {
    ids.iter()
        .filter(|&&id| tree.contains(id))
        .map(|&id| {
            let protection = if id == Tree::ROOT {
                Protection::Blocked("This is the scanned folder itself.".into())
            } else {
                protection::check_with(&tree.path(id), context)
            };
            ((part, id), protection)
        })
        .collect()
}

/// The ids of `items` that belong to `part`.
fn ids_of(items: &[Item], part: usize) -> Vec<NodeId> {
    items
        .iter()
        .filter(|(p, _)| *p == part)
        .map(|(_, id)| *id)
        .collect()
}

/// The labels of the cleanup bar's button and the review's: the app's own when there is
/// one app, "Clear" ones when any app clears some items with its own commands.
pub(crate) fn remove_labels(parts: &[(&dyn Marks, Vec<NodeId>)]) -> Option<(String, String)> {
    match parts {
        [(marks, ids)] => marks.remove_labels(ids),
        _ => parts
            .iter()
            .any(|(marks, ids)| !ids.is_empty() && marks.remove_labels(ids).is_some())
            .then(|| ("Review & Clear…".into(), "Clear & Move to Trash".into())),
    }
}

/// The review dialog, or the "Delete permanently?" question when it is being asked.
/// `id` tells this window's dialogs apart from others' (the hub shows several screens).
pub fn review(
    ctx: &egui::Context,
    id: egui::Id,
    tree: &Tree,
    marks: &dyn Marks,
    review: &mut Review,
    events: &mut Vec<Event>,
) {
    let mut tagged = Vec::new();
    review_parts(
        ctx,
        id,
        &[Part {
            name: "",
            tree,
            marks,
        }],
        review,
        &mut tagged,
    );
    events.extend(tagged.into_iter().map(|(_, event)| event));
}

/// The review of several apps' items (see `Part`); each event comes with the index of
/// the part it is for. Removing reports one `Remove` per part that has items chosen.
pub fn review_parts(
    ctx: &egui::Context,
    id: egui::Id,
    parts: &[Part<'_>],
    review: &mut Review,
    events: &mut Vec<(usize, Event)>,
) {
    if let Some(items) = review.confirm_delete.clone() {
        if let Some(confirmed) =
            confirm_delete(ctx, id, parts, &items, review.trash_failed.as_deref())
        {
            if confirmed {
                remove(parts, &items, Removal::Delete, events);
            } else if review.delete_only {
                events.push((0, Event::CancelRemoval));
            } else {
                review.confirm_delete = None;
            }
        }
        return;
    }

    let p = theme::palette(ctx);
    let frame = Frame::new()
        .fill(p.bg)
        .corner_radius(p.r_dialog)
        .inner_margin(0)
        .shadow(ctx.global_style().visuals.window_shadow);
    let modal = egui::Modal::new(id.with("review")).frame(frame).backdrop_color(theme::backdrop(p)).show(ctx, |ui| {
        ui.set_width(620.0);
        let heading = match parts {
            [part] => {
                let ids: Vec<NodeId> = review.rows.iter().map(|((_, id), _)| *id).collect();
                part.marks.review_heading(&ids)
            }
            _ => None,
        };
        let (title, blurb) = heading.unwrap_or_else(|| {
            let title = match review.rows.as_slice() {
                [((part, id), _)] => {
                    let Part { tree, marks, .. } = parts[*part];
                    format!("Remove “{}”?", crate::name_of(marks, tree, *id))
                }
                rows => format!("Clean up {}?", format::plural(rows.len() as u64, "item")),
            };
            (title, "Move them to the Trash to keep a way back, or delete them permanently to free the space right away.".into())
        });
        Frame::new().inner_margin(Margin { left: 24, right: 24, top: 24, bottom: 12 }).show(ui, |ui| {
            ui.label(RichText::new(title).font(theme::bold(19.0)));
            ui.add_space(2.0);
            ui.label(RichText::new(blurb).color(p.text_muted));
        });

        egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
            let mut remove = None;
            let mut last_part = None;
            for (item, protection) in &review.rows {
                let (part, id) = *item;
                let Part { name: part_name, tree, marks } = parts[part];
                // With several apps, each app's rows sit under its name.
                if parts.len() > 1 && last_part != Some(part) {
                    last_part = Some(part);
                    Frame::new().inner_margin(Margin { left: 24, right: 24, top: 12, bottom: 6 }).show(ui, |ui| {
                        ui.label(RichText::new(part_name).font(theme::semibold(12.0)).color(p.text_muted));
                    });
                }
                ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top(), Stroke::new(1.0, p.border));
                Frame::new().inner_margin(Margin::symmetric(24, 10)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let blocked = matches!(protection, Protection::Blocked(_));
                        let mut checked = !blocked && !review.unchecked.contains(item);
                        let name = crate::name_of(marks, tree, id);
                        if ui.add_enabled(!blocked, egui::Checkbox::without_text(&mut checked)).on_hover_text(format!("Include {name}")).changed() {
                            if checked {
                                review.unchecked.remove(item);
                            } else {
                                review.unchecked.insert(*item);
                            }
                        }
                        let node = tree.node(id);
                        let ink = if blocked { p.text_faint } else { p.text };
                        ui.vertical(|ui| {
                            ui.set_width(ui.available_width() - 120.0);
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.horizontal(|ui| {
                                // The item's color, as in the list, the map and the cleanup bar.
                                let (mark, _) = ui.allocate_exact_size(egui::Vec2::splat(18.0), egui::Sense::hover());
                                match marks.color(id) {
                                    Some(fill) => widgets::paint_swatch(ui.painter(), mark.shrink(3.0), fill, p),
                                    None if node.kind == NodeKind::Dir => icons::paint(ui.painter(), mark.shrink(1.0), Icon::Folder, p.text_muted),
                                    None => {
                                        ui.painter().rect_filled(mark.shrink(5.0), 2, p.text_faint);
                                    }
                                }
                                ui.add(egui::Label::new(RichText::new(&name).font(theme::medium(13.0)).color(ink)).truncate());
                            });
                            let place = marks.place(id).unwrap_or_else(|| tree.path(id).display().to_string());
                            ui.add(egui::Label::new(RichText::new(place).font(theme::mono(11.0)).color(p.text_faint)).truncate());
                            // What the app has to say about it (Tidybara Dev: how it comes back).
                            if let Some(note) = marks.note(id) {
                                ui.label(RichText::new(note).font(theme::regular(12.0)).color(p.text_muted));
                            }
                            let note = match protection {
                                Protection::Blocked(why) => format!("Protected: {why}"),
                                Protection::Caution(why) => format!("Careful: {why}"),
                                Protection::Allowed => match marks.caution(id) {
                                    Some(caution) => caution,
                                    None => return,
                                },
                            };
                            ui.label(RichText::new(note).font(theme::regular(12.0)).color(p.caution));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let label = format!("Remove {name} from Cleanup");
                            if review.from_collector && widgets::icon_button(ui, Icon::Close, &label, false, true).clicked() {
                                remove = Some(*item);
                            }
                            ui.label(RichText::new(format::bytes(crate::size_of(marks, tree, id))).font(theme::mono(12.0)).color(ink));
                        });
                    });
                });
            }
            if let Some((part, id)) = remove {
                review.rows.retain(|(other, _)| *other != (part, id));
                events.push((part, Event::RemoveFromCleanup(id)));
            }
        });

        let chosen = review.chosen();
        let freed: u64 = chosen.iter().map(|&(part, id)| crate::size_of(parts[part].marks, parts[part].tree, id)).sum();
        let count = match parts {
            [part] => part.marks.review_count(&ids_of(&chosen, 0)),
            _ => None,
        };
        let count = count.unwrap_or_else(|| format!("in {}", format::plural(chosen.len() as u64, "item")));
        let footer = egui::CornerRadius { nw: 0, ne: 0, sw: p.r_dialog, se: p.r_dialog };
        Frame::new().fill(p.sunk).inner_margin(Margin::symmetric(24, 18)).corner_radius(footer).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.label(RichText::new(format::bytes(freed)).font(theme::medium(22.0)));
                    ui.label(RichText::new(count).font(theme::regular(12.0)).color(p.text_muted));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    let enabled = !chosen.is_empty();
                    let per_part: Vec<(&dyn Marks, Vec<NodeId>)> = parts.iter().enumerate().map(|(i, part)| (part.marks, ids_of(&chosen, i))).collect();
                    let label = remove_labels(&per_part).map(|(_, button)| button);
                    if widgets::button_sized(ui, label.as_deref().unwrap_or("Move to Trash"), Kind::Primary, enabled, 34.0).clicked() {
                        remove(parts, &chosen, Removal::Trash, events);
                    }
                    if widgets::button_sized(ui, "Delete Permanently…", Kind::DangerOutline, enabled, 34.0).clicked() {
                        review.confirm_delete = Some(chosen.clone());
                    }
                    if widgets::button_sized(ui, "Cancel", Kind::Normal, true, 34.0).clicked() {
                        events.push((0, Event::CancelRemoval));
                    }
                });
            });
        });
    });
    if modal.should_close() || review.rows.is_empty() {
        events.push((0, Event::CancelRemoval));
    }
}

/// Asks each part to remove its share of `items`.
fn remove(parts: &[Part<'_>], items: &[Item], how: Removal, events: &mut Vec<(usize, Event)>) {
    for part in 0..parts.len() {
        let ids = ids_of(items, part);
        if !ids.is_empty() {
            events.push((part, Event::Remove(ids, how)));
        }
    }
}

/// "Delete permanently?" Returns Some(true) to delete, Some(false) to go back, None while it is open.
/// `trash_failed` is why the items couldn't go to the Trash, when that is why we ask.
fn confirm_delete(
    ctx: &egui::Context,
    id: egui::Id,
    parts: &[Part<'_>],
    ids: &[Item],
    trash_failed: Option<&str>,
) -> Option<bool> {
    let name_of = |&(part, id): &Item| crate::name_of(parts[part].marks, parts[part].tree, id);
    let size_of = |&(part, id): &Item| crate::size_of(parts[part].marks, parts[part].tree, id);
    let place_of = |&(part, id): &Item| {
        let Part { tree, marks, .. } = parts[part];
        marks
            .place(id)
            .unwrap_or_else(|| tree.path(id).display().to_string())
    };
    let p = theme::palette(ctx);
    let mut answer = None;
    let frame = Frame::new()
        .fill(p.bg)
        .corner_radius(p.r_dialog)
        .inner_margin(24)
        .shadow(ctx.global_style().visuals.window_shadow);
    let modal = egui::Modal::new(id.with("confirm-delete")).frame(frame).backdrop_color(theme::backdrop(p)).show(ctx, |ui| {
        ui.set_width(440.0);
        ui.spacing_mut().item_spacing.y = 12.0;
        let (badge, _) = ui.allocate_exact_size(Vec2::splat(40.0), egui::Sense::hover());
        ui.painter().rect_filled(badge, 10, p.danger.gamma_multiply(0.16));
        icons::paint(ui.painter(), badge.shrink(10.0), Icon::Trash, p.danger);
        let title = match (ids, trash_failed) {
            ([item], Some(_)) => format!("“{}” can't go to the Trash", name_of(item)),
            (_, Some(_)) => format!("{} can't go to the Trash", format::plural(ids.len() as u64, "item")),
            ([item], None) => format!("Delete “{}” permanently?", name_of(item)),
            _ => format!("Delete {} permanently?", format::plural(ids.len() as u64, "item")),
        };
        ui.label(RichText::new(title).font(theme::bold(19.0)));
        let freed: u64 = ids.iter().map(size_of).sum();
        let body = match trash_failed {
            Some(_) => {
                let (it, it_is) = if ids.len() == 1 { ("it", "it's") } else { ("them", "they're") };
                let they = if ids.len() == 1 { "it" } else { "they" };
                format!("The drive {it_is} on may not have a Trash. Nothing was removed yet. You can delete {it} permanently instead, but then {they} can't be recovered. {} will be freed right away.", format::bytes(freed))
            }
            None => format!("They won't go to the Trash and can't be recovered. {} will be freed right away.", format::bytes(freed)),
        };
        ui.label(RichText::new(body).color(p.text_muted));
        if let Some(reason) = trash_failed {
            ui.add(egui::Label::new(RichText::new(reason).font(theme::regular(12.0)).color(p.text_faint)).wrap());
        }
        Frame::new().fill(p.sunk).corner_radius(p.r_panel).inner_margin(Margin::symmetric(12, 10)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 4.0;
            for item in ids.iter().take(6) {
                let place = place_of(item);
                ui.add(egui::Label::new(RichText::new(place).font(theme::mono(12.0)).color(p.text_muted)).truncate());
            }
            if ids.len() > 6 {
                ui.label(RichText::new(format!("and {} more", format::count(ids.len() as u64 - 6))).color(p.text_muted));
            }
        });
        ui.add_space(4.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            if widgets::button_sized(ui, "Delete Permanently", Kind::Danger, true, 34.0).clicked() {
                answer = Some(true);
            }
            if widgets::button_sized(ui, "Cancel", Kind::Normal, true, 34.0).clicked() {
                answer = Some(false);
            }
        });
    });
    // Escape or a click outside is "Cancel", never "Delete".
    if modal.should_close() && answer.is_none() {
        answer = Some(false);
    }
    answer
}
