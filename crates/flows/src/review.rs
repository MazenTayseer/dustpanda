//! The review before anything is removed: the items, with warnings for delicate ones and
//! protected ones refused, then a choice between the Trash and deleting permanently.
//! Deleting permanently always asks once more, and so do an item that couldn't go to the
//! Trash and one its tool clears for good (`Marks::for_good`). An item in use is held back
//! until it is free (`Marks::held`).
//!
//! A review usually holds one app's items. The hub's holds several apps' at once (its
//! shared Cleanup basket): each app is a `Part`, and what the person does is reported
//! with the index of the part it is for.

use crate::{Event, Marks, Picks};
use egui::{self, Frame, Margin, RichText, Stroke, Vec2};
use kit::widgets::icons::{self, Icon};
use kit::widgets::{self, Kind, Tick};
use kit::{format, theme};
use std::collections::HashSet;
use sweep::scan::{NodeId, NodeKind, Tree};
use sweep::system::protection::{Context, Protection};
use sweep::system::removal::{self, Removal};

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
    /// Set while asking once more: what is about to happen, and to which items.
    confirm: Option<(Confirm, Vec<Item>)>,
    /// True when the user asked to delete straight away (the list is skipped).
    delete_only: bool,
    /// Set when these items couldn't go to the Trash: why, to show while offering to
    /// delete them permanently instead.
    trash_failed: Option<String>,
}

/// What the second question is about.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Confirm {
    /// "Delete permanently?": everything chosen.
    Delete,
    /// "Clear for good?": some of what is chosen has no way back, though the rest goes to
    /// the Trash.
    Clear,
}

impl Review {
    /// `delete` opens straight at the "Delete permanently?" question.
    pub fn new(tree: &Tree, ids: &[NodeId], delete: bool) -> Self {
        Review::of_rows(rows(0, tree, ids, &Context::here()), delete)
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
        Review::of_rows(rows, false)
    }

    fn of_rows(rows: Vec<(Item, Protection)>, delete: bool) -> Self {
        let mut review = Review {
            rows,
            unchecked: HashSet::new(),
            confirm: None,
            delete_only: false,
            trash_failed: None,
        };
        if delete {
            let chosen = review.chosen(|_| false);
            if !chosen.is_empty() {
                review.confirm = Some((Confirm::Delete, chosen));
                review.delete_only = true;
            }
        }
        review
    }

