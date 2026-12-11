//! The app state, the screen layout, and what each action does.

use super::{list, map, places_menu, results, welcome};
use crate::report::Report;
use eframe::egui::{self, Align, Frame, Layout, Margin, RectAlign, RichText, Ui};
use flows::{Collector, Review};
use kit::format;
use kit::frame::{self, PANEL_GAP};
use kit::theme::{self, Palette, ThemeId};
use kit::widgets::icons::Icon;
use kit::widgets::{self, Kind};
use kit::window_buttons::WindowButtons;
use std::collections::HashSet;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use sweep::scan::{NodeId, Session, Tree};
use sweep::system::platform;
use sweep::system::removal::Removal;

/// How many recent scans are remembered.
const MAX_RECENT: usize = 6;

/// A place scanned before, for the welcome screen and the Scan menu.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct RecentScan {
    pub path: PathBuf,
    /// How much junk it had.
    pub junk: u64,
    /// When it was scanned, in seconds since 1970.
    pub scanned_at: u64,
}

/// What the list, the map and the bars are colored by.
#[derive(Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum ColorBy {
    /// Each kind of junk has its bin: 01 Node, 02 Rust…
    #[default]
    Ecosystem,
    /// The biggest project is 01, the next 02… and the rest share 08.
    Project,
}

/// How the projects are ordered.
#[derive(Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum SortBy {
    #[default]
    Size,
    /// Least recently touched first.
    Age,
}

/// What is selected: a project (by its folder) or one junk folder.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Selected {
    Project(NodeId),
    Folder(NodeId),
}

pub enum Action {
    Scan(PathBuf),
    ChooseFolder,
    CancelScan,
    Rescan,
    Select(Selected),
    ToggleExpand(NodeId),
    SetSort(SortBy),
    SetColorBy(ColorBy),
    /// Gather these junk folders (bulk add says how many and how big).
    Add(Vec<NodeId>),
    /// Gather or take back one junk folder, or all of a project's.
    ToggleCleanup(Selected),
    Reveal(NodeId),
    CopyPath(NodeId),
    AskToRemove(Vec<NodeId>),
    RemoveFromCleanup(NodeId),
    Remove(Vec<NodeId>, Removal),
    CancelRemoval,
    ShowSettings,
    SetTheme(ThemeId),
    ShowFullDiskAccess,
    OpenFullDiskAccessSettings,
    CloseDialog,
    ClearRecent,
    DismissError,
}

/// What the shared parts (`flows`) report, as Dev Sweep actions.
impl From<flows::Event> for Action {
    fn from(event: flows::Event) -> Self {
        use flows::Event;
        match event {
            Event::Review(ids) => Action::AskToRemove(ids),
            Event::Select(id) => Action::Select(Selected::Folder(id)),
            Event::RemoveFromCleanup(id) => Action::RemoveFromCleanup(id),
            Event::Remove(ids, how) => Action::Remove(ids, how),
            Event::CancelRemoval => Action::CancelRemoval,
            Event::SetTheme(id) => Action::SetTheme(id),
            Event::ShowFullDiskAccess => Action::ShowFullDiskAccess,
            Event::OpenFullDiskAccessSettings => Action::OpenFullDiskAccessSettings,
            Event::CloseDialog => Action::CloseDialog,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Dialog {
    Settings,
    FullDiskAccess,
}

/// The places the welcome screen and the Scan menu offer.
#[derive(Default)]
pub struct Places {
    pub home: Option<PathBuf>,
    /// `~/Developer`, when it exists.
    pub developer: Option<PathBuf>,
    /// Xcode's build data, when it exists.
    pub derived_data: Option<PathBuf>,
    /// macOS: whether the app has Full Disk Access.
    pub full_disk_access: Option<bool>,
    loaded: bool,
}

impl Places {
    fn refresh(&mut self) {
        self.home = std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(PathBuf::from);
        let existing = |path: PathBuf| path.is_dir().then_some(path);
        self.developer = self
            .home
            .as_ref()
            .and_then(|h| existing(h.join("Developer")));
        self.derived_data = self
            .home
            .as_ref()
            .and_then(|h| existing(h.join("Library/Developer/Xcode/DerivedData")));
        self.full_disk_access = platform::full_disk_access();
        self.loaded = true;
    }
}

/// What is kept between runs.
#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Settings {
    theme_id: ThemeId,
    color_by: ColorBy,
    sort: SortBy,
    recent: Vec<RecentScan>,
}

/// The view of a finished scan: how it is shown, and what is selected and open.
#[derive(Default)]
pub struct View {
    pub color_by: ColorBy,
    pub sort: SortBy,
    pub selected: Option<Selected>,
    pub expanded: HashSet<NodeId>,
}

/// What the screens of a finished scan read each frame.
#[derive(Clone, Copy)]
pub struct Scan<'a> {
    pub tree: &'a Tree,
    pub report: &'a Report,
    pub view: &'a View,
    pub collected: &'a HashSet<NodeId>,
    pub palette: &'static Palette,
    pub now: u64,
    pub scanning: bool,
}

impl Scan<'_> {
    /// The bin of junk folder `id` (by its ecosystem or its project's rank).
    pub fn folder_bin(&self, id: NodeId) -> Option<usize> {
        match self.view.color_by {
            ColorBy::Ecosystem => self.report.finding(id).map(|f| f.rule.ecosystem.bin()),
            ColorBy::Project => self.report.project_rank_of(id).map(|r| r.min(7)),
        }
    }

