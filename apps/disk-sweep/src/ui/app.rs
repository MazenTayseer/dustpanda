//! The standalone window around Dustpanda Disk's screen: the window buttons, the top bar,
//! the cleanup bar, and what is saved between launches.

use crate::ui::RecentScan;
use crate::ui::screen::{Screen, ScreenSettings};
use crate::ui::theme::{self, ThemeChoice};
use crate::ui::views::MapView;
use crate::ui::window_buttons::WindowButtons;
use eframe::egui::Ui;
use kit::shortcuts::{self, Shortcut};

#[derive(Default)]
pub(super) struct App {
    pub(super) screen: Screen,
    /// The AI helper's panel.
    pub(super) helper: flows::Helper,
    /// macOS: the window buttons, moved down into the top bar.
    window_buttons: Option<WindowButtons>,
    /// The theme in use, for saving (`save` gets no context to read it from).
    theme: ThemeChoice,
}

/// What is remembered between launches.
#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Settings {
    theme_id: ThemeChoice,
    /// Saved under a new name since the Sunburst became the default, so every
    /// install opens on the Sunburst once and then remembers the user's choice.
    #[serde(rename = "map_view")]
    map: MapView,
    recent: Vec<RecentScan>,
    helper: flows::HelperSettings,
}

impl App {
    pub(super) fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let settings: Settings = cc
            .storage
            .and_then(|s| eframe::get_value(s, eframe::APP_KEY))
            .unwrap_or_default();
        kit::window_colors::use_srgb(cc);
        theme::apply(&cc.egui_ctx, settings.theme_id);
        shortcuts::install_menus(
            &cc.egui_ctx,
            &[
                (Shortcut::Settings, "Settings…"),
                (Shortcut::Open, "Scan Folder…"),
                (Shortcut::Rescan, "Scan Again"),
                (Shortcut::Back, "Back"),
                (Shortcut::Forward, "Forward"),
            ],
        );
        App {
            helper: flows::Helper::new(settings.helper)
                .for_app(super::AI_HELPER.0, super::AI_HELPER.1),
            screen: Screen::new(ScreenSettings {
                map: settings.map,
                recent: settings.recent,
            }),
            window_buttons: WindowButtons::new(cc),
            theme: settings.theme_id,
        }
    }
}

impl eframe::App for App {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        let ScreenSettings { map, recent } = self.screen.settings();
        let settings = Settings {
            theme_id: self.theme,
            helper: self.helper.settings(),
            map,
            recent,
        };
        eframe::set_value(storage, eframe::APP_KEY, &settings);
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        flows::standalone(
            ui,
            &mut self.screen,
            &mut self.helper,
            self.window_buttons.as_ref(),
            |screen, ui| screen.banners(ui),
        );
        // After the actions, so a theme just picked is the one saved.
        self.theme = theme::choice(ui.ctx());
    }
}
