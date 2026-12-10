//! Explains how to give the app Full Disk Access on macOS.

use super::dialog;
use crate::ui::widgets::{self, Kind};
use crate::ui::{Action, theme};
use eframe::egui::{self, RichText};

/// Explains how to give the app Full Disk Access on macOS.
pub fn full_disk_access(ctx: &egui::Context, actions: &mut Vec<Action>) {
    let p = theme::palette(ctx);
    // A development build runs from a terminal, so macOS asks about that app instead.
    let app = if cfg!(debug_assertions) {
        "Terminal"
    } else {
        "Disk Sweep"
    };
    let (mut close, mut open) = (false, false);
    let dismissed = dialog(
        ctx,
        "full-disk-access",
        "Allow access to protected folders",
        |ui| {
            ui.label(format!(
                "macOS protects some folders (like Mail, Messages, Safari and other apps' data). To include them in the scan, give {app} Full Disk Access:"
            ));
            let steps = [
                "Click “Open System Settings” below. It opens Privacy & Security › Full Disk Access.".to_string(),
                format!("Turn on the switch next to {app}. If it isn't listed, click the + button and choose it."),
                "Confirm with your password or Touch ID if asked.".to_string(),
                format!("Quit {app}, open it again, and scan again."),
            ];
            for (i, step) in steps.iter().enumerate() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(format!("{}.", i + 1)).color(p.text_muted));
                    ui.label(step);
                });
            }
            if cfg!(debug_assertions) {
                ui.label(RichText::new("This is a development build run from a terminal app (Terminal, iTerm, VS Code…), so that app is the one that needs access.").color(p.text_muted));
            }
        },
        |ui| {
            open = widgets::button_sized(ui, "Open System Settings", Kind::Primary, true, 34.0)
                .clicked();
            close = widgets::button_sized(ui, "Close", Kind::Normal, true, 34.0).clicked();
        },
    );
    if open {
        actions.push(Action::OpenFullDiskAccessSettings);
    }
    if close || dismissed {
        actions.push(Action::CloseDialog);
    }
}
