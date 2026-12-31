//! The standalone window around Dustpanda Apps' screen: the window buttons, the top bar,
//! the cleanup bar, and what is saved between launches.

use super::screen::{Screen, ScreenSettings};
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
    helper: flows::HelperSettings,
}

impl App {
    /// The app as it was left; starts looking through the apps right away, and opens
    /// `chosen` (an app) once they are found.
    pub fn new(cc: &eframe::CreationContext<'_>, chosen: Option<PathBuf>) -> Self {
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
                (Shortcut::Open, "Choose App…"),
                (Shortcut::Rescan, "Look Again"),
                (Shortcut::Find, "Find App"),
                (Shortcut::Back, "Back"),
                (Shortcut::Forward, "Forward"),
            ],
        );
        let mut screen = Screen::new(ScreenSettings {});
        if let Some(app) = chosen {
            screen.open(app);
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
        let settings = Settings {
            theme_id: self.theme,
            helper: self.helper.settings(),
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
