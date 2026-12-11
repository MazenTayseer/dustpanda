//! The app state, the screen layout, and what each action does.

use crate::scan::{NodeId, Session, Tree};
use crate::system::platform;
use crate::system::removal::Removal;
use crate::system::volumes::{self, Volume};
use crate::ui::cleanup::{self, Collector, Review};
use crate::ui::dialogs;
use crate::ui::panels::{banners, toolbar};
use crate::ui::screens::{results, scanning, welcome};
use crate::ui::theme::{Palette, ThemeId};
use crate::ui::views::colors::{ColorBy, Coloring};
use crate::ui::views::folder_list;
use crate::ui::views::maps::{self, MapCache};
use crate::ui::views::{MapView, View};
use crate::ui::widgets::{self, Kind};
use crate::ui::window_buttons::WindowButtons;
use crate::ui::{format, theme};
use eframe::egui::{
    self, Align, Frame, Layout, Margin, RichText, Sense, Stroke, Ui, ViewportCommand,
};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Height of the bar at the top of the window.
const TOOLBAR_HEIGHT: f32 = 56.0;
/// The list and the map sit in rounded panels on the window background:
/// this much space around and between them.
const PANEL_GAP: i8 = 8;
/// macOS: how far in the first window button sits, once moved down into the top bar.
const WINDOW_BUTTONS_LEFT: f64 = 17.0;
/// macOS draws the window buttons over the top-left corner of the page.
pub(crate) const MAC: bool = cfg!(target_os = "macos");

pub const REVEAL_LABEL: &str = if MAC {
    "Reveal in Finder"
} else if cfg!(windows) {
    "Show in Explorer"
} else {
    "Show in File Manager"
};

/// A folder scanned before, shown in the Scan Folder menu and on the welcome screen.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct RecentScan {
    pub path: PathBuf,
    pub total_size: u64,
    /// When it was scanned, in seconds since 1970.
    pub scanned_at: u64,
}

/// The disks and the home folder.
#[derive(Default)]
pub struct Places {
    pub volumes: Vec<Volume>,
    pub home: Option<PathBuf>,
    /// macOS: whether the app has Full Disk Access (see `platform::full_disk_access`).
    pub full_disk_access: Option<bool>,
    loaded: bool,
}

impl Places {
    fn refresh(&mut self) {
        self.volumes = volumes::list();
        self.home = std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(PathBuf::from);
        self.full_disk_access = platform::full_disk_access();
        self.loaded = true;
    }

    /// The disk that holds `path`: the one with the longest mount point that contains it.
    pub fn volume_of(&self, path: &Path) -> Option<&Volume> {
        self.volumes
            .iter()
            .filter(|v| path.starts_with(&v.mount_point))
            .max_by_key(|v| v.mount_point.len())
    }
}

/// What the views of a finished scan read each frame.
#[derive(Clone, Copy)]
pub struct Scan<'a> {
    pub tree: &'a Tree,
    /// Goes up whenever the data changes, so kept layouts know to refresh.
    pub version: u64,
    /// Items in the cleanup collector, marked in the list and the maps.
    pub collected: &'a HashSet<NodeId>,
    /// While a scan runs, actions that change the data are turned off.
    pub scanning: bool,
    /// How items of the shown folder are colored.
    pub coloring: &'a Coloring<'a>,
}

