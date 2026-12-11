//! Dialogs: settings and help.

mod full_disk_access;
mod settings;
mod unreadable;

pub use full_disk_access::full_disk_access;
pub use settings::settings;
pub use unreadable::unreadable;

use crate::ui::theme;
use eframe::egui::{self, Align, Frame, Layout, RichText, Ui};

/// A plain dialog with a title, some content and buttons at the bottom right.
pub(super) fn dialog(
    ctx: &egui::Context,
    id: &str,
    title: &str,
    content: impl FnOnce(&mut Ui),
    buttons: impl FnOnce(&mut Ui),
) -> bool {
    let p = theme::palette(ctx);
    let frame = Frame::new()
        .fill(p.bg)
        .corner_radius(theme::RADIUS_DIALOG)
        .inner_margin(24)
        .shadow(ctx.global_style().visuals.window_shadow);
    let modal = egui::Modal::new(egui::Id::unique(id))
        .frame(frame)
        .backdrop_color(theme::backdrop(p))
        .show(ctx, |ui| {
            ui.set_width(520.0);
            ui.spacing_mut().item_spacing.y = 10.0;
            ui.label(RichText::new(title).font(theme::semibold(18.0)));
            content(ui);
            ui.add_space(6.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| buttons(ui));
        });
    modal.should_close()
}
