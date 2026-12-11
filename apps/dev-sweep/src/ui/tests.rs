//! Tests that run the real app headless (egui_kittest).
//!
//! Set `DEVSWEEP_SCREENSHOTS=<folder>` to also save a picture of each screen there.

use super::App;
use eframe::egui::{self, Theme};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use kit::theme::{self, ThemeId};

fn harness(theme_kind: Theme) -> Harness<'static, App> {
    Harness::builder()
        .with_size(egui::vec2(1100.0, 720.0))
        .with_theme(theme_kind)
        .wgpu()
        .build_eframe(move |cc| {
            theme::install(&cc.egui_ctx);
            let id = match theme_kind {
                Theme::Light => ThemeId::Light,
                Theme::Dark => ThemeId::Dark,
            };
            theme::apply(&cc.egui_ctx, id);
            let mut app = App::default();
            app.theme = id;
            app
        })
}

/// Saves a picture of the window when screenshots were asked for.
fn screenshot(harness: &mut Harness<'_, App>, name: &str) {
    let Some(dir) = std::env::var_os("DEVSWEEP_SCREENSHOTS") else {
        return;
    };
    let image = harness.render().expect("render the window");
    image
        .save(std::path::Path::new(&dir).join(format!("{name}.png")))
        .expect("save the screenshot");
}

#[test]
fn the_window_opens_in_the_shared_frame() {
    for (kind, name) in [
        (Theme::Light, "welcome-light"),
        (Theme::Dark, "welcome-dark"),
    ] {
        let mut harness = harness(kind);
        harness.run();
        harness.get_by_label("Clear what your build tools rebuild");
        harness.get_by_label("CLEANUP");
        screenshot(&mut harness, name);
    }
}
