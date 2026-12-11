//! The app state and the screen layout.

use eframe::egui::{self, Margin, RichText, Sense, Ui, Vec2};
use kit::frame::{self, PANEL_GAP};
use kit::theme::{self, ThemeId};
use kit::widgets::icons::{self, Icon};
use kit::window_buttons::WindowButtons;

/// What is kept between runs.
#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Settings {
    theme_id: ThemeId,
}

#[derive(Default)]
pub struct App {
    pub(super) theme: ThemeId,
    /// macOS: the window buttons, moved down into the top bar.
    window_buttons: Option<WindowButtons>,
}

impl App {
    pub(super) fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let settings: Settings = cc
            .storage
            .and_then(|s| eframe::get_value(s, eframe::APP_KEY))
            .unwrap_or_default();
        theme::apply(&cc.egui_ctx, settings.theme_id);
        App {
            theme: settings.theme_id,
            window_buttons: WindowButtons::new(cc),
        }
    }
}

impl eframe::App for App {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        let settings = Settings {
            theme_id: self.theme,
        };
        eframe::set_value(storage, eframe::APP_KEY, &settings);
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let p = theme::palette(ui.ctx());
        frame::top_bar(ui, self.window_buttons.as_ref(), |ui, inset| {
            ui.add_space(inset);
        });
        frame::cleanup_bar(ui, cleanup_hint);
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(p.bg)
                    .inner_margin(Margin::same(PANEL_GAP)),
            )
            .show(ui, welcome);
    }
}

/// The first screen. Choosing a place to scan comes with the scanner.
fn welcome(ui: &mut Ui) {
    let p = theme::palette(ui.ctx());
    ui.add_space(40.0);
    let width = (ui.available_width() - 48.0).min(760.0);
    ui.horizontal(|ui| {
        ui.add_space((ui.available_width() - width) / 2.0);
        ui.vertical(|ui| {
            ui.set_max_width(width);
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(RichText::new("Clear what your build tools rebuild").font(theme::bold(30.0)));
            ui.label(
                RichText::new(
                    "Dev Sweep finds folders like node_modules and target next to your projects, \
                     shows how much space each project's leftovers take, and moves the ones you \
                     choose to the Trash.",
                )
                .font(theme::regular(14.0))
                .color(p.text_muted),
            );
        });
    });
}

/// The cleanup bar before anything is gathered.
fn cleanup_hint(ui: &mut Ui) {
    let p = theme::palette_in(ui);
    ui.horizontal_centered(|ui| {
        ui.add_space(24.0);
        let (icon, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
        icons::paint(ui.painter(), icon, Icon::Trash, p.text_muted);
        ui.label(
            RichText::new("CLEANUP")
                .font(theme::condensed(14.0))
                .color(p.text_muted),
        );
        ui.add_space(8.0);
        ui.label(
            RichText::new("Folders you add wait here, then move to the Trash together.")
                .color(p.text_muted),
        );
    });
}
