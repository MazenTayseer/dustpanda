//! Explains the space in use that is in none of the scanned folders.

use crate::ui::widgets::{self, Kind};
use crate::ui::{Action, format, theme};
use eframe::egui::{self, Align, Layout, Rect, RichText, Sense, Ui, WidgetInfo, pos2, vec2};
use flows::dialogs::dialog;
use sweep::scan::Summary;

/// What's in the hidden space: a bar of the disk, and each part with why it is there.
pub fn hidden_space(ctx: &egui::Context, summary: &Summary, actions: &mut Vec<Action>) {
    let Some(space) = summary.hidden else {
        actions.push(Action::CloseDialog);
        return;
    };
    let p = theme::palette(ctx);
    let mut close = false;
    let (used, found, hidden) = (
        format::bytes(space.used),
        format::bytes(space.in_folders()),
        format::bytes(space.hidden),
    );
    let locked = summary.unreadable_count;
    let dismissed = dialog(
        ctx,
        "hidden-space",
        "Hidden space",
        |ui| {
            ui.label(
                RichText::new(format!(
                    "macOS says {used} of this disk is in use. Dustpanda found {found} of it in folders. The other {hidden} is hidden: some always is, and Dustpanda can’t clean it."
                ))
                .color(p.text_muted),
            );
            bar(ui, space.in_folders(), space.hidden);
            ui.horizontal(|ui| {
                let small = theme::text::small();
                ui.label(
                    RichText::new(format!("{found} in folders"))
                        .font(small)
                        .color(p.text_muted),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("{hidden} hidden")).font(theme::text::small_strong()),
                    );
                });
            });
            ui.add_space(6.0);
            if space.own_volumes > 0 {
                part(
                    ui,
                    "macOS’s own volumes",
                    space.own_volumes,
                    "Startup files, swap memory and updates, kept apart from your folders.",
                );
                ui.separator();
            }
            let (name, what) = if locked > 0 {
                (
                    "Locked folders and the rest",
                    format!(
                        "What’s inside {} Dustpanda can’t open, plus snapshots and what every disk uses to keep track of files. macOS doesn’t say how much each takes, and clears snapshots by itself when the disk fills up.",
                        format::plural(locked, "folder")
                    ),
                )
            } else {
                (
                    "Snapshots and the rest",
                    "Snapshots, plus what every disk uses to keep track of files. macOS clears snapshots by itself when the disk fills up.".to_string(),
                )
            };
            part(ui, name, space.rest(), &what);
            if locked > 0 {
                let see = if locked == 1 {
                    "See the Locked Folder".to_string()
                } else {
                    format!("See the {} Locked Folders", format::count(locked))
                };
                if widgets::link(ui, &see, 13.0).clicked() {
                    actions.push(Action::ShowLocked);
                }
            }
        },
        |ui| close = widgets::button_sized(ui, "Close", Kind::Primary, true, 34.0).clicked(),
    );
    if close || dismissed {
        actions.push(Action::CloseDialog);
    }
}

/// The disk as one bar: what is in folders, then the hidden part, striped.
fn bar(ui: &mut Ui, found: u64, hidden: u64) {
    let p = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 14.0), Sense::hover());
    let label = format!(
        "{} in folders, {} hidden",
        format::bytes(found),
        format::bytes(hidden)
    );
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Image, true, &label));
    let share = hidden as f32 / (found + hidden).max(1) as f32;
    // Never too thin to see that it is striped, nor the whole bar.
    let width = (rect.width() * share).clamp(14.0, rect.width() - 14.0);
    let split = rect.right() - width;
    let folders = Rect::from_min_max(rect.min, pos2(split - 2.0, rect.bottom()));
    ui.painter()
        .rect_filled(folders, 3, p.text_muted.gamma_multiply(0.55));
    let rest = Rect::from_min_max(pos2(split, rect.top()), rect.max);
    widgets::paint_hatch_swatch(ui.painter(), rest, p);
}

/// One part of the hidden space: its name and size, and what it is.
fn part(ui: &mut Ui, name: &str, size: u64, what: &str) {
    let p = theme::palette(ui.ctx());
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        ui.horizontal(|ui| {
            ui.label(RichText::new(name).font(theme::text::strong()));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(format::bytes(size)).font(theme::text::strong()));
            });
        });
        ui.scope(|ui| {
            ui.set_max_width(ui.available_width() - 64.0);
            ui.label(
                RichText::new(what)
                    .font(theme::text::small())
                    .color(p.text_muted),
            );
        });
    });
}
