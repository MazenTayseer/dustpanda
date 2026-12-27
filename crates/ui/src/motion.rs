//! Whether to move things. macOS has a Reduce Motion setting (System Settings,
//! Accessibility, Display); with it on, things change at once instead of sliding.

use std::time::{Duration, Instant};

/// How often the setting is read again.
const CHECK_EVERY: Duration = Duration::from_secs(2);

/// egui's own fades and slides, in seconds, when motion isn't reduced.
const ANIMATION_SECS: f32 = 0.1;

fn key() -> egui::Id {
    egui::Id::unique("cleaning-kits-motion")
}

/// Whether the person asked for less motion.
pub fn reduced(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<(bool, Instant)>(key()))
        .is_some_and(|(reduced, _)| reduced)
}

/// Follows the system's setting. Runs at the start of every pass (see `theme::install`).
pub(crate) fn follow_system(ctx: &egui::Context) {
    let known = ctx.data(|d| d.get_temp::<(bool, Instant)>(key()));
    if known.is_some_and(|(_, read)| read.elapsed() < CHECK_EVERY) {
        return;
    }
    set_reduced(ctx, system_reduces_motion());
}

/// Turns motion down or back up, for egui's own animations too.
pub fn set_reduced(ctx: &egui::Context, reduced: bool) {
    let before = ctx.data(|d| d.get_temp::<(bool, Instant)>(key()));
    ctx.data_mut(|d| d.insert_temp(key(), (reduced, Instant::now())));
    if before.map(|(was, _)| was) != Some(reduced) {
        let seconds = if reduced { 0.0 } else { ANIMATION_SECS };
        ctx.all_styles_mut(|style| style.animation_time = seconds);
    }
}

#[cfg(target_os = "macos")]
fn system_reduces_motion() -> bool {
    objc2_app_kit::NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

#[cfg(not(target_os = "macos"))]
fn system_reduces_motion() -> bool {
    false
}