    /// The bin of the project ranked `rank` (by its biggest kind of junk, or its rank).
    pub fn project_bin(&self, rank: usize) -> usize {
        match self.view.color_by {
            ColorBy::Ecosystem => self.report.projects[rank]
                .ecosystems
                .first()
                .map_or(7, |k| k.bin()),
            ColorBy::Project => rank.min(7),
        }
    }

    /// A project folder's name, relative to the scanned folder when that says more.
    pub fn project_name(&self, id: NodeId) -> String {
        if id == Tree::ROOT {
            super::file_name(&self.tree.root_path)
        } else {
            self.tree.name(id)
        }
    }

    /// Junk folder `id`'s path inside its project ("node_modules", "web/node_modules").
    pub fn folder_name(&self, id: NodeId) -> String {
        let Some(rank) = self.report.project_rank_of(id) else {
            return self.tree.name(id);
        };
        let project = self.tree.path(self.report.projects[rank].id);
        let path = self.tree.path(id);
        path.strip_prefix(&project)
            .map_or_else(|_| self.tree.name(id), |p| p.display().to_string())
    }
}

/// How the shared Trash bin and review show a junk folder: its plate, and how it comes back.
impl flows::Marks for Scan<'_> {
    fn plate(&self, id: NodeId) -> Option<(usize, egui::Color32)> {
        self.folder_bin(id)
            .map(|bin| (bin, self.palette.data_color(bin)))
    }

    fn note(&self, id: NodeId) -> Option<String> {
        self.report
            .finding(id)
            .map(|f| format!("Comes back with: {}", f.rule.regenerate))
    }
}

#[derive(Default)]
pub struct App {
    theme: ThemeId,
    session: Session,
    /// The report of the scan, and the scan version it was made from.
    report: Option<(u64, Report)>,
    view: View,
    places: Places,
    recent: Vec<RecentScan>,
    collector: Collector,
    review: Option<Review>,
    dialog: Option<Dialog>,
    /// A problem with an action (the scan's own problems are in the session).
    error: Option<String>,
    toast: Option<(String, Instant)>,
    was_focused: bool,
    /// macOS: the window buttons, moved down into the top bar.
    window_buttons: Option<WindowButtons>,
}

impl eframe::App for App {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        let settings = Settings {
            theme_id: self.theme,
            color_by: self.view.color_by,
            sort: self.view.sort,
            recent: self.recent.clone(),
        };
        eframe::set_value(storage, eframe::APP_KEY, &settings);
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.update_state(&ctx);
        let mut actions = Vec::new();
        let p = theme::palette(&ctx);
        let new_scan = self.session.status().filter(|s| s.is_new_scan);
        let scanning = self.session.is_scanning();
        let collected = self.collector.ids();
        let now = now_secs();
        let shown = match (self.session.tree(), &self.report, &new_scan) {
            (Some(tree), Some((_, report)), None) => Some(Scan {
                tree,
                report,
                view: &self.view,
                collected: &collected,
                palette: p,
                now,
                scanning,
            }),
            _ => None,
        };