/// Something the user asked for, collected while drawing and carried out afterwards.
#[derive(Clone)]
pub enum Action {
    Scan(PathBuf),
    ChooseFolder,
    CancelScan,
    ClearRecent,
    SetTheme(ThemeId),
    ShowSettings,
    SetMap(MapView),
    SetColorBy(ColorBy),
    Select(NodeId),
    ShowInMap(NodeId),
    Back,
    ZoomOut,
    Rescan(NodeId),
    Reveal(NodeId),
    CopyPath(NodeId),
    ToggleCleanup(NodeId),
    RemoveFromCleanup(NodeId),
    /// Review items, then choose the Trash or deleting permanently.
    AskToRemove(Vec<NodeId>),
    /// Ask "Delete permanently?" straight away.
    AskToDelete(Vec<NodeId>),
    Remove(Vec<NodeId>, Removal),
    CancelRemoval,
    ShowUnreadable,
    ShowFullDiskAccess,
    OpenFullDiskAccessSettings,
    CloseDialog,
    DismissError,
    HideAccessBanner,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Dialog {
    Settings,
    Unreadable,
    FullDiskAccess,
}

#[derive(Default)]
pub(super) struct App {
    pub(super) session: Session,
    pub(super) places: Places,
    pub(super) recent: Vec<RecentScan>,
    pub(super) theme: ThemeId,
    pub(super) view: View,
    pub(super) maps: MapCache,
    pub(super) collector: Collector,
    pub(super) review: Option<Review>,
    pub(super) dialog: Option<Dialog>,
    /// A problem with an action (the scan's own problems are in the session).
    pub(super) error: Option<String>,
    pub(super) hide_access_banner: bool,
    /// A short message at the bottom of the window, and when it appeared.
    pub(super) toast: Option<(String, Instant)>,
    /// To notice when the window comes back into focus (e.g. after plugging in a disk).
    pub(super) was_focused: bool,
    /// macOS: the window buttons, moved down into the top bar.
    window_buttons: Option<WindowButtons>,
}

impl eframe::App for App {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        let settings = Settings {
            theme_id: self.theme,
            map: self.view.map,
            color_by: self.view.color_by,
            recent: self.recent.clone(),
        };
        eframe::set_value(storage, eframe::APP_KEY, &settings);
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.update_state(&ctx);
        let mut actions = Vec::new();
        let p = theme::palette(&ctx);
        let has_result = self.session.summary().is_some();
        let new_scan = self.session.status().filter(|s| s.is_new_scan);
        let scanning = self.session.is_scanning();
        // The results sit in rounded panels on a slightly different background.
        let results_shown = has_result && new_scan.is_none();
        let backdrop = if results_shown { p.sidebar } else { p.bg };

        // The window buttons sit in the bar, centered on it; macOS hides them in full screen.
        let fullscreen = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
        if let Some(buttons) = self.window_buttons.as_ref().filter(|_| !fullscreen) {
            buttons.place(TOOLBAR_HEIGHT as f64, WINDOW_BUTTONS_LEFT);
        }

