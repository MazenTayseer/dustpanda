//! The menu under the arrow of "Scan Folder…": the places and recent scans, for jumping to
//! another scan without going back to the start screen.

use super::screen::{Action, Places, RecentScan};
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
    let mut pick = |ui: &mut Ui, path: &Path| {
        actions.push(Action::Scan(path.to_path_buf()));
        ui.close();
    };

    menu::heading(ui, "Places");
    let fixed = [
        (Icon::Home, "Home", &places.home),
        (Icon::Folder, "Developer", &places.developer),
    ];
    for (icon, name, path) in fixed {
        if let Some(path) = path
            && menu::Item::new(icon, name)
                .current(current == Some(path.as_path()))
                .show(ui)
                .on_hover_text(format!("Scan {}", path.display()))
                .clicked()
        {
            pick(ui, path);
        }
    }
    if recent.is_empty() {
        return;
    }
    menu::separator(ui);
    menu::heading(ui, "Recent");
    for scan in recent {
        let junk = format::bytes(scan.junk);
        let current = current == Some(scan.path.as_path());
        if menu::Item::new(Icon::Folder, &super::file_name(&scan.path))
            .value(&junk)
            .current(current)
            .show(ui)
            .on_hover_text(format!("Scan {} again", scan.path.display()))
            .clicked()
        {
            pick(ui, &scan.path);
        }
    }
    menu::separator(ui);
    if menu::Item::new(Icon::Close, "Clear Recent")
        .show(ui)
        .clicked()
    {
        actions.push(Action::ClearRecent);
        ui.close();
    }
}
