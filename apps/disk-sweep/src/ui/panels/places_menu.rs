//! The menu under the arrow of "Scan Folder…": the disks, the home folder and recent scans,
//! for jumping to another scan without going back to the start screen.

use crate::ui::widgets::icons::{self, Icon};
use crate::ui::{Action, Places, RecentScan, file_name, format, theme, widgets};
use eframe::egui::{self, Rect, Sense, Ui, Vec2, pos2, vec2};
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

    heading(ui, "Locations");
    for volume in &places.volumes {
        let free = format!("{} free", format::bytes(volume.available_bytes));
        let path = Path::new(&volume.mount_point);
        if row(ui, Icon::Disk, &volume.name, &free, current == Some(path))
            .on_hover_text(format!("Scan {}", volume.mount_point))
            .clicked()
        {
            pick(ui, path);
        }
    }
    if let Some(home) = &places.home
        && row(ui, Icon::Home, "Home", "", current == Some(home.as_path()))
            .on_hover_text(format!("Scan {}", home.display()))
            .clicked()
    {
        pick(ui, home);
    }

    if !recent.is_empty() {
        ui.add_space(6.0);
        ui.separator();
        ui.add_space(2.0);
        heading(ui, "Recent");
        for scan in recent {
            let size = format::bytes(scan.total_size);
            let name = file_name(&scan.path);
            if row(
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
        if row(ui, Icon::Close, "Clear Recent", "", false).clicked() {
            actions.push(Action::ClearRecent);
            ui.close();
        }
    }
}

/// A small gray section title.
fn heading(ui: &mut Ui, title: &str) {
    let p = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, title));
    ui.painter().text(
        pos2(rect.left() + 8.0, rect.center().y + 2.0),
        egui::Align2::LEFT_CENTER,
        title,
        theme::medium(11.0),
        p.text_faint,
    );
}

/// One place: icon, name, and a figure on the right. The place scanned now is marked.
fn row(ui: &mut Ui, icon: Icon, name: &str, value: &str, current: bool) -> egui::Response {
    let p = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::MenuItem, true, name));
    let painter = ui.painter();
    let fill = if response.hovered() {
        p.hover
    } else if current {
        p.selection
    } else {
        egui::Color32::TRANSPARENT
    };
    painter.rect_filled(rect, 6, fill);

    let left = rect.left() + 8.0;
    let y = rect.center().y;
    let tint = if current { p.accent } else { p.text_muted };
    icons::paint(
        painter,
        Rect::from_center_size(pos2(left + 8.0, y), Vec2::splat(15.0)),
        icon,
        tint,
    );

    let right = rect.right() - 8.0;
    let mut room = right - (left + 26.0);
    if !value.is_empty() {
        let galley = painter.layout_no_wrap(value.to_string(), theme::mono(11.0), p.text_muted);
        room -= galley.size().x + 12.0;
        painter.galley(
            pos2(right - galley.size().x, y - galley.size().y / 2.0),
            galley,
            p.text_muted,
        );
    }
    let galley = widgets::text_line(painter, name, theme::medium(13.0), p.text, room);
    painter.galley(pos2(left + 26.0, y - galley.size().y / 2.0), galley, p.text);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}