    /// Asks whether to delete permanently the items that couldn't go to the Trash.
    pub fn after_trash_failed(tree: &Tree, ids: &[NodeId], reason: String) -> Self {
        let mut review = Review::new(tree, ids, true);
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

    /// What is ticked and may go now: not what is protected, nor what `held` holds back.
    fn chosen(&self, held: impl Fn(&Item) -> bool) -> Vec<Item> {
        self.rows
            .iter()
            .filter(|(item, protection)| {
                !matches!(protection, Protection::Blocked(_))
                    && !self.unchecked.contains(item)
                    && !held(item)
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
                removal::protection_of(tree, id, context)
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
            .then(|| ("Review & Clear…".into(), "Clear & Move to Trash…".into())),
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
    if let Some((what, items)) = review.confirm.clone() {
        let answer = match what {
            Confirm::Delete => {
                confirm_delete(ctx, id, parts, &items, review.trash_failed.as_deref())
            }
            Confirm::Clear => confirm_clear(ctx, id, parts, &items),
        };
        if let Some(confirmed) = answer {
            if confirmed {
                let how = match what {
                    Confirm::Delete => Removal::Delete,
                    Confirm::Clear => Removal::Trash,
                };
                remove(parts, &items, how, events);
            } else if review.delete_only {
                events.push((0, Event::CancelRemoval));
            } else {
                review.confirm = None;
            }
        }
        return;
    }

    let p = theme::palette(ctx);
    let frame = Frame::new()
        .fill(p.bg)
        .corner_radius(theme::radius::DIALOG)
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
            ui.label(RichText::new(title).font(theme::text::title()));
            ui.add_space(2.0);
            ui.label(RichText::new(blurb).color(p.text_muted));
        });

        egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
            let mut last_part = None;
            let items: Vec<Item> = review.rows.iter().map(|(item, _)| *item).collect();
            let names = names(parts, &items);
            for ((item, protection), name) in review.rows.iter().zip(&names) {
                let (part, id) = *item;
                let Part { name: part_name, tree, marks } = parts[part];
                // With several apps, each app's rows sit under its name.
                if parts.len() > 1 && last_part != Some(part) {
                    last_part = Some(part);
                    Frame::new().inner_margin(Margin { left: 24, right: 24, top: 12, bottom: 6 }).show(ui, |ui| {
                        ui.label(RichText::new(part_name).font(theme::text::caption_strong()).color(p.text_muted));
                    });
                }
                ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top(), Stroke::new(1.0, p.border));
                Frame::new().inner_margin(Margin::symmetric(24, 10)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let blocked = matches!(protection, Protection::Blocked(_));
                        let held = marks.held(id).filter(|_| !blocked);
                        let stays = blocked || held.is_some();
                        let (space, _) = ui.allocate_exact_size(Vec2::splat(20.0), egui::Sense::hover());
                        if stays {
                            // It can't go now, so a lock stands where the tick would.
                            icons::paint(ui.painter(), space.shrink(2.0), Icon::Lock, p.text_muted);
                        } else {
                            let included = !review.unchecked.contains(item);
                            let tick = if included { Tick::On } else { Tick::Off };
                            let words = widgets::TickWords {
                                label: &format!("Include {name}"),
                                tick: "Include it",
                                untick: "Leave it out",
                            };
                            if widgets::tick_box(ui, space.center(), ("include", part, id), tick, &words) {
                                if included {
                                    review.unchecked.insert(*item);
                                } else {
                                    review.unchecked.remove(item);
                                }
                            }
                        }
                        let free = held.as_ref().and_then(|hold| hold.free.as_deref());
                        // Room for the size on the right, and for the button when there is one.
                        let free_width = free.map_or(0.0, |label| {
                            ui.painter().layout_no_wrap(label.into(), theme::text::label(), p.text).size().x + 44.0
                        });
                        let node = tree.node(id);
                        let ink = if stays { p.text_faint } else { p.text };
                        ui.vertical(|ui| {
                            ui.set_width(ui.available_width() - 120.0 - free_width);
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
                                ui.add(egui::Label::new(RichText::new(name).font(theme::text::label()).color(ink)).truncate());
                            });
                            let place = marks.place(id).unwrap_or_else(|| tree.path(id).display().to_string());
                            ui.add(egui::Label::new(RichText::new(place).font(theme::mono(11.0)).color(p.text_faint)).truncate());
                            // What the app has to say about it (Dustpanda Dev: how it comes back).
                            if let Some(note) = marks.note(id) {
                                ui.label(RichText::new(note).font(theme::text::caption()).color(p.text_muted));
                            }
                            let note = match protection {
                                Protection::Blocked(why) => format!("Protected: {why}"),
                                Protection::Caution(why) => format!("Careful: {why}"),
                                Protection::Allowed => {
                                    let hold = held.as_ref().map(|hold| hold.why.clone());
                                    match hold.or_else(|| marks.for_good(id)).or_else(|| marks.caution(id)) {
                                        Some(caution) => caution,
                                        None => return,
                                    }
                                }
                            };
                            ui.label(RichText::new(note).font(theme::text::caption()).color(p.caution));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if let Some(free) = free
                                && widgets::button_sized(ui, free, Kind::Normal, true, 30.0).clicked()
                            {
                                events.push((part, Event::Free(id)));
                            }
                            ui.label(RichText::new(format::bytes(crate::size_of(marks, tree, id))).font(theme::text::code()).color(ink));
                        });
                    });
                });
            }
        });

        let chosen = review.chosen(|&(part, id)| parts[part].marks.held(id).is_some());
        let freed = freed(parts, &chosen);
        let count = match parts {
            [part] => part.marks.review_count(&ids_of(&chosen, 0)),
            _ => None,
        };
        let count = count.unwrap_or_else(|| format!("in {}", format::plural(chosen.len() as u64, "item")));
        let footer = egui::CornerRadius { nw: 0, ne: 0, sw: theme::radius::DIALOG, se: theme::radius::DIALOG };
        Frame::new().fill(p.sunk).inner_margin(Margin::symmetric(24, 18)).corner_radius(footer).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.label(RichText::new(format::bytes(freed)).font(theme::medium(22.0)));
                    ui.label(RichText::new(count).font(theme::text::caption()).color(p.text_muted));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    let enabled = !chosen.is_empty();
                    let for_good = |&(part, id): &Item| parts[part].marks.for_good(id).is_some();
                    let per_part: Vec<(&dyn Marks, Vec<NodeId>)> = parts.iter().enumerate().map(|(i, part)| (part.marks, ids_of(&chosen, i))).collect();
                    let label = remove_labels(&per_part).map(|(_, button)| button);
                    if widgets::button_sized(ui, label.as_deref().unwrap_or("Move to Trash"), Kind::Primary, enabled, 34.0).clicked() {
                        if chosen.iter().any(for_good) {
                            review.confirm = Some((Confirm::Clear, chosen.clone()));
                        } else {
                            remove(parts, &chosen, Removal::Trash, events);
                        }
                    }
                    // Nothing to choose between when none of it can go to the Trash.
                    let all_for_good = enabled && chosen.iter().all(for_good);
                    if !all_for_good && widgets::button_sized(ui, "Delete Permanently…", Kind::DangerOutline, enabled, 34.0).clicked() {
                        review.confirm = Some((Confirm::Delete, chosen.clone()));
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
    items: &[Item],
    trash_failed: Option<&str>,
) -> Option<bool> {
    let one = items.len() == 1;
    let what = named(parts, items);
    let freed = format::bytes(freed(parts, items));
    let title = match trash_failed {
        Some(_) => format!("{what} can’t go to the Trash"),
        None => format!("Delete {what} permanently?"),
    };
    let (it, it_is, they) = if one {
        ("it", "it’s", "it")
    } else {
        ("them", "they’re", "they")
    };
    let body = match trash_failed {
        Some(_) => format!(
            "The drive {it_is} on may not have a Trash. Nothing was removed yet. You can delete {it} permanently instead, but then {they} can’t be recovered. {freed} will be freed right away."
        ),
        None => format!(
            "{} won’t go to the Trash and can’t be recovered. {freed} will be freed right away.",
            if one { "It" } else { "They" }
        ),
    };
    confirm(
        ctx,
        id.with("confirm-delete"),
        &title,
        &body,
        trash_failed,
        &places(parts, items),
        "Delete Permanently",
    )
}

