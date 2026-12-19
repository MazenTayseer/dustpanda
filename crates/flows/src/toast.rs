//! A short message that floats above the cleanup bar for a few seconds.

use egui::{Frame, Margin, RichText};
use kit::theme;
use std::time::{Duration, Instant};

/// How far apart toasts shown at once are stacked.
const STACK_STEP: f32 = 44.0;

/// Shows a screen's toast, a message and when it was set, above the cleanup bar, and
/// forgets it once it has been up for 3 seconds. `id` tells it apart from other screens'
/// toasts (the hub's); toasts shown in the same frame stack upwards.
pub fn toast(ctx: &egui::Context, id: egui::Id, toast: &mut Option<(String, Instant)>) {
    let Some((message, since)) = toast.as_ref() else {
        return;
    };
    if since.elapsed() > Duration::from_secs(3) {
        *toast = None;
        return;
    }
    ctx.request_repaint_after(Duration::from_millis(200));
    let p = theme::palette(ctx);
    // How many toasts this frame has shown already.
    let frame = ctx.cumulative_frame_nr();
    let below = ctx.data_mut(|d| {
        let shown = d
            .get_temp_mut_or_insert_with(egui::Id::unique("toasts-this-frame"), || (frame, 0usize));
        if shown.0 != frame {
            *shown = (frame, 0);
        }
        shown.1 += 1;
        shown.1 - 1
    });
    egui::Area::new(id.with("toast"))
        .anchor(
            egui::Align2::CENTER_BOTTOM,
            [
                0.0,
                -(kit::frame::CLEANUP_BAR_HEIGHT + 24.0 + below as f32 * STACK_STEP),
            ],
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
}
