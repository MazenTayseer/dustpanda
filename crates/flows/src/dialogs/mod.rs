//! Dialogs every app shares: Settings (the theme) and the Full Disk Access help,
//! and the plain dialog frame they and the apps' own dialogs use.

mod full_disk_access;
mod settings;

pub use full_disk_access::full_disk_access;
pub use settings::settings;

use egui::{self, Align, Frame, Layout, RichText, Ui};
use kit::theme;

/// A plain dialog with a title, some content and buttons at the bottom right.
pub fn dialog(
    ctx: &egui::Context,
    id: &str,
    title: &str,
    content: impl FnOnce(&mut Ui),
    buttons: impl FnOnce(&mut Ui),
) -> bool {
    let p = theme::palette(ctx);
    let frame = Frame::new()
        .fill(p.bg)
        .corner_radius(theme::radius::DIALOG)
        .inner_margin(24)
        .shadow(ctx.global_style().visuals.window_shadow);
    let modal = egui::Modal::new(egui::Id::unique(id))
        .frame(frame)
        .backdrop_color(theme::backdrop(p))
        .show(ctx, |ui| {
            ui.set_width(520.0);
            ui.spacing_mut().item_spacing.y = 10.0;
            ui.label(RichText::new(title).font(theme::text::title()));
            content(ui);
            ui.add_space(6.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| buttons(ui));
        });
    modal.should_close()
}