/// "Clear for good?" for the chosen items that have no way back, naming only those. Returns
/// as `confirm_delete` does.
fn confirm_clear(
    ctx: &egui::Context,
    id: egui::Id,
    parts: &[Part<'_>],
    items: &[Item],
) -> Option<bool> {
    let lost: Vec<Item> = items
        .iter()
        .copied()
        .filter(|&(part, id)| parts[part].marks.for_good(id).is_some())
        .collect();
    let rest = items.len() - lost.len();
    let (they, are) = if lost.len() == 1 {
        ("It skips", "it")
    } else {
        ("They skip", "they")
    };
    let mut body = format!(
        "{they} the Trash, so {are} can’t be recovered. {} will be freed right away.",
        format::bytes(freed(parts, &lost))
    );
    if rest > 0 {
        body.push_str(&format!(
            " The other {} to the Trash.",
            if rest == 1 {
                "item goes".to_string()
            } else {
                format!("{} items go", format::count(rest as u64))
            }
        ));
    }
    confirm(
        ctx,
        id.with("confirm-clear"),
        &format!("Clear {} for good?", named(parts, &lost)),
        &body,
        None,
        &cleared_by(parts, &lost),
        "Clear for Good",
    )
}

/// "“target”", or "3 items".
fn named(parts: &[Part<'_>], items: &[Item]) -> String {
    match items {
        [(part, id)] => {
            let Part { tree, marks, .. } = parts[*part];
            format!("“{}”", crate::name_of(marks, tree, *id))
        }
        _ => format::plural(items.len() as u64, "item"),
    }
}

/// The space `items` take together.
fn freed(parts: &[Part<'_>], items: &[Item]) -> u64 {
    items
        .iter()
        .map(|&(part, id)| crate::size_of(parts[part].marks, parts[part].tree, id))
        .sum()
}

/// Where each of `items` is.
fn places(parts: &[Part<'_>], items: &[Item]) -> Vec<String> {
    items
        .iter()
        .map(|&(part, id)| {
            let Part { tree, marks, .. } = parts[part];
            marks
                .place(id)
                .unwrap_or_else(|| tree.path(id).display().to_string())
        })
        .collect()
}

/// Each of `items` by name, with what clears it ("Unused images · docker image prune -a").
fn cleared_by(parts: &[Part<'_>], items: &[Item]) -> Vec<String> {
    names(parts, items)
        .into_iter()
        .zip(places(parts, items))
        .map(|(name, place)| format!("{name} · {place}"))
        .collect()
}

/// The items' names, told apart when some are the same.
fn names(parts: &[Part<'_>], items: &[Item]) -> Vec<String> {
    let items: Vec<_> = items
        .iter()
        .map(|&(part, id)| (parts[part].marks, parts[part].tree, id))
        .collect();
    crate::names::names_of(&items)
}

/// The question before something that can't be undone: what will happen (and `reason`, why
/// it is asked), the first few `places` it happens to, and `action` in red beside Cancel.
fn confirm(
    ctx: &egui::Context,
    id: egui::Id,
    title: &str,
    body: &str,
    reason: Option<&str>,
    places: &[String],
    action: &str,
) -> Option<bool> {
    let p = theme::palette(ctx);
    let mut answer = None;
    let frame = Frame::new()
        .fill(p.bg)
        .corner_radius(theme::radius::DIALOG)
        .inner_margin(24)
        .shadow(ctx.global_style().visuals.window_shadow);
    let modal = egui::Modal::new(id)
        .frame(frame)
        .backdrop_color(theme::backdrop(p))
        .show(ctx, |ui| {
            ui.set_width(440.0);
            ui.spacing_mut().item_spacing.y = 12.0;
            let (badge, _) = ui.allocate_exact_size(Vec2::splat(40.0), egui::Sense::hover());
            ui.painter()
                .rect_filled(badge, 10, p.danger.gamma_multiply(0.16));
            icons::paint(ui.painter(), badge.shrink(10.0), Icon::Trash, p.danger);
            ui.label(RichText::new(title).font(theme::text::title()));
            ui.label(RichText::new(body).color(p.text_muted));
            if let Some(reason) = reason {
                let reason = RichText::new(reason)
                    .font(theme::text::caption())
                    .color(p.text_faint);
                ui.add(egui::Label::new(reason).wrap());
            }
            Frame::new()
                .fill(p.sunk)
                .corner_radius(theme::radius::PANEL)
                .inner_margin(Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 4.0;
                    for place in places.iter().take(6) {
                        let place = RichText::new(place)
                            .font(theme::text::code())
                            .color(p.text_muted);
                        ui.add(egui::Label::new(place).truncate());
                    }
                    if places.len() > 6 {
                        let more = format::count(places.len() as u64 - 6);
                        ui.label(RichText::new(format!("and {more} more")).color(p.text_muted));
                    }
                });
            ui.add_space(4.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                if widgets::button_sized(ui, action, Kind::Danger, true, 34.0).clicked() {
                    answer = Some(true);
                }
                if widgets::button_sized(ui, "Cancel", Kind::Normal, true, 34.0).clicked() {
                    answer = Some(false);
                }
            });
        });
    // Escape or a click outside is "Cancel", never the red button.
    if modal.should_close() && answer.is_none() {
        answer = Some(false);
    }
    answer
}
