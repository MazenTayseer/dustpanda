//! The hub: the three apps' screens behind a rail, the one shown in a card, and one
//! Cleanup basket for what is picked in any of them.

use super::rail::{self, Space};
use eframe::egui::{self, Frame, Margin, Ui};
use flows::{Event, Part, Picks, Review, Screen, Watch};
use kit::frame::{self, PANEL_GAP, Surface};
use kit::shortcuts::{self, Shortcut};
use kit::theme::{self, ThemeChoice};
use kit::widgets::icons::Icon;
use kit::window_buttons::WindowButtons;
use std::time::Duration;

/// A section of the hub: one app's screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Section {
    #[default]
    Disk = 0,
    Dev = 1,
    Apps = 2,
}

impl Section {
    /// In the rail's order, which is also the order of the basket's parts.
    pub const ALL: [Section; 3] = [Section::Disk, Section::Dev, Section::Apps];

    /// The rail's name for it: what it does, not the app it came from.
    pub fn label(self) -> &'static str {
        match self {
            Section::Disk => "Explore Disk",
            Section::Dev => "Dev Cleanup",
            Section::Apps => "Uninstall Apps",
        }
    }

    pub fn blurb(self) -> &'static str {
        match self {
            Section::Disk => "See what takes your space, folder by folder",
            Section::Dev => "Build folders and tool caches that come back on their own",
            Section::Apps => "Remove apps with everything they keep",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Section::Disk => Icon::Disk,
            Section::Dev => Icon::Terminal,
            Section::Apps => Icon::Trash,
        }
    }

    /// Its place in `ALL`.
    fn index(self) -> usize {
        self as usize
    }
}

/// What the basket says while it is empty.
const BASKET_HINT: &str =
    "Pick files, build folders and apps in any section, then clear them together.";

/// How often the rail's free space is read again.
const SPACE_EVERY: Duration = Duration::from_secs(10);

#[derive(Default)]
pub struct App {
    pub(super) disk: disksweep::ui::Screen,
    pub(super) dev: devsweep::ui::Screen,
    pub(super) apps: leftovers::ui::Screen,
    pub(super) section: Section,
    /// Whether Uninstall Apps has been opened: until then it isn't polled, so the hub
    /// doesn't look through every app (and keep checking which are running) unasked.
    apps_opened: bool,
    /// The review of the whole basket while it is open, and the sections it holds, in
    /// the order of its parts.
    pub(super) review: Option<(Review, Vec<Section>)>,
    /// The startup disk's space for the rail.
    space: Watch<Option<Space>>,
    /// macOS: the window buttons, moved down into the top bar.
    window_buttons: Option<WindowButtons>,
    /// A newer version that is ready when the app quits is installed then.
    updates: Option<flows::update::Updates>,
    /// The theme in use, for saving (`save` gets no context to read it from).
    theme: ThemeChoice,
    /// The AI helper, about the section shown.
    pub(super) helper: flows::Helper,
    /// The section the helper was last about.
    helper_section: Option<Section>,
}

/// What is kept between runs: the theme and each screen's own settings. Not the section:
/// the hub always opens on Explore Disk.
#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Settings {
    theme_id: ThemeChoice,
    disk: disksweep::ui::ScreenSettings,
    dev: devsweep::ui::ScreenSettings,
    apps: leftovers::ui::ScreenSettings,
    helper: flows::HelperSettings,
}