        // The top bar and the cleanup bar are the shell: dark slate in both themes.
        egui::Panel::top("toolbar")
            .exact_size(TOOLBAR_HEIGHT)
            .show_separator_line(false)
            .frame(Frame::new().fill(p.shell))
            .show(ui, |ui| {
                theme::shell(ui);
                window_drag_area(ui);
                let left = if MAC && !fullscreen { 84.0 } else { 12.0 };
                ui.horizontal_centered(|ui| {
                    ui.add_space(left);
                    if let Some(status) = &new_scan {
                        let shell = theme::palette_in(ui);
                        ui.label(RichText::new("Scanning").color(shell.text_muted));
                        ui.label(
                            RichText::new(file_name(&status.path)).font(theme::semibold(15.0)),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.add_space(16.0);
                            if widgets::button(ui, "Cancel", Kind::Normal, true).clicked() {
                                actions.push(Action::CancelScan);
                            }
                        });
                    } else if let Some(tree) = self.session.tree() {
                        toolbar::show(
                            ui,
                            tree,
                            &self.view,
                            scanning,
                            &self.places,
                            &self.recent,
                            &mut actions,
                        );
                    } else {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.add_space(12.0);
                            toolbar::settings_button(ui, &mut actions);
                        });
                    }
                });
            });

        banners::banners(
            ui,
            &self.session,
            self.error.as_deref(),
            self.hide_access_banner,
            &mut actions,
        );

        if let (Some(tree), None) = (self.session.tree(), &new_scan) {
            egui::Panel::bottom("cleanup")
                .exact_size(64.0)
                .show_separator_line(false)
                .frame(Frame::new().fill(p.shell))
                .show(ui, |ui| {
                    theme::shell(ui);
                    let coloring = self.view.coloring(tree, self.session.version(), p);
                    cleanup::tray(ui, tree, &coloring, &self.collector, scanning, &mut actions)
                });
        }

        egui::CentralPanel::default()
            .frame(Frame::new().fill(backdrop))
            .show(ui, |ui| {
                if let Some(status) = &new_scan {
                    scanning::show(ui, status);
                } else if let (Some(tree), Some(summary)) =
                    (self.session.tree(), self.session.summary())
                {
                    let version = self.session.version();
                    let collected = self.collector.ids();
                    let coloring = self.view.coloring(tree, version, p);
                    let scan = Scan {
                        tree,
                        version,
                        collected: &collected,
                        scanning,
                        coloring: &coloring,
                    };
                    results::header(
                        ui,
                        tree,
                        summary,
                        &mut self.view,
                        version,
                        self.session.last_duration(),
                        self.places.volume_of(&summary.root_path),
                        &mut actions,
                    );
                    egui::Panel::left("list")
                        .resizable(true)
                        .default_size(460.0)
                        .size_range(320.0..=(ui.available_width() - 360.0).max(320.0))
                        .show_separator_line(false)
                        .frame(Frame::new().inner_margin(Margin {
                            left: PANEL_GAP,
                            right: PANEL_GAP / 2,
                            top: 0,
                            bottom: PANEL_GAP,
                        }))
                        .show(ui, |ui| {
                            rounded_panel(ui, p, Margin::symmetric(2, 4), |ui| {
                                egui::Panel::bottom("selection")
                                    .frame(Frame::new())
                                    .show(ui, |ui| {
                                        results::selection_bar(ui, scan, &self.view, &mut actions)
                                    });
                                folder_list::list(ui, scan, &mut self.view, &mut actions);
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
                            rounded_panel(ui, p, Margin::same(14), |ui| match self.view.map {
                                MapView::Treemap => maps::treemap(
                                    ui,
                                    scan,
                                    &self.view,
                                    &mut self.maps,
                                    &mut actions,
                                ),
                                MapView::Sunburst => maps::sunburst(
                                    ui,
                                    scan,
                                    &self.view,
                                    &mut self.maps,
                                    &mut actions,
                                ),
                            });
                        });
                } else {
                    welcome::show(ui, &self.places, &self.recent, now_secs(), &mut actions);
                }
            });

        if let (Some(review), Some(tree)) = (&mut self.review, self.session.tree()) {
            let coloring = self.view.coloring(tree, self.session.version(), p);
            cleanup::review(&ctx, tree, &coloring, review, &mut actions);
        }
        if let Some(dialog) = self.dialog {
            match dialog {
                Dialog::Settings => {
                    dialogs::settings(&ctx, self.theme, self.places.full_disk_access, &mut actions)
                }
                Dialog::Unreadable => dialogs::unreadable(&ctx, self.session.tree(), &mut actions),
                Dialog::FullDiskAccess => dialogs::full_disk_access(&ctx, &mut actions),
            }
        }
        self.show_toast(&ctx);
        for action in actions {
            self.apply(&ctx, action);
        }
    }
}

/// What is remembered between launches.
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Settings {
    theme_id: ThemeId,
    /// Saved under a new name since the Sunburst became the default, so every
    /// install opens on the Sunburst once and then remembers the user's choice.
    #[serde(rename = "map_view")]
    map: MapView,
    color_by: ColorBy,
    recent: Vec<RecentScan>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            theme_id: ThemeId::default(),
            map: MapView::default(),
            color_by: ColorBy::Folder,
            recent: Vec::new(),
        }
    }
}

impl App {
    pub(super) fn new(cc: &eframe::CreationContext<'_>) -> Self {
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
        app.view.map = settings.map;
        app
    }

