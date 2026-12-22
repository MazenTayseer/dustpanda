//! Notices under the toolbar: an error, folders macOS kept from the scan, a folder being rescanned.

use crate::ui::{Action, format, theme};
use eframe::egui::{self, Margin, Ui};
use kit::frame::{self, Surface, Tone};
use sweep::scan::Session;

/// Problems and notices: an error, folders macOS kept from the scan, a folder being rescanned.
/// Under the top bar they span the window; in a card (the hub) they are rounded strips
/// inset from its edges.
pub fn banners(
    ui: &mut Ui,
    surface: Surface,
    session: &Session,
    error: Option<&str>,
    hide_access_banner: bool,
    actions: &mut Vec<Action>,
) {
    let p = theme::palette(ui.ctx());
    let mut banner =
        |ui: &mut Ui, id: &str, tone: Tone, text: String, buttons: &[(&str, Action)]| {
            let frame = frame::banner_frame(p, tone);
            let frame = match surface {
                Surface::Panels => frame,
                Surface::Card => frame.corner_radius(p.r_control).outer_margin(Margin {
                    left: 12,
                    right: 12,
                    top: 12,
                    bottom: 0,
                }),
            };
            let labels: Vec<&str> = buttons.iter().map(|(label, _)| *label).collect();
            egui::Panel::top(format!("disk-{id}"))
                .frame(frame)
                .show_separator_line(surface == Surface::Panels)
                .show(ui, |ui| {
                    if let Some(i) = frame::banner_content(ui, tone, &text, &labels) {
                        actions.push(buttons[i].1.clone());
                    }
                });
        };

    if let Some(message) = error.or(session.error()) {
        let mut buttons = Vec::new();
        if message.contains("Full Disk Access") {
            buttons.push(("How to Allow Access", Action::ShowFullDiskAccess));
        }
        buttons.push(("Dismiss", Action::DismissError));
        banner(
            ui,
            "error-banner",
            Tone::Caution,
            message.to_string(),
            &buttons,
        );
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
            Tone::Caution,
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
            Tone::Quiet,
            text,
            &[("Cancel", Action::CancelScan)],
        );
    }
}