        frame::top_bar(ui, self.window_buttons.as_ref(), |ui, inset| {
            ui.add_space(inset);
            let shell = theme::palette_in(ui);
            if let Some(status) = &new_scan {
                ui.label(RichText::new("Scanning").color(shell.text_muted));
                ui.label(RichText::new(super::file_name(&status.path)).font(theme::semibold(15.0)));
            } else if let Some(scan) = &shown {
                ui.label(
                    RichText::new(super::file_name(&scan.tree.root_path))
                        .font(theme::semibold(15.0)),
                );
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(12.0);
                ui.spacing_mut().item_spacing.x = 10.0;
                if new_scan.is_some() {
                    if widgets::button(ui, "Cancel", Kind::Normal, true).clicked() {
                        actions.push(Action::CancelScan);
                    }
                    return;
                }
                if widgets::icon_button(ui, Icon::Settings, "Settings (⌘,)", false, true).clicked()
                {
                    actions.push(Action::ShowSettings);
                }
                if shown.is_some() {
                    let (scan, more) =
                        widgets::split_button(ui, "Scan Folder…", "Scan another place", !scanning);
                    if scan.clicked() {
                        actions.push(Action::ChooseFolder);
                    }
                    let current = self.session.tree().map(|t| t.root_path.as_path());
                    egui::Popup::menu(&more)
                        .align(RectAlign::BOTTOM_END)
                        .gap(6.0)
                        .show(|ui| {
                            places_menu::show(ui, &self.places, &self.recent, current, &mut actions)
                        });
                    if widgets::icon_button(
                        ui,
                        Icon::Rescan,
                        "Scan this folder again",
                        true,
                        !scanning,
                    )
                    .clicked()
                    {
                        actions.push(Action::Rescan);
                    }
                }
            });
        });

        if let Some(scan) = &shown {
            frame::cleanup_bar(ui, |ui| {
                let mut events = Vec::new();
                flows::bar(
                    ui,
                    "Tick the build folders you can do without, then move them to the Trash together.",
                    scan.tree,
                    scan,
                    &self.collector,
                    scanning,
                    &mut events,
                );
                actions.extend(events.into_iter().map(Action::from));
            });
        }

        let backdrop = if shown.is_some() { p.sidebar } else { p.bg };
        egui::CentralPanel::default()
            .frame(Frame::new().fill(backdrop))
            .show(ui, |ui| {
                if let Some(message) = self.error.as_deref().or(self.session.error()) {
                    error_strip(ui, message, &mut actions);
                }
                if let Some(status) = &new_scan {
                    flows::scanning(ui, status);
                } else if let (Some(scan), Some(summary)) = (&shown, self.session.summary()) {
                    results::header(
                        ui,
                        scan,
                        summary,
                        self.session.last_duration(),
                        self.places.full_disk_access,
                        &mut actions,
                    );
                    egui::Panel::left("projects")
                        .resizable(true)
                        .default_size(520.0)
                        .size_range(380.0..=(ui.available_width() - 320.0).max(380.0))
                        .show_separator_line(false)
                        .frame(Frame::new().inner_margin(Margin {
                            left: PANEL_GAP,
                            right: PANEL_GAP / 2,
                            top: 0,
                            bottom: PANEL_GAP,
                        }))
                        .show(ui, |ui| {
                            frame::rounded_panel(ui, Margin::symmetric(2, 4), |ui| {
                                egui::Panel::bottom("selection")
                                    .frame(Frame::new())
                                    .show_separator_line(true)
                                    .show(ui, |ui| list::selection_strip(ui, scan, &mut actions));
                                list::list(ui, scan, &mut actions);
                            });
                        });
                    egui::CentralPanel::default()
                        .frame(Frame::new().inner_margin(Margin {
                            left: PANEL_GAP / 2,
                            right: PANEL_GAP,
                            top: 0,
                            bottom: PANEL_GAP,
                        }))
                        .show(ui, |ui| {
                            frame::rounded_panel(ui, Margin::same(14), |ui| {
                                map::map(ui, scan, &mut actions)
                            });
                        });
                } else {
                    welcome::show(ui, &self.places, &self.recent, now, &mut actions);
                }
            });

        if let (Some(review), Some(scan)) = (&mut self.review, &shown) {
            let mut events = Vec::new();
            flows::review(&ctx, scan.tree, scan, review, &mut events);
            actions.extend(events.into_iter().map(Action::from));
        }
        if let Some(dialog) = self.dialog {
            let mut events = Vec::new();
            match dialog {
                Dialog::Settings => flows::dialogs::settings(
                    &ctx,
                    "Dev Sweep",
                    "Colors for the whole app, including the list and the treemap.",
                    self.theme,
                    self.places.full_disk_access,
                    &mut events,
                ),
                Dialog::FullDiskAccess => {
                    flows::dialogs::full_disk_access(&ctx, "Dev Sweep", &mut events)
                }
            }
            actions.extend(events.into_iter().map(Action::from));
        }
        if let Some((message, since)) = &self.toast
            && !flows::toast(&ctx, message, *since)
        {
            self.toast = None;
        }
        for action in actions {
            self.apply(&ctx, action);
        }
    }
}

