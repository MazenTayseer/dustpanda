//! Lists every folder the scan could not read.

use crate::ui::widgets::{self, Kind};
use crate::ui::{Action, theme};
use eframe::egui::{self, Margin, RichText, Stroke};
use flows::dialogs::dialog;
use sweep::scan::Tree;

/// Lists every folder the scan could not read.
pub fn unreadable(ctx: &egui::Context, tree: Option<&Tree>, actions: &mut Vec<Action>) {
    let p = theme::palette(ctx);
    let mut close = false;
    let dismissed = dialog(
        ctx,
        "unreadable",
        "Folders that could not be read",
        |ui| {
            let mut intro =
                "These folders were skipped, so their contents are not included in the totals."
                    .to_string();
            if crate::ui::MAC {
                intro += " macOS locks some system folders for every app, so they stay unreadable even with Full Disk Access.";
            }
            ui.label(RichText::new(intro).color(p.text_muted));
            egui::Frame::new()
                .stroke(Stroke::new(1.0, p.border))
                .corner_radius(theme::RADIUS_PANEL)
                .inner_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .max_height(260.0)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            for id in tree.map(|t| t.unreadable()).unwrap_or_default() {
                                let tree = tree.unwrap();
                                let mut text = tree.path(id).display().to_string();
                                if tree.node(id).flags.privacy_blocked {
                                    text += "  (needs Full Disk Access)";
                                }
                                ui.add(
                                    egui::Label::new(RichText::new(text).font(theme::mono(12.0)))
                                        .selectable(true),
                                );
                            }
                        });
                });
        },
        |ui| close = widgets::button_sized(ui, "Close", Kind::Normal, true, 34.0).clicked(),
    );
    if close || dismissed {
        actions.push(Action::CloseDialog);
    }
}
