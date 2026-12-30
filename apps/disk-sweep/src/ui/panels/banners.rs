//! Notices under the toolbar: an error, private folders the scan skipped, a folder being rescanned.

use crate::ui::{Action, format, theme};
use eframe::egui::{self, Ui};
use kit::frame::{self, Surface, Tone};
use sweep::scan::Session;

/// Problems and notices: an error, private folders the scan skipped, a folder being rescanned.
/// Rounded strips, level with the panels under them. `access` is whether the app has Full
/// Disk Access now, which may be on since the scan.
pub fn banners(
    ui: &mut Ui,
    surface: Surface,
    session: &Session,
    error: Option<&str>,
    access: Option<bool>,
    hide_access_banner: bool,
    actions: &mut Vec<Action>,
) {
    let p = theme::palette(ui.ctx());
    let mut banner =
        |ui: &mut Ui, id: &str, tone: Tone, text: String, buttons: &[(&str, Action)]| {
            let frame = frame::banner_frame(p, tone).outer_margin(surface.banner_margin());
            let labels: Vec<&str> = buttons.iter().map(|(label, _)| *label).collect();
            egui::Panel::top(format!("disk-{id}"))
                .frame(frame)
                .show_separator_line(false)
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
    // Only the folders Full Disk Access would open: for the others there is nothing to do.
    let private = session.summary().map_or(0, |s| s.needs_access_count);
    if private > 0 && !hide_access_banner && !session.is_scanning() {
        let were = if private == 1 { "was" } else { "were" };
        let root = session.summary().map(|s| s.root_path.clone());
        let (tone, text, act) = match root.filter(|_| access == Some(true)) {
            Some(root) => (
                Tone::Quiet,
                format!(
                    "Full Disk Access is on. Scan again to include the {} skipped before.",
                    format::plural(private, "private folder")
                ),
                ("Scan Again", Action::Scan(root)),
            ),
            None => (
                Tone::Caution,
                format!(
                    "{} {were} skipped. Full Disk Access lets Dustpanda read {}.",
                    format::plural(private, "private folder"),
                    if private == 1 { "it" } else { "them" }
                ),
                ("How to Allow Access", Action::ShowFullDiskAccess),
            ),
        };
        let buttons = [act, ("Dismiss", Action::HideAccessBanner)];
        banner(ui, "access-banner", tone, text, &buttons);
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