impl App {
    /// The app as it was left, scanning `folder` right away when one is given.
    pub fn new(cc: &eframe::CreationContext<'_>, folder: Option<PathBuf>) -> Self {
        let settings: Settings = cc
            .storage
            .and_then(|s| eframe::get_value(s, eframe::APP_KEY))
            .unwrap_or_default();
        theme::apply(&cc.egui_ctx, settings.theme_id);
        let mut app = App {
            theme: settings.theme_id,
            recent: settings.recent,
            window_buttons: WindowButtons::new(cc),
            ..App::default()
        };
        app.view.color_by = settings.color_by;
        app.view.sort = settings.sort;
        if let Some(folder) = folder {
            app.start_scan(folder);
        }
        app
    }

    /// Things to do every frame before drawing: pick up scan results, refresh places, shortcuts.
    fn update_state(&mut self, ctx: &egui::Context) {
        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));
        if !self.places.loaded || (focused && !self.was_focused) {
            self.places.refresh();
        }
        self.was_focused = focused;

        let scans_before = self.session.scan_count();
        if self.session.poll() && self.session.scan_count() > scans_before {
            // A new scan: nothing selected, nothing gathered.
            self.view.selected = None;
            self.view.expanded.clear();
            self.collector.clear();
            self.review = None;
        }
        if self.session.is_scanning() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        // The report follows the scan: rebuilt after a scan and after removing.
        let version = self.session.version();
        if let Some(tree) = self.session.tree()
            && self.report.as_ref().is_none_or(|(v, _)| *v != version)
        {
            let report = Report::new(tree);
            let root = tree.root_path.clone();
            self.collector.prune(tree);
            if let Some(Selected::Folder(id) | Selected::Project(id)) = self.view.selected
                && !tree.contains(id)
            {
                self.view.selected = None;
            }
            self.remember(root, report.total);
            self.report = Some((version, report));
        }

        // Dropping a folder onto the window scans it.
        let dropped = ctx.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf()));
        if let Some(path) = dropped {
            self.start_scan(path);
        }
        // ⌘, opens the settings, as in every Mac app.
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Comma)) {
            self.dialog = Some(Dialog::Settings);
        }
    }

    fn apply(&mut self, ctx: &egui::Context, action: Action) {
        match action {
            Action::Scan(path) => self.start_scan(path),
            Action::ChooseFolder => {
                if let Some(path) = rfd::FileDialog::new()
                    .set_title("Choose a folder to look for build folders in")
                    .pick_folder()
                {
                    self.start_scan(path);
                }
            }
            Action::CancelScan => self.session.cancel(),
            Action::Rescan => {
                if let Some(tree) = self.session.tree() {
                    self.start_scan(tree.root_path.clone());
                }
            }
            Action::Select(selected) => {
                self.view.selected = Some(selected);
                // Show a selected folder in the list: open its project.
                if let (Selected::Folder(id), Some((_, report))) = (selected, &self.report)
                    && let Some(rank) = report.project_rank_of(id)
                {
                    self.view.expanded.insert(report.projects[rank].id);
                }
            }
            Action::ToggleExpand(id) => {
                if !self.view.expanded.remove(&id) {
                    self.view.expanded.insert(id);
                }
            }
            Action::SetSort(sort) => self.view.sort = sort,
            Action::SetColorBy(by) => self.view.color_by = by,
            Action::Add(ids) => self.add(&ids),
            Action::ToggleCleanup(selected) => self.toggle(selected),
            Action::Reveal(id) => {
                if let Some(tree) = self.session.tree()
                    && let Err(err) = platform::reveal_in_file_manager(&tree.path(id))
                {
                    self.error = Some(format!("Could not show {}: {err}", tree.path(id).display()));
                }
            }
            Action::CopyPath(id) => {
                if let Some(tree) = self.session.tree() {
                    ctx.copy_text(tree.path(id).display().to_string());
                    self.show_message("Path copied");
                }
            }
            Action::AskToRemove(ids) => {
                let from_collector = ids == self.collector.items();
                self.review = self
                    .session
                    .tree()
                    .map(|tree| Review::new(tree, &ids, from_collector, false));
            }
            Action::RemoveFromCleanup(id) => self.collector.remove(&[id]),
            Action::Remove(ids, how) => self.remove(&ids, how),
            Action::CancelRemoval => self.review = None,
            Action::ShowSettings => self.dialog = Some(Dialog::Settings),
            Action::SetTheme(id) => {
                self.theme = id;
                theme::apply(ctx, id);
            }
            Action::ShowFullDiskAccess => self.dialog = Some(Dialog::FullDiskAccess),
            Action::OpenFullDiskAccessSettings => {
                if let Err(err) = platform::open_full_disk_access_settings() {
                    self.error = Some(err.to_string());
                }
            }
            Action::CloseDialog => self.dialog = None,
            Action::ClearRecent => self.recent.clear(),
            Action::DismissError => {
                self.error = None;
                self.session.clear_error();
            }
        }
    }

    fn start_scan(&mut self, path: PathBuf) {
        self.error = None;
        self.session.clear_error();
        if let Err(err) = self.session.start_scan(path) {
            self.error = Some(err);
        }
    }

    /// Remembers a finished scan for the welcome screen and the Scan menu.
    fn remember(&mut self, path: PathBuf, junk: u64) {
        self.recent.retain(|r| r.path != path);
        self.recent.insert(
            0,
            RecentScan {
                path,
                junk,
                scanned_at: now_secs(),
            },
        );
        self.recent.truncate(MAX_RECENT);
    }

    /// Gathers junk folders `ids`, and says what was added.
    fn add(&mut self, ids: &[NodeId]) {
        let (Some(tree), Some((_, report))) = (self.session.tree(), &self.report) else {
            return;
        };
        let before: HashSet<NodeId> = self.collector.ids();
        for &id in ids {
            self.collector.add(tree, id);
        }
        let added: Vec<NodeId> = self
            .collector
            .items()
            .iter()
            .copied()
            .filter(|id| !before.contains(id))
            .collect();
        let message = if added.is_empty() {
            "Already in Cleanup".to_string()
        } else {
            format!(
                "Added {} to Cleanup · {}",
                format::plural(added.len() as u64, "folder"),
                format::bytes(report.size_of(&added))
            )
        };
        self.show_message(&message);
    }

    /// Gathers a junk folder or a project's junk, or takes it back when it is all gathered.
    fn toggle(&mut self, selected: Selected) {
        let Some((_, report)) = &self.report else {
            return;
        };
        let ids: Vec<NodeId> = match selected {
            Selected::Folder(id) => vec![id],
            Selected::Project(id) => report
                .project_rank(id)
                .map(|r| {
                    report.projects[r]
                        .findings
                        .iter()
                        .map(|&i| report.findings[i].id)
                        .collect()
                })
                .unwrap_or_default(),
        };
        let gathered = self.collector.ids();
        if !ids.is_empty() && ids.iter().all(|id| gathered.contains(id)) {
            self.collector.remove(&ids);
        } else {
            self.add(&ids);
        }
    }

    fn remove(&mut self, ids: &[NodeId], how: Removal) {
        self.review = None;
        let (mut removed, mut freed, mut failures) = (0u64, 0, Vec::new());
        let (mut untrashable, mut trash_error) = (Vec::new(), None);
        for &id in ids {
            match self.session.remove(id, how) {
                Ok(size) => {
                    removed += 1;
                    freed += size;
                }
                Err(err) if err.trash_failed => {
                    untrashable.push(id);
                    trash_error.get_or_insert(err.message);
                }
                Err(err) => failures.push(err.message),
            }
        }
        // Never delete for good without asking: offer it in its own question.
        if let (Some(reason), Some(tree)) = (trash_error, self.session.tree()) {
            self.review = Some(Review::after_trash_failed(tree, &untrashable, reason));
        }
        if let Some(tree) = self.session.tree() {
            self.collector.prune(tree);
        }
        if removed > 0 {
            let folders = format::plural(removed, "folder");
            self.show_message(&match how {
                Removal::Trash => {
                    format!("Moved {folders} to the Trash · {}", format::bytes(freed))
                }
                Removal::Delete => format!("Deleted {folders} · {} freed", format::bytes(freed)),
            });
        }
        if !failures.is_empty() {
            self.error = Some(failures.join("\n"));
        }
    }

    fn show_message(&mut self, message: &str) {
        self.toast = Some((message.to_string(), Instant::now()));
    }
}

/// A problem, across the top of the work area, with a way to dismiss it.
fn error_strip(ui: &mut Ui, message: &str, actions: &mut Vec<Action>) {
    let p = theme::palette(ui.ctx());
    Frame::new()
        .fill(p.warning_bg)
        .stroke(egui::Stroke::new(1.0, p.warning_border))
        .corner_radius(theme::RADIUS_PANEL)
        .inner_margin(Margin::symmetric(14, 8))
        .outer_margin(Margin::same(PANEL_GAP))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(message).color(p.caution));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::button_sized(ui, "Dismiss", Kind::Normal, true, 28.0).clicked() {
                        actions.push(Action::DismissError);
                    }
                });
            });
        });
}

/// The time now, in seconds since 1970.
pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}
