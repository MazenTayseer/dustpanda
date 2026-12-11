//! The menu under the arrow of "Scan Folder…": the places and recent scans, for jumping to
//! another scan without going back to the start screen.

use super::app::{Action, Places, RecentScan};
use eframe::egui::Ui;
use kit::format;
use kit::widgets::icons::Icon;
use kit::widgets::menu;
use std::path::Path;

pub fn show(
    ui: &mut Ui,
    places: &Places,
    recent: &[RecentScan],
    current: Option<&Path>,
    actions: &mut Vec<Action>,
) {
    ui.set_width(280.0);
    ui.spacing_mut().item_spacing.y = 0.0;
    let mut pick = |ui: &mut Ui, path: &Path| {
        actions.push(Action::Scan(path.to_path_buf()));
        ui.close();
    };

    menu::heading(ui, "Places");
    let fixed = [
        (Icon::Home, "Home", &places.home),
        (Icon::Folder, "Developer", &places.developer),
        (Icon::Folder, "Xcode Build Data", &places.derived_data),
    ];
    for (icon, name, path) in fixed {
        if let Some(path) = path
            && menu::row(ui, icon, name, "", current == Some(path.as_path()))
                .on_hover_text(format!("Scan {}", path.display()))
                .clicked()
        {
            pick(ui, path);
        }
    }
    if recent.is_empty() {
        return;
    }
    ui.add_space(6.0);
    ui.separator();
    ui.add_space(2.0);
    menu::heading(ui, "Recent");
    for scan in recent {
        let junk = format::bytes(scan.junk);
        let current = current == Some(scan.path.as_path());
        if menu::row(
            ui,
            Icon::Folder,
            &super::file_name(&scan.path),
            &junk,
            current,
        )
        .on_hover_text(format!("Scan {} again", scan.path.display()))
        .clicked()
        {
            pick(ui, &scan.path);
        }
    }
    ui.add_space(6.0);
    ui.separator();
    ui.add_space(2.0);
    if menu::row(ui, Icon::Close, "Clear Recent", "", false).clicked() {
        actions.push(Action::ClearRecent);
        ui.close();
    }
}
