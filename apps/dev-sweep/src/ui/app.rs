//! The standalone window around Dustpanda Dev's screen: the window buttons, the top bar,
//! the cleanup bar, and what is saved between launches.

use super::screen::{RecentScan, Screen, ScreenSettings, SortBy};
use eframe::egui::Ui;
use kit::shortcuts::{self, Shortcut};
use kit::theme::{self, ThemeChoice};
use kit::window_buttons::WindowButtons;
use std::path::PathBuf;

#[derive(Default)]
pub struct App {
    pub(super) screen: Screen,
    /// The AI helper's panel.
    pub(super) helper: flows::Helper,
    /// macOS: the window buttons, moved down into the top bar.
    window_buttons: Option<WindowButtons>,
    /// The theme in use, for saving (`save` gets no context to read it from).
    theme: ThemeChoice,
}

/// What is kept between runs.
#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Settings {
    theme_id: ThemeChoice,
    sort: SortBy,
    recent: Vec<RecentScan>,
    helper: flows::HelperSettings,
}

impl App {
    /// The app as it was left, scanning `folder` right away when one is given.
    pub fn new(cc: &eframe::CreationContext<'_>, folder: Option<PathBuf>) -> Self {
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
        let mut screen = Screen::new(ScreenSettings {
            sort: settings.sort,
            recent: settings.recent,
        });
        if let Some(folder) = folder {
            screen.start_scan(folder);
        }
        App {
            helper: flows::Helper::new(settings.helper)
                .for_app(super::AI_HELPER.0, super::AI_HELPER.1),
            screen,
            window_buttons: WindowButtons::new(cc),
            theme: settings.theme_id,
        }
    }
}

impl eframe::App for App {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        let ScreenSettings { sort, recent } = self.screen.settings();
        let settings = Settings {
            theme_id: self.theme,
            helper: self.helper.settings(),
            sort,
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
            |_, _| {},
        );
        // After the actions, so a theme just picked is the one saved.
        self.theme = theme::choice(ui.ctx());
    }
}
