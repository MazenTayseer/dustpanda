//! The menu under the arrow of "Scan Folder…": the disks, the home folder and recent scans,
//! for jumping to another scan without going back to the start screen.

use crate::ui::widgets::icons::Icon;
use crate::ui::widgets::menu;
use crate::ui::{Action, Places, RecentScan, file_name, format};
use eframe::egui::Ui;
use std::path::Path;

const WIDTH: f32 = 280.0;

pub fn show(
    ui: &mut Ui,
    places: &Places,
    recent: &[RecentScan],
    current: Option<&Path>,
    actions: &mut Vec<Action>,
) {
    ui.set_width(WIDTH);
    ui.spacing_mut().item_spacing.y = 0.0;
    let mut pick = |ui: &mut Ui, path: &Path| {
        actions.push(Action::Scan(path.to_path_buf()));
        ui.close();
    };

    menu::heading(ui, "Locations");
    for volume in &places.volumes {
        let free = format!("{} free", format::bytes(volume.available_bytes));
        let path = Path::new(&volume.mount_point);
        if menu::row(ui, Icon::Disk, &volume.name, &free, current == Some(path))
            .on_hover_text(format!("Scan {}", volume.mount_point))
            .clicked()
        {
            pick(ui, path);
        }
    }
    if let Some(home) = &places.home
        && menu::row(ui, Icon::Home, "Home", "", current == Some(home.as_path()))
            .on_hover_text(format!("Scan {}", home.display()))
            .clicked()
    {
        pick(ui, home);
    }

    if !recent.is_empty() {
        ui.add_space(6.0);
        ui.separator();
        ui.add_space(2.0);
        menu::heading(ui, "Recent");
        for scan in recent {
            let size = format::bytes(scan.total_size);
            let name = file_name(&scan.path);
            if menu::row(
                ui,
                Icon::Folder,
                &name,
                &size,
                current == Some(scan.path.as_path()),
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
}