impl App {
    /// The hub with what was kept, on Explore Disk.
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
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
                (Shortcut::Open, "Open…"),
                (Shortcut::Rescan, "Scan Again"),
                (Shortcut::Find, "Find App"),
                (Shortcut::Section(0), Section::Disk.label()),
                (Shortcut::Section(1), Section::Dev.label()),
                (Shortcut::Section(2), Section::Apps.label()),
                (Shortcut::Back, "Back"),
                (Shortcut::Forward, "Forward"),
            ],
        );
        App {
            disk: disksweep::ui::Screen::new(settings.disk),
            dev: devsweep::ui::Screen::new(settings.dev),
            apps: leftovers::ui::Screen::new(settings.apps),
            window_buttons: WindowButtons::new(cc),
            updates: flows::update::of(&cc.egui_ctx),
            theme: settings.theme_id,
            helper: flows::Helper::new(settings.helper),
            ..App::default()
        }
    }

    pub(super) fn screen(&mut self, section: Section) -> &mut dyn Screen {
        match section {
            Section::Disk => &mut self.disk,
            Section::Dev => &mut self.dev,
            Section::Apps => &mut self.apps,
        }
    }

    fn screens(&mut self) -> [&mut dyn Screen; 3] {
        [&mut self.disk, &mut self.dev, &mut self.apps]
    }

    /// Calls `f` with every section's picks, in the rail's order: None for a section with
    /// nothing picked, so a basket of one section's items reads as that app's own.
    fn with_picks(&self, ctx: &egui::Context, f: &mut dyn FnMut(&[Option<Picks<'_>>; 3])) {
        self.disk.picks(ctx, &mut |disk| {
            self.dev.picks(ctx, &mut |dev| {
                self.apps.picks(ctx, &mut |apps| {
                    f(&[picked(disk), picked(dev), picked(apps)])
                });
            });
        });
    }

    /// Whether any section is scanning or removing, when the basket has to wait.
    fn busy(&mut self) -> bool {
        self.screens().iter().any(|screen| screen.busy())
    }

    /// The basket along the bottom: everything picked, from every section.
    fn basket(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let mut events = Vec::new();
        let mut review = None;
        let busy = self.busy();
        self.with_picks(&ctx, &mut |picks| {
            if flows::basket(ui, BASKET_HINT, picks, busy, &mut events) {
                let (sections, picks): (Vec<Section>, Vec<Picks<'_>>) = Section::ALL
                    .into_iter()
                    .zip(picks)
                    .filter_map(|(section, picks)| picks.map(|picks| (section, picks)))
                    .unzip();
                review = Some((Review::of_picks(&picks), sections));
            }
        });
        if review.is_some() {
            self.review = review;
        }
        let events = events
            .into_iter()
            .map(|(part, event)| (Section::ALL[part], event))
            .collect();
        self.dispatch(events);
    }

    /// The review of the whole basket, while it is open.
    fn basket_review(&mut self, ctx: &egui::Context) {
        let Some((mut review, sections)) = self.review.take() else {
            return;
        };
        let mut events = Vec::new();
        let mut shown = false;
        let busy = self.busy();
        self.with_picks(ctx, &mut |picks| {
            // The review ends when what it shows changed under it: a section started a scan
            // or found new results (its picks are cleared or its ids mean other things).
            let current = review.keep_only(|part, id| {
                picks[sections[part].index()].is_some_and(|p| p.collector.items().contains(&id))
            });
            if busy || !current {
                return;
            }
            let parts: Option<Vec<Part<'_>>> = sections
                .iter()
                .map(|&section| {
                    picks[section.index()].map(|p| Part {
                        name: section.label(),
                        tree: p.tree,
                        marks: p.marks,
                    })
                })
                .collect();
            if let Some(parts) = parts {
                flows::review_parts(
                    ctx,
                    egui::Id::unique("hub"),
                    &parts,
                    &mut review,
                    &mut events,
                );
                shown = true;
            }
        });
        let done = !shown
            || events
                .iter()
                .any(|(_, e)| matches!(e, Event::CancelRemoval | Event::Remove(..)));
        let events = events
            .into_iter()
            .map(|(part, event)| (sections[part], event))
            .collect();
        if !done {
            self.review = Some((review, sections));
        }
        self.dispatch(events);
    }

    /// Hands what was done in the basket or its review to the section it is about.
    fn dispatch(&mut self, events: Vec<(Section, Event)>) {
        for (section, event) in events {
            match event {
                Event::CancelRemoval => {}
                Event::Select(_) => {
                    self.section = section;
                    self.screen(section).handle(event);
                }
                event => self.screen(section).handle(event),
            }
        }
    }
}

/// The startup disk's space now.
fn read_space() -> Option<Space> {
    let startup = sweep::system::volumes::list()
        .into_iter()
        .find(|v| v.mount_point == "/")?;
    Some(Space {
        total: startup.total_bytes,
        free: startup.available_bytes,
    })
}

/// `picks`, or None when nothing is picked in it.
fn picked(picks: Option<Picks<'_>>) -> Option<Picks<'_>> {
    picks.filter(|p| !p.collector.items().is_empty())
}

impl App {
    /// ⌘1 to ⌘3 show a section; ⌘F goes to the one with a search field.
    fn switch_section(&mut self, ctx: &egui::Context) {
        for (i, section) in (0..).zip(Section::ALL) {
            if shortcuts::pressed(ctx, Shortcut::Section(i)) {
                self.section = section;
            }
        }
        if self.section != Section::Apps && shortcuts::pressed(ctx, Shortcut::Find) {
            self.section = Section::Apps;
            shortcuts::press(ctx, Shortcut::Find);
        }
    }

    /// Points the helper at the section shown: a new chat when it changes, and the
    /// section it was about no longer marks its suggestions.
    fn follow_section(&mut self, section: Section) {
        if let Some(was) = self.helper_section.filter(|&was| was != section) {
            self.screen(was).handle(flows::Event::Suggest(Vec::new()));
        }
        self.helper_section = Some(section);
        let (app, scope) = match section {
            Section::Disk => disksweep::ui::AI_HELPER,
            Section::Dev => devsweep::ui::AI_HELPER,
            Section::Apps => leftovers::ui::AI_HELPER,
        };
        self.helper.set_app(app, scope);
    }

    /// The helper's panel on the right, about the section shown, and what the person did
    /// in it carried out there.
    fn helper_panel(&mut self, ui: &mut Ui, section: Section) {
        let ctx = ui.ctx().clone();
        let mut events = Vec::new();
        {
            let App {
                disk,
                dev,
                apps,
                helper,
                ..
            } = &mut *self;
            let screen: &dyn Screen = match section {
                Section::Disk => disk,
                Section::Dev => dev,
                Section::Apps => apps,
            };
            screen.picks(&ctx, &mut |picks| {
                events = helper.panel(ui, picks, Surface::Panels);
            });
        }
        for event in events {
            self.screen(section).handle(event);
        }
    }
}

impl eframe::App for App {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        let settings = Settings {
            theme_id: self.theme,
            disk: self.disk.settings(),
            dev: self.dev.settings(),
            apps: self.apps.settings(),
            helper: self.helper.settings(),
        };
        eframe::set_value(storage, eframe::APP_KEY, &settings);
    }

    fn on_exit(&mut self) {
        if let Some(updates) = &self.updates {
            updates.quit();
        }
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let p = theme::palette(&ctx);
        self.switch_section(&ctx);
        self.apps_opened |= self.section == Section::Apps;
        let apps_opened = self.apps_opened;
        for (section, screen) in Section::ALL.into_iter().zip(self.screens()) {
            if section != Section::Apps || apps_opened {
                screen.poll(&ctx);
            }
        }
        if self.review.is_none() {
            self.screen(self.section).handle_input(&ctx);
        }

        let section = self.section;
        self.follow_section(section);
        let takes_questions = self.screen(section).takes_questions();
        self.helper.poll_offer(&ctx, takes_questions);
        let has_results = self.screen(section).has_results();
        {
            let App {
                disk,
                dev,
                apps,
                window_buttons,
                helper,
                ..
            } = &mut *self;
            let screen: &mut dyn Screen = match section {
                Section::Disk => disk,
                Section::Dev => dev,
                Section::Apps => apps,
            };
            frame::top_bar(ui, window_buttons.as_ref(), |ui, inset| {
                ui.add_space(inset);
                if has_results {
                    screen.toolbar(ui, &mut |ui| helper.button(ui));
                } else {
                    screen.toolbar(ui, &mut |_| {});
                }
            });
        }
        let any_results = Section::ALL.iter().any(|&s| self.screen(s).has_results());
        if any_results {
            frame::cleanup_bar(ui, |ui| self.basket(ui));
        }

        let space = self
            .space
            .poll(&ctx, SPACE_EVERY, read_space)
            .copied()
            .flatten();
        egui::CentralPanel::default()
            .frame(Frame::new().fill(p.ground))
            .show(ui, |ui| {
                egui::Panel::left("hub-rail")
                    .exact_size(rail::WIDTH + f32::from(PANEL_GAP))
                    .resizable(false)
                    .show_separator_line(false)
                    .frame(Frame::new().inner_margin(Margin {
                        left: PANEL_GAP,
                        right: 0,
                        top: 0,
                        bottom: PANEL_GAP,
                    }))
                    .show(ui, |ui| {
                        if let Some(picked) = rail::rail(ui, self.section, space) {
                            self.section = picked;
                        }
                    });
                if has_results {
                    self.helper_panel(ui, section);
                }
                egui::CentralPanel::default()
                    .frame(Frame::new().inner_margin(Margin {
                        left: PANEL_GAP,
                        right: PANEL_GAP,
                        top: 0,
                        bottom: PANEL_GAP,
                    }))
                    .show(ui, |ui| {
                        frame::card(ui, |ui| self.screen(section).body(ui, Surface::Card));
                    });
            });

        for screen in self.screens() {
            screen.overlays(&ctx);
        }
        self.basket_review(&ctx);
        for screen in self.screens() {
            screen.apply_queued(&ctx);
        }
        // After the actions, so a theme just picked is the one saved.
        self.theme = theme::choice(&ctx);
    }
}
