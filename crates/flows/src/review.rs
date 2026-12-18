//! The review before anything is removed: the items, with warnings for delicate ones and
//! protected ones refused, then a choice between the Trash and deleting permanently.
//! Deleting permanently always asks once more, and so does an item that couldn't go to the Trash.

use crate::{Event, Marks};
use egui::{self, Frame, Margin, RichText, Stroke, Vec2};
use kit::widgets::icons::{self, Icon};
use kit::widgets::{self, Kind};
use kit::{format, theme};
use std::collections::HashSet;
use sweep::scan::{NodeId, NodeKind, Tree};
use sweep::system::protection::{self, Protection};
use sweep::system::removal::Removal;

/// Items waiting for the user to choose how to remove them.
pub struct Review {
    rows: Vec<(NodeId, Protection)>,
    unchecked: HashSet<NodeId>,
    /// True when the items come from the collector (they can be taken out of it here).
    from_collector: bool,
    /// Set while asking "Delete permanently?": the items about to be deleted.
    confirm_delete: Option<Vec<NodeId>>,
    /// True when the user asked to delete straight away (the list is skipped).
    delete_only: bool,
    /// Set when these items couldn't go to the Trash: why, to show while offering to
    /// delete them permanently instead.
    trash_failed: Option<String>,
}

impl Review {
    /// `delete` opens straight at the "Delete permanently?" question.
    pub fn new(tree: &Tree, ids: &[NodeId], from_collector: bool, delete: bool) -> Self {
        let rows: Vec<(NodeId, Protection)> = ids
            .iter()
            .filter(|&&id| tree.contains(id))
            .map(|&id| {
                let protection = if id == Tree::ROOT {
                    Protection::Blocked("This is the scanned folder itself.".into())
                } else {
                    protection::check_here(&tree.path(id))
                };
                (id, protection)
            })
            .collect();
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

    fn chosen(&self) -> Vec<NodeId> {
        self.rows
            .iter()
            .filter(|(id, protection)| {
                !matches!(protection, Protection::Blocked(_)) && !self.unchecked.contains(id)
            })
            .map(|(id, _)| *id)
            .collect()
    }
}

/// The review dialog, or the "Delete permanently?" question when it is being asked.
pub fn review(
    ctx: &egui::Context,
    tree: &Tree,
    marks: &dyn Marks,
    review: &mut Review,
    events: &mut Vec<Event>,
) {
    if let Some(ids) = review.confirm_delete.clone() {
        if let Some(confirmed) =
            confirm_delete(ctx, tree, marks, &ids, review.trash_failed.as_deref())
        {
            if confirmed {
                events.push(Event::Remove(ids, Removal::Delete));
            } else if review.delete_only {
                events.push(Event::CancelRemoval);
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
    let modal = egui::Modal::new(egui::Id::unique("review")).frame(frame).backdrop_color(theme::backdrop(p)).show(ctx, |ui| {
        ui.set_width(620.0);
        let ids: Vec<NodeId> = review.rows.iter().map(|(id, _)| *id).collect();
        let (title, blurb) = marks.review_heading(&ids).unwrap_or_else(|| {
            let title = match review.rows.as_slice() {
                [(id, _)] => format!("Remove “{}”?", crate::name_of(marks, tree, *id)),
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
            for (id, protection) in &review.rows {
                let id = *id;
                ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top(), Stroke::new(1.0, p.border));
                Frame::new().inner_margin(Margin::symmetric(24, 10)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let blocked = matches!(protection, Protection::Blocked(_));
                        let mut checked = !blocked && !review.unchecked.contains(&id);
                        let name = crate::name_of(marks, tree, id);
                        if ui.add_enabled(!blocked, egui::Checkbox::without_text(&mut checked)).on_hover_text(format!("Include {name}")).changed() {
                            if checked {
                                review.unchecked.remove(&id);
                            } else {
                                review.unchecked.insert(id);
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
                            // What the app has to say about it (Dev Sweep: how it comes back).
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
                                remove = Some(id);
                            }
                            ui.label(RichText::new(format::bytes(crate::size_of(marks, tree, id))).font(theme::mono(12.0)).color(ink));
                        });
                    });
                });
            }
            if let Some(id) = remove {
                review.rows.retain(|(other, _)| *other != id);
                events.push(Event::RemoveFromCleanup(id));
            }
        });

        let chosen = review.chosen();
        let freed: u64 = chosen.iter().map(|&id| crate::size_of(marks, tree, id)).sum();
        let count = marks.review_count(&chosen).unwrap_or_else(|| format!("in {}", format::plural(chosen.len() as u64, "item")));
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
                    let label = marks.remove_labels(&chosen).map(|(_, button)| button);
                    if widgets::button_sized(ui, label.as_deref().unwrap_or("Move to Trash"), Kind::Primary, enabled, 34.0).clicked() {
                        events.push(Event::Remove(chosen.clone(), Removal::Trash));
                    }
                    if widgets::button_sized(ui, "Delete Permanently…", Kind::DangerOutline, enabled, 34.0).clicked() {
                        review.confirm_delete = Some(chosen.clone());
                    }
                    if widgets::button_sized(ui, "Cancel", Kind::Normal, true, 34.0).clicked() {
                        events.push(Event::CancelRemoval);
                    }
                });
            });
        });
    });
    if modal.should_close() || review.rows.is_empty() {
        events.push(Event::CancelRemoval);
    }
}

/// "Delete permanently?" Returns Some(true) to delete, Some(false) to go back, None while it is open.
/// `trash_failed` is why the items couldn't go to the Trash, when that is why we ask.
fn confirm_delete(
    ctx: &egui::Context,
    tree: &Tree,
    marks: &dyn Marks,
    ids: &[NodeId],
    trash_failed: Option<&str>,
) -> Option<bool> {
    let p = theme::palette(ctx);
    let mut answer = None;
    let frame = Frame::new()
        .fill(p.bg)
        .corner_radius(p.r_dialog)
        .inner_margin(24)
        .shadow(ctx.global_style().visuals.window_shadow);
    let modal = egui::Modal::new(egui::Id::unique("confirm-delete")).frame(frame).backdrop_color(theme::backdrop(p)).show(ctx, |ui| {
        ui.set_width(440.0);
        ui.spacing_mut().item_spacing.y = 12.0;
        let (badge, _) = ui.allocate_exact_size(Vec2::splat(40.0), egui::Sense::hover());
        ui.painter().rect_filled(badge, 10, p.danger.gamma_multiply(0.16));
        icons::paint(ui.painter(), badge.shrink(10.0), Icon::Trash, p.danger);
        let title = match (ids, trash_failed) {
            ([id], Some(_)) => format!("“{}” can't go to the Trash", crate::name_of(marks, tree, *id)),
            (_, Some(_)) => format!("{} can't go to the Trash", format::plural(ids.len() as u64, "item")),
            ([id], None) => format!("Delete “{}” permanently?", crate::name_of(marks, tree, *id)),
            _ => format!("Delete {} permanently?", format::plural(ids.len() as u64, "item")),
        };
        ui.label(RichText::new(title).font(theme::bold(19.0)));
        let freed: u64 = ids.iter().map(|&id| crate::size_of(marks, tree, id)).sum();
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
            for &id in ids.iter().take(6) {
                let place = marks.place(id).unwrap_or_else(|| tree.path(id).display().to_string());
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