    /// Things to do every frame before drawing: pick up scan results, refresh the disks, shortcuts.
    fn update_state(&mut self, ctx: &egui::Context) {
        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));
        if !self.places.loaded || (focused && !self.was_focused) {
            self.places.refresh();
        }
        self.was_focused = focused;

        let scans_before = self.session.scan_count();
        if self.session.poll() {
            self.data_changed(self.session.scan_count() > scans_before);
        }
        if self.session.is_scanning() {
            ctx.request_repaint_after(Duration::from_millis(100));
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

        // ⌘⌫ (Ctrl+Backspace elsewhere) reviews the selection; ⌥⌘⌫ asks to delete it permanently.
        let delete_key = ctx.input_mut(|i| {
            i.consume_key(
                egui::Modifiers::COMMAND | egui::Modifiers::ALT,
                egui::Key::Backspace,
            )
        });
        let trash_key =
            ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Backspace));
        if let Some(id) = self.view.selected.filter(|&id| {
            (trash_key || delete_key) && id != Tree::ROOT && !self.session.is_scanning()
        }) {
            self.review = self
                .session
                .tree()
                .map(|tree| Review::new(tree, &[id], false, delete_key));
        }
    }

    /// The scan data changed: a new scan (everything is new) or a rescan / move to the Trash.
    fn data_changed(&mut self, new_scan: bool) {
        if new_scan {
            self.view.reset();
            self.collector.clear();
            self.maps = MapCache::default();
            self.hide_access_banner = false;
            if let Some(summary) = self.session.summary() {
                let scan = RecentScan {
                    path: summary.root_path.clone(),
                    total_size: summary.total_size,
                    scanned_at: now_secs(),
                };
                self.recent.retain(|r| r.path != scan.path);
                self.recent.insert(0, scan);
                self.recent.truncate(8);
            }
        } else if let Some(tree) = self.session.tree() {
            self.view.forget_missing(tree);
            self.collector.prune(tree);
        }
    }

    pub(super) fn apply(&mut self, ctx: &egui::Context, action: Action) {
        let tree = self.session.tree();
        match action {
            Action::Scan(path) => self.start_scan(path),
            Action::ChooseFolder => {
                if let Some(path) = rfd::FileDialog::new()
                    .set_title("Choose a folder to scan")
                    .pick_folder()
                {
                    self.start_scan(path);
                }
            }
            Action::CancelScan => self.session.cancel(),
            Action::ClearRecent => self.recent.clear(),
            Action::SetTheme(id) => {
                self.theme = id;
                theme::apply(ctx, id);
            }
            Action::ShowSettings => self.dialog = Some(Dialog::Settings),
            Action::SetMap(map) => self.view.map = map,
            Action::SetColorBy(by) => self.view.color_by = by,
            Action::Select(id) => {
                if let Some(tree) = tree {
                    self.view.select_and_reveal(tree, id);
                }
            }
            Action::ShowInMap(id) => self.view.zoom_to(id),
            Action::Back => self.view.back(),
            Action::ZoomOut => {
                if let Some(tree) = tree {
                    self.view.up(tree);
                }
            }
            Action::Rescan(id) => {
                if let Err(message) = self.session.rescan(id) {
                    self.error = Some(message);
                }
            }
            Action::Reveal(id) => {
                if let Some(tree) = tree
                    && let Err(err) = platform::reveal_in_file_manager(&tree.path(id))
                {
                    self.error = Some(format!("Could not show {}: {err}", tree.path(id).display()));
                }
            }
            Action::CopyPath(id) => {
                if let Some(tree) = tree {
                    ctx.copy_text(tree.path(id).display().to_string());
                    self.show_message("Path copied");
                }
            }
            Action::ToggleCleanup(id) => {
                let Some(tree) = self.session.tree() else {
                    return;
                };
                if self.collector.items().contains(&id) {
                    self.collector.remove(&[id]);
                } else if let Some(message) = self.collector.add(tree, id) {
                    self.show_message(&message);
                }
            }
            Action::RemoveFromCleanup(id) => self.collector.remove(&[id]),
            Action::AskToRemove(ids) => self.ask_to_remove(&ids, false),
            Action::AskToDelete(ids) => self.ask_to_remove(&ids, true),
            Action::Remove(ids, how) => self.remove(&ids, how),
            Action::CancelRemoval => self.review = None,
            Action::ShowUnreadable => self.dialog = Some(Dialog::Unreadable),
            Action::ShowFullDiskAccess => self.dialog = Some(Dialog::FullDiskAccess),
            Action::OpenFullDiskAccessSettings => {
                if let Err(err) = platform::open_full_disk_access_settings() {
                    self.error = Some(err.to_string());
                }
            }
            Action::CloseDialog => self.dialog = None,
            Action::DismissError => {
                self.error = None;
                self.session.clear_error();
            }
            Action::HideAccessBanner => self.hide_access_banner = true,
        }
    }

    fn ask_to_remove(&mut self, ids: &[NodeId], delete: bool) {
        // Items can be taken out of the collector from the review only when they came from it.
        let from_collector = ids == self.collector.items();
        self.review = self
            .session
            .tree()
            .map(|tree| Review::new(tree, ids, from_collector, delete));
    }

    fn remove(&mut self, ids: &[NodeId], how: Removal) {
        self.review = None;
        let (mut moved, mut freed, mut failures) = (Vec::new(), 0, Vec::new());
        let (mut untrashable, mut trash_error) = (Vec::new(), None);
        for &id in ids {
            match self.session.remove(id, how) {
                Ok(size) => {
                    moved.push(id);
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
        if !moved.is_empty() {
            self.collector.remove(&moved);
            self.data_changed(false);
            // Deleting frees space right away; show the disk's new free space.
            self.places.refresh();
            let items = format::plural(moved.len() as u64, "item");
            self.show_message(&match how {
                Removal::Trash => format!("Moved {items} to the Trash · {}", format::bytes(freed)),
                Removal::Delete => format!("Deleted {items} · {} freed", format::bytes(freed)),
            });
        }
        if !failures.is_empty() {
            self.error = Some(failures.join(" "));
        }
    }

    pub(super) fn start_scan(&mut self, path: PathBuf) {
        if let Err(message) = self.session.start_scan(path) {
            self.show_message(&message);
        }
    }

    fn show_message(&mut self, message: &str) {
        self.toast = Some((message.to_string(), Instant::now()));
    }

    fn show_toast(&mut self, ctx: &egui::Context) {
        let Some((message, since)) = &self.toast else {
            return;
        };
        if since.elapsed() > Duration::from_secs(3) {
            self.toast = None;
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(200));
        let p = theme::palette(ctx);
        egui::Area::new(egui::Id::unique("toast"))
            .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -88.0])
            .order(egui::Order::Tooltip)
            .show(ctx, |ui| {
                Frame::new()
                    .fill(p.text)
                    .corner_radius(theme::RADIUS_CONTROL)
                    .inner_margin(Margin::symmetric(16, 8))
                    .show(ui, |ui| {
                        ui.label(RichText::new(message).font(theme::medium(12.0)).color(p.bg));
                    });
            });
    }
}

