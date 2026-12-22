//! When toasts show: a short message for a few seconds, and one with a spinner while
//! something is being removed. `kit::widgets::toast` draws them.

use std::time::{Duration, Instant};
use sweep::system::removal::Removal;

/// Shows a screen's toast, a message and when it was set, at the bottom right, and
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
    kit::widgets::toast(ctx, id.with("toast"), message, false);
}

/// Shows `message` with a spinner at the bottom right for as long as it is called
/// every frame: while items are being removed (see `removal_message`).
pub fn progress(ctx: &egui::Context, id: egui::Id, message: &str) {
    ctx.request_repaint_after(Duration::from_millis(100));
    kit::widgets::toast(ctx, id.with("progress"), message, true);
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
