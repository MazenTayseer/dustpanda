//! A short message that floats above the cleanup bar for a few seconds, and the same
//! pill with a spinner while something is being removed.

use egui::{Frame, Margin, RichText};
use kit::theme;
use std::time::{Duration, Instant};
use sweep::system::removal::Removal;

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
    pill(ctx, id.with("toast"), message, false);
}

/// Shows `message` with a spinner above the cleanup bar for as long as it is called
/// every frame: while items are being removed (see `removal_message`).
pub fn progress(ctx: &egui::Context, id: egui::Id, message: &str) {
    ctx.request_repaint_after(Duration::from_millis(100));
    pill(ctx, id.with("progress"), message, true);
}

/// "Moving to the Trash · 3 of 12": how a removal is getting on.
pub fn removal_message(how: Removal, done: usize, total: usize) -> String {
    let doing = match how {
        Removal::Trash => "Moving to the Trash",
        Removal::Delete => "Deleting",
    };
    if total > 1 {
        format!("{doing} · {} of {total}", (done + 1).min(total))
    } else {
        format!("{doing}…")
    }
}

fn pill(ctx: &egui::Context, id: egui::Id, message: &str, spinner: bool) {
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
    egui::Area::new(id)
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
                    if spinner {
                        ui.horizontal(|ui| {
                            ui.add(egui::Spinner::new().size(13.0).color(p.accent_fill_text));
                            ui.add(
                                egui::Label::new(
                                    RichText::new(message)
                                        .font(theme::text::small_strong())
                                        .color(p.accent_fill_text),
                                )
                                .extend(),
                            );
                        });
                        return;
                    }
                    // One line: an anchored area shrinks to fit, so let the message set the width.
                    ui.add(
                        egui::Label::new(
                            RichText::new(message)
                                .font(theme::text::small_strong())
                                .color(p.accent_fill_text),
                        )
                        .extend(),
                    );
                });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removal_progress_reads_plainly() {
        assert_eq!(
            removal_message(Removal::Trash, 2, 12),
            "Moving to the Trash · 3 of 12"
        );
        assert_eq!(
            removal_message(Removal::Delete, 12, 12),
            "Deleting · 12 of 12"
        );
        assert_eq!(
            removal_message(Removal::Trash, 0, 1),
            "Moving to the Trash…"
        );
    }
}
