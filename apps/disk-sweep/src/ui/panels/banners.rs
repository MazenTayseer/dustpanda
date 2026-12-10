//! Notices under the toolbar: an error, folders macOS kept from the scan, a folder being rescanned.

use crate::scan::Session;
use crate::ui::widgets::{self, Kind};
use crate::ui::{Action, format, theme};
use eframe::egui::{self, Align, Frame, Layout, Margin, RichText, Stroke, Ui};

/// Problems and notices: an error, folders macOS kept from the scan, a folder being rescanned.
pub fn banners(
    ui: &mut Ui,
    session: &Session,
    error: Option<&str>,
    hide_access_banner: bool,
    actions: &mut Vec<Action>,
) {
    let p = theme::palette(ui.ctx());
    let mut banner =
        |ui: &mut Ui, id: &str, warning: bool, text: String, buttons: &[(&str, Action)]| {
            let (fill, line) = if warning {
                (p.warning_bg, p.warning_border)
            } else {
                (p.sunk, p.border)
            };
            egui::Panel::top(id.to_string())
                .frame(
                    Frame::new()
                        .fill(fill)
                        .inner_margin(Margin::symmetric(16, 8))
                        .stroke(Stroke::new(1.0, line)),
                )
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            for (label, action) in buttons.iter().rev() {
                                if widgets::button_sized(ui, label, Kind::Normal, true, 26.0)
                                    .clicked()
                                {
                                    actions.push(action.clone());
                                }
                            }
                            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                ui.add(egui::Label::new(RichText::new(text).color(p.text)).wrap());
                            });
                        });
                    });
                });
        };

    if let Some(message) = error.or(session.error()) {
        let mut buttons = Vec::new();
        if message.contains("Full Disk Access") {
            buttons.push(("How to Allow Access", Action::ShowFullDiskAccess));
        }
        buttons.push(("Dismiss", Action::DismissError));
        banner(ui, "error-banner", true, message.to_string(), &buttons);
    }
    let blocked = session.summary().map_or(0, |s| s.privacy_blocked_count);
    if blocked > 0 && !hide_access_banner && !session.is_scanning() {
        let text = format!(
            "{} protected by macOS privacy settings could not be scanned, so the totals are lower than the real usage.",
            format::plural(blocked, "folder")
        );
        banner(
            ui,
            "access-banner",
            true,
            text,
            &[
                ("How to Allow Access", Action::ShowFullDiskAccess),
                ("Dismiss", Action::HideAccessBanner),
            ],
        );
    }
    if let Some(status) = session.status().filter(|s| !s.is_new_scan) {
        let text = format!(
            "Rescanning {} · {}",
            status.path.display(),
            format::plural(status.files, "file")
        );
        banner(
            ui,
            "rescan-banner",
            false,
            text,
            &[("Cancel", Action::CancelScan)],
        );
    }
}
