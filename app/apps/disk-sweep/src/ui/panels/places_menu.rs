//! The menu under the arrow of "Scan Folder…": the disks, the home folder and recent scans,
//! for jumping to another scan without going back to the start screen.

use crate::ui::widgets::icons::Icon;
use crate::ui::widgets::menu;
use crate::ui::{Action, Places, RecentScan, file_name, format};
use eframe::egui::Ui;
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

    menu::heading(ui, "Locations");
    for volume in &places.volumes {
        let free = format!("{} free", format::bytes(volume.available_bytes));
        let path = Path::new(&volume.mount_point);
        if menu::Item::new(Icon::Disk, &volume.name)
            .value(&free)
            .current(current == Some(path))
            .show(ui)
            .on_hover_text(format!("Scan {}", volume.mount_point))
            .clicked()
        {
            pick(ui, path);
        }
    }
    if let Some(home) = &places.home
        && menu::Item::new(Icon::Home, "Home")
            .current(current == Some(home.as_path()))
            .show(ui)
            .on_hover_text(format!("Scan {}", home.display()))
            .clicked()
    {
        pick(ui, home);
    }

    if !recent.is_empty() {
        menu::separator(ui);
        menu::heading(ui, "Recent");
        for scan in recent {
            let size = format::bytes(scan.total_size);
            let name = file_name(&scan.path);
            if menu::Item::new(Icon::Folder, &name)
                .value(&size)
                .current(current == Some(scan.path.as_path()))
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
}