/// Dragging the empty parts of the top bar moves the window (the title bar is hidden on macOS).
///
/// The buttons in the bar sit on top of this area. egui gives a press on a button
/// to the button for clicks but to this area for drags, so a press that moved a
/// few points (or was held a moment) used to start a window drag, and the window
/// drag swallowed the release: the button, Cancel included, never got its click.
/// So a drag only moves the window when the press began on an empty part of the bar.
fn window_drag_area(ui: &mut Ui) {
    let id = ui.scope_id().with("drag");
    let response = ui.interact(ui.max_rect(), id, Sense::click_and_drag());
    let ctx = ui.ctx().clone();
    if ctx.input(|i| i.pointer.any_pressed()) {
        let hovered = ctx.interaction_snapshot(|s| s.hovered.clone());
        let on_button = hovered.into_iter().any(|other| {
            other != id
                && ctx
                    .read_response(other)
                    .is_some_and(|r| r.sense.senses_click())
        });
        ctx.data_mut(|d| d.insert_temp(id, on_button));
    }
    let pressed_on_button = ctx.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    if response.drag_started() && !pressed_on_button {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }
    if response.double_clicked() {
        let maximized = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
        ui.ctx()
            .send_viewport_cmd(ViewportCommand::Maximized(!maximized));
    }
}

/// A rounded, outlined panel filling the space it is given (the list, the map).
fn rounded_panel(ui: &mut Ui, p: &Palette, margin: Margin, add_contents: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(p.bg)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(theme::RADIUS_PANEL)
        .inner_margin(margin)
        .show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            add_contents(ui);
        });
}

/// "/Users/me/Documents" -> "Documents" (and "/" stays "/").
pub fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}
