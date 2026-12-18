//! A short message that floats above the cleanup bar for a few seconds.

use egui::{Frame, Margin, RichText};
use kit::theme;
use std::time::{Duration, Instant};

/// Shows `message` (set at `since`) above the cleanup bar. Returns false once it has
/// been up for 3 seconds, when the app should forget it.
pub fn toast(ctx: &egui::Context, message: &str, since: Instant) -> bool {
    if since.elapsed() > Duration::from_secs(3) {
        return false;
    }
    ctx.request_repaint_after(Duration::from_millis(200));
    let p = theme::palette(ctx);
    egui::Area::new(egui::Id::unique("toast"))
        .anchor(
            egui::Align2::CENTER_BOTTOM,
            [0.0, -(kit::frame::CLEANUP_BAR_HEIGHT + 24.0)],
        )
        .order(egui::Order::Tooltip)
        .show(ctx, |ui| {
            Frame::new()
                .fill(p.accent_fill)
                .corner_radius(p.r_control)
                .inner_margin(Margin::symmetric(16, 9))
                .show(ui, |ui| {
                    // One line: an anchored area shrinks to fit, so let the message set the width.
                    ui.add(
                        egui::Label::new(
                            RichText::new(message)
                                .font(theme::semibold(13.0))
                                .color(p.accent_fill_text),
                        )
                        .extend(),
                    );
                });
        });
    true
}
