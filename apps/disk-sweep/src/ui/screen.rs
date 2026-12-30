//! Dustpanda Disk's screen: its state, its layout, and what each action does.

use crate::ui::dialogs;
use crate::ui::panels::{banners, toolbar};
use crate::ui::screens::results;
use crate::ui::screens::welcome::{self, Welcome};
use crate::ui::theme::ThemeChoice;
use crate::ui::views::colors::Coloring;
use crate::ui::views::folder_list;
use crate::ui::views::maps::{self, MapCache};
use crate::ui::views::{MapView, View};
use crate::ui::{format, theme};
use eframe::egui::{self, Align, Layout, Ui};
use flows::{Collector, Review};
use kit::theme::space;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use sweep::scan::{NodeId, NodeKind, Removed, Session, Tree};
use sweep::system::platform;
use sweep::system::protection::{self, Protection};
use sweep::system::removal::{self, Removal};
use sweep::system::volumes::{self, Volume};

use flows::first_page::{Click, Start};
use kit::frame::{self, Surface};
use kit::shortcuts::{Shortcut, pressed};

pub use kit::frame::REVEAL_LABEL;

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

    /// What a scanned place is called: a disk by its own name, a folder by the folder's.
    pub fn name_of(&self, path: &Path) -> String {
        self.volumes
            .iter()
            .find(|v| Path::new(&v.mount_point) == path)
            .map_or_else(|| file_name(path), |v| v.name.clone())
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
    /// The scanned folder's name, or the disk's (see `Places::name_of`).
    pub root_name: &'a str,
    /// Goes up whenever the data changes, so kept layouts know to refresh.
    pub version: u64,
    /// Items in the cleanup collector, marked in the list and the maps.
    pub collected: &'a HashSet<NodeId>,
    /// Items the AI helper suggests, outlined on the maps.
    pub suggested: &'a HashSet<NodeId>,
    /// While a scan runs, actions that change the data are turned off.
    pub scanning: bool,
    /// How items of the shown folder are colored.
    pub coloring: &'a Coloring<'a>,
}

impl Scan<'_> {
    /// An item's name, the scanned folder's included.
    pub fn name(&self, id: NodeId) -> String {
        match id {
            Tree::ROOT => self.root_name.to_string(),
            id => self.tree.name(id),
        }
    }
}

/// Something the user asked for, collected while drawing and carried out afterwards.
#[derive(Clone)]
pub enum Action {
    Scan(PathBuf),
    /// Turn the AI helper on, scan this place, then ask the question.
    ScanAndAsk(PathBuf, String),
    ChooseFolder,
    /// Choose this place on the welcome screen.
    PickPlace(PathBuf),
    /// Turn the AI helper on, and ask the question once the running scan is done.
    AskAfterScan(String),
    /// Don't ask the question that waits for the scan.
    RemoveQuestion,
    CancelScan,
    ClearRecent,
    SetTheme(ThemeChoice),
    ShowSettings,
    SetMap(MapView),
    Select(NodeId),
    ShowInMap(NodeId),
    /// Show this folder in the map, or a file selected in its folder.
    OpenItem(NodeId),
    Back,
    Forward,
    ZoomOut,
    Rescan(NodeId),
    Reveal(NodeId),
    CopyPath(NodeId),
    ToggleCleanup(NodeId),
    RemoveFromCleanup(NodeId),
    /// Put the AI helper's suggestions the person chose in Cleanup.
    AddToCleanup(Vec<NodeId>),
    /// The items the AI helper suggests now.
    Suggest(Vec<NodeId>),
    /// Review items, then choose the Trash or deleting permanently.
    AskToRemove(Vec<NodeId>),
    /// Ask "Delete permanently?" straight away.
    AskToDelete(Vec<NodeId>),
    Remove(Vec<NodeId>, Removal),
    CancelRemoval,
    /// Explain the space in use that is in no folder.
    ShowHiddenSpace,
    /// List the folders the scan could not open.
    ShowLocked,
    ShowFullDiskAccess,
    OpenFullDiskAccessSettings,
    CloseDialog,
    DismissError,
    HideAccessBanner,
}

/// What the first page reports.
impl From<Click> for Action {
    fn from(click: Click) -> Self {
        match click {
            Click::Pick(path) => Action::PickPlace(path),
            Click::ChooseFolder => Action::ChooseFolder,
            Click::Scan(path) => Action::Scan(path),
            Click::ScanAndAsk(path, question) => Action::ScanAndAsk(path, question),
            Click::AskAfterScan(question) => Action::AskAfterScan(question),
            Click::RemoveQuestion => Action::RemoveQuestion,
            Click::CancelScan => Action::CancelScan,
        }
    }
}

/// What the shared parts (`flows`) report, as Dustpanda Disk actions.
impl From<flows::Event> for Action {
    fn from(event: flows::Event) -> Self {
        use flows::Event;
        match event {
            Event::Review(ids) => Action::AskToRemove(ids),
            Event::Select(id) => Action::Select(id),
            Event::Open(id) => Action::OpenItem(id),
            Event::RemoveFromCleanup(id) => Action::RemoveFromCleanup(id),
            Event::Remove(ids, how) => Action::Remove(ids, how),
            // No file is ever held back, so nothing asks to be freed.
            Event::Free(id) => Action::Select(id),
            Event::CancelRemoval => Action::CancelRemoval,
            Event::SetTheme(id) => Action::SetTheme(id),
            Event::ShowFullDiskAccess => Action::ShowFullDiskAccess,
            Event::OpenFullDiskAccessSettings => Action::OpenFullDiskAccessSettings,
            Event::CloseDialog => Action::CloseDialog,
            Event::AddToCleanup(ids) => Action::AddToCleanup(ids),
            Event::Suggest(ids) => Action::Suggest(ids),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Dialog {
    Settings,
    HiddenSpace,
    Locked,
    FullDiskAccess,
}

/// Dustpanda Disk's screen: the scan, what is shown and picked, and everything drawn from it.
/// The standalone app (`App`) puts it in its own window; the Dustpanda hub puts the
/// same screen in its card.
#[derive(Default)]
pub struct Screen {
    pub(super) session: Session,
    pub(super) places: Places,
    pub(super) recent: Vec<RecentScan>,
    pub(super) view: View,
    pub(super) maps: MapCache,
    pub(super) collector: Collector,
    pub(super) review: Option<Review>,
    /// Whether the selected item may be removed, worked out once per selection.
    protection: Option<(NodeId, u64, protection::Protection)>,
    pub(super) dialog: Option<Dialog>,
    /// A problem with an action (the scan's own problems are in the session).
    pub(super) error: Option<String>,
    /// The locked folders as last listed, and the data version they are from.
    locked: Option<(u64, dialogs::Locked)>,
    pub(super) hide_access_banner: bool,
    /// A short message at the bottom of the window, and when it appeared.
    pub(super) toast: Option<flows::Toast>,
    /// What the AI helper suggests (outlined on the maps).
    pub(super) suggested: HashSet<NodeId>,
    /// To notice when the window comes back into focus (e.g. after plugging in a disk).
    pub(super) was_focused: bool,
    /// The first page's place and question.
    pub(super) start: Start,
    /// What the person did while this frame was drawn. The window must call
    /// `apply_queued` after drawing, every frame.
    queued: Vec<Action>,
}

/// What the screen remembers between launches (the window keeps the theme).
#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct ScreenSettings {
    pub map: MapView,
    pub recent: Vec<RecentScan>,
}

impl Screen {
    pub fn new(settings: ScreenSettings) -> Self {
        let mut screen = Screen {
            recent: settings.recent,
            ..Screen::default()
        };
        screen.view.map = settings.map;
        screen
    }

    pub fn settings(&self) -> ScreenSettings {
        ScreenSettings {
            map: self.view.map,
            recent: self.recent.clone(),
        }
    }

    /// The banners under the top bar: errors, and the Full Disk Access reminder. On a
    /// card (the hub) `body` draws them itself, inside the card.
    pub fn banners(&mut self, ui: &mut Ui) {
        self.banners_on(ui, Surface::Panels);
    }

    fn banners_on(&mut self, ui: &mut Ui, surface: Surface) {
        let mut actions = Vec::new();
        banners::banners(
            ui,
            surface,
            &self.session,
            self.error.as_deref(),
            self.places.full_disk_access,
            self.hide_access_banner,
            &mut actions,
        );
        self.queued.extend(actions);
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
            Action::Scan(path) => {
                // Asked for from the list of locked folders, too.
                self.dialog = None;
                self.start_scan(path);
            }
            Action::ScanAndAsk(path, question) => match self.session.start_scan(path) {
                Ok(()) => self.start.ask_after_scan(ctx, question),
                Err(message) => self.show_note(message),
            },
            Action::PickPlace(path) => self.start.picked = Some(path),
            Action::AskAfterScan(question) => self.start.ask_after_scan(ctx, question),
            Action::RemoveQuestion => self.start.waiting = None,
            Action::ChooseFolder => {
                if let Some(path) = rfd::FileDialog::new()
                    .set_title("Choose a folder to scan")
                    .pick_folder()
                {
                    self.open_folder(path);
                }
            }
            Action::CancelScan => self.session.cancel(),
            Action::ClearRecent => self.recent.clear(),
            Action::SetTheme(id) => theme::apply(ctx, id),
            Action::ShowSettings => self.dialog = Some(Dialog::Settings),
            Action::SetMap(map) => self.view.map = map,
            Action::Select(id) => {
                if let Some(tree) = tree {
                    self.view.select_and_reveal(tree, id);
                }
            }
            Action::ShowInMap(id) => {
                self.view.zoom_to(id);
                if let Some(tree) = tree {
                    self.view.expand(tree, id);
                }
            }
            Action::OpenItem(id) => {
                if let Some(tree) = tree.filter(|tree| tree.contains(id)) {
                    let node = tree.node(id);
                    match node.parent {
                        Some(folder) if node.kind != NodeKind::Dir => {
                            self.view.zoom_to(folder);
                            self.view.select_and_reveal(tree, id);
                        }
                        _ => {
                            self.view.zoom_to(id);
                            self.view.expand(tree, id);
                        }
                    }
                }
            }
            Action::Back => self.view.back(),
            Action::Forward => self.view.forward(),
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
                    self.error = Some(flows::cannot_show(&tree.path(id), &err));
                }
            }
            Action::CopyPath(id) => {
                if let Some(tree) = tree {
                    ctx.copy_text(tree.path(id).display().to_string());
                    self.show_done("Path copied");
                }
            }
            Action::ToggleCleanup(id) => {
                let Some(tree) = self.session.tree() else {
                    return;
                };
                if self.collector.items().contains(&id) {
                    self.collector.remove(&[id]);
                } else if let Protection::Blocked(why) =
                    removal::protection_of(tree, id, &protection::Context::here())
                {
                    self.show_note(format!("{} can’t go to Cleanup. {why}", tree.name(id)));
                } else if let Some(message) = self.collector.add(tree, id) {
                    self.show_note(message);
                }
            }
            Action::RemoveFromCleanup(id) => self.collector.remove(&[id]),
            Action::AddToCleanup(ids) => {
                let Some(tree) = self.session.tree() else {
                    return;
                };
                let mut refused = None;
                let context = protection::Context::here();
                for id in ids.into_iter().filter(|&id| tree.contains(id)) {
                    self.suggested.remove(&id);
                    if let Protection::Blocked(why) = removal::protection_of(tree, id, &context) {
                        refused
                            .get_or_insert(format!("{} can’t go to Cleanup. {why}", tree.name(id)));
                    } else if !self.collector.items().contains(&id)
                        && let Some(message) = self.collector.add(tree, id)
                    {
                        refused.get_or_insert(message);
                    }
                }
                if let Some(message) = refused {
                    self.show_note(message);
                }
            }
            Action::Suggest(ids) => self.suggested = ids.into_iter().collect(),
            Action::AskToRemove(ids) => self.ask_to_remove(&ids, false),
            Action::AskToDelete(ids) => self.ask_to_remove(&ids, true),
            Action::Remove(ids, how) => self.remove(&ids, how),
            Action::CancelRemoval => self.review = None,
            Action::ShowHiddenSpace => self.dialog = Some(Dialog::HiddenSpace),
            Action::ShowLocked => {
                // Read again each time: whose a folder is may have changed.
                self.locked = None;
                self.dialog = Some(Dialog::Locked);
            }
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

    /// Whether the selected item may be removed (checked once per selection, since the
    /// check lists the disks).
    fn protection_of_selected(&mut self) -> Option<Protection> {
        let tree = self.session.tree()?;
        let id = self.view.selected.filter(|&id| tree.contains(id))?;
        let version = self.session.version();
        let cache = &mut self.protection;
        if cache
            .as_ref()
            .is_none_or(|(i, v, _)| *i != id || *v != version)
        {
            let level = removal::protection_of(tree, id, &protection::Context::here());
            *cache = Some((id, version, level));
        }
        cache.as_ref().map(|(_, _, level)| level.clone())
    }

    fn ask_to_remove(&mut self, ids: &[NodeId], delete: bool) {
        self.review = self
            .session
            .tree()
            .map(|tree| Review::new(tree, ids, delete));
    }

    /// Starts removing `ids` on another thread; `finish_removal` takes what was done.
    fn remove(&mut self, ids: &[NodeId], how: Removal) {
        self.review = None;
        if let Err(message) = self.session.start_removal(ids, how) {
            self.error = Some(message);
        }
    }

    /// Takes what a finished removal did: only what is gone from the disk counts.
    fn finish_removal(&mut self, removed: Removed) {
        let how = removed.how;
        // Never delete for good without asking: offer it in its own question.
        if let (Some(reason), Some(tree)) = (removed.trash_error, self.session.tree()) {
            self.review = Some(Review::after_trash_failed(
                tree,
                &removed.untrashable,
                reason,
            ));
        }
        if !removed.gone.is_empty() || !removed.halfway.is_empty() {
            self.data_changed(false);
            // Deleting frees space right away; show the disk's new free space.
            self.places.refresh();
        }
        if !removed.gone.is_empty() {
            let items = format::plural(removed.gone.len() as u64, "item");
            let freed = removed.freed;
            self.show_done(match how {
                Removal::Trash => format!("Moved {items} to the Trash · {}", format::bytes(freed)),
                Removal::Delete => format!("Deleted {items} · {} freed", format::bytes(freed)),
            });
        }
        if !removed.failures.is_empty() {
            self.error = Some(removed.failures.join(" "));
        }
    }

    pub fn start_scan(&mut self, path: PathBuf) {
        if let Err(message) = self.session.start_scan(path) {
            self.show_note(message);
        }
    }

    /// A folder that was chosen or dropped: picked on the welcome screen, whose button
    /// scans it (with the question, if there is one), and scanned at once anywhere else.
    pub fn open_folder(&mut self, path: PathBuf) {
        if self.on_welcome() && path.is_dir() {
            self.start.picked = Some(path);
        } else {
            self.start_scan(path);
        }
    }

    /// Whether the welcome screen shows: nothing is scanned and no scan runs.
    fn on_welcome(&self) -> bool {
        self.session.tree().is_none() && !self.session.is_scanning()
    }

    fn is_hidden_space(&self, id: NodeId) -> bool {
        let space = self.session.tree().and_then(Tree::hidden_space);
        space.is_some_and(|(hidden, _)| hidden == id)
    }

    /// Says something was done.
    fn show_done(&mut self, message: impl Into<String>) {
        self.toast = Some(flows::Toast::done(message));
    }

    /// Says anything else, such as why something was refused.
    fn show_note(&mut self, message: impl Into<String>) {
        self.toast = Some(flows::Toast::note(message));
    }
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

/// How a window drives the screen (the standalone app's, or the Dustpanda hub's).
impl flows::Screen for Screen {
    /// Things to do every frame before drawing, shown or not: pick up scan results and
    /// refresh the disks. Every screen a window holds is polled.
    fn poll(&mut self, ctx: &egui::Context) {
        debug_assert!(
            self.queued.is_empty(),
            "the last frame's actions were not carried out (call `apply_queued`)"
        );
        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));
        if !self.places.loaded || (focused && !self.was_focused) {
            self.places.refresh();
        }
        self.was_focused = focused;

        let scans_before = self.session.scan_count();
        if self.session.poll() {
            self.data_changed(self.session.scan_count() > scans_before);
        }
        if let Some(removed) = self.session.poll_removal() {
            self.finish_removal(removed);
        }
        if self.session.is_scanning() || self.session.is_removing() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    /// The keyboard and dropped files: only the screen shown takes them.
    fn handle_input(&mut self, ctx: &egui::Context) {
        // Dropping a folder onto the window picks or scans it.
        let dropped = ctx.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf()));
        if let Some(path) = dropped {
            self.open_folder(path);
        }

        if pressed(ctx, Shortcut::Settings) {
            self.dialog = Some(Dialog::Settings);
        }
        if !self.session.is_scanning() {
            if pressed(ctx, Shortcut::Open) {
                self.queued.push(Action::ChooseFolder);
            }
            let zoom = self.view.zoom;
            let here = self.session.tree().map(|tree| tree.node(zoom));
            if here.is_some_and(|folder| !folder.flags.other_volume)
                && pressed(ctx, Shortcut::Rescan)
            {
                self.queued.push(Action::Rescan(zoom));
            }
        }
        if pressed(ctx, Shortcut::Back) {
            self.queued.push(Action::Back);
        }
        if pressed(ctx, Shortcut::Forward) {
            self.queued.push(Action::Forward);
        }

        // ⌘⌫ (Ctrl+Backspace elsewhere) reviews the selection; ⌥⌘⌫ asks to delete it
        // permanently. In a text field they erase text, and a dialog comes first.
        if ctx.text_edit_focused() || self.review.is_some() || self.dialog.is_some() {
            return;
        }
        let delete_key = ctx.input_mut(|i| {
            i.consume_key(
                egui::Modifiers::COMMAND | egui::Modifiers::ALT,
                egui::Key::Backspace,
            )
        });
        let trash_key =
            ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Backspace));
        if let Some(id) = self
            .view
            .selected
            .filter(|&id| (trash_key || delete_key) && id != Tree::ROOT && !self.busy())
            .filter(|&id| !self.is_hidden_space(id))
        {
            self.review = self
                .session
                .tree()
                .map(|tree| Review::new(tree, &[id], delete_key));
        }
    }

    /// The bar's contents, right of the window buttons: back and forward, where you
    /// are, and the scan menu (just Settings before there are results).
    fn toolbar(&mut self, ui: &mut Ui, helper: &mut dyn FnMut(&mut Ui)) {
        let mut actions = Vec::new();
        match self.has_results() {
            true => {
                toolbar::nav(ui, &self.view, &mut actions);
                toolbar::show(
                    ui,
                    &self.session,
                    &self.view,
                    &self.places,
                    &self.recent,
                    helper,
                    &mut actions,
                );
            }
            false => {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(space::INSET - space::ICON_BUTTON_SLACK);
                    toolbar::settings_button(ui, &mut actions);
                });
            }
        }
        self.queued.extend(actions);
    }

    /// Whether there are results to gather from, so the cleanup bar is shown.
    fn has_results(&self) -> bool {
        let new_scan = self.session.status().is_some_and(|s| s.is_new_scan);
        self.session.tree().is_some() && !new_scan
    }

    fn takes_questions(&self) -> bool {
        !self.has_results()
    }

    fn busy(&self) -> bool {
        self.session.is_scanning() || self.session.is_removing()
    }

    /// The cleanup bar's contents: the gathered items and the button that reviews them.
    /// Draws nothing while there are no results (the window checks `has_results` first;
    /// this guards against a window that doesn't).
    fn cleanup_bar(&mut self, ui: &mut Ui) {
        let Some(tree) = self.session.tree().filter(|_| self.has_results()) else {
            return;
        };
        let coloring = self.view.coloring(tree, theme::palette(ui.ctx()));
        let mut events = Vec::new();
        flows::bar(
            ui,
            "Add files and folders you no longer need, then move them to the Trash together.",
            "item",
            tree,
            &coloring,
            &self.collector,
            self.busy(),
            &mut events,
        );
        self.queued.extend(events.into_iter().map(Action::from));
    }

    /// The screen's content: the folder panel on the left and the map, or on their own
    /// the welcome screen, which also shows a new scan's progress. `surface` says whether its parts are
    /// rounded panels (the standalone window) or panes in one card (the hub).
    fn body(&mut self, ui: &mut Ui, surface: Surface) {
        let p = theme::palette(ui.ctx());
        let new_scan = self.session.status().filter(|s| s.is_new_scan);
        let is_scanning = self.session.is_scanning();
        let protection = self.protection_of_selected();
        let mut actions = Vec::new();
        if surface == Surface::Card {
            self.banners_on(ui, surface);
        }
        let results = match (self.session.tree(), self.session.summary()) {
            (Some(tree), Some(summary)) if new_scan.is_none() => Some((tree, summary)),
            _ => None,
        };
        // Nothing found yet, so nothing to list on the left.
        let Some((tree, summary)) = results else {
            frame::whole_panel(ui, surface, |ui| {
                let page = Welcome {
                    places: &self.places,
                    recent: &self.recent,
                    now: now_secs(),
                    offer: flows::helper::offer(ui.ctx()),
                    surface,
                    scan: new_scan.as_ref(),
                };
                let click = welcome::show(ui, &page, &mut self.start);
                actions.extend(click.map(Action::from));
            });
            self.queued.extend(actions);
            return;
        };
        self.start.ask_waiting(ui.ctx(), crate::ui::AI_HELPER.0);
        let root_name = self.places.name_of(&tree.root_path);
        // The folder panel on the left: the scan's folders.
        frame::side_panel(ui, surface, "disk-folders", 280.0, 480.0, |ui| {
            let collected = self.collector.ids();
            let coloring = self.view.coloring(tree, p);
            let scan = Scan {
                tree,
                root_name: &root_name,
                version: self.session.version(),
                collected: &collected,
                suggested: &self.suggested,
                scanning: is_scanning,
                coloring: &coloring,
            };
            frame::details_strip(ui, "disk-selection", |ui| {
                results::selection_bar(ui, scan, &self.view, protection.as_ref(), &mut actions)
            });
            folder_list::list(ui, scan, &mut self.view, &mut actions);
        });
        frame::main_panel(ui, surface, |ui| {
            let version = self.session.version();
            let collected = self.collector.ids();
            let coloring = self.view.coloring(tree, p);
            let scan = Scan {
                tree,
                root_name: &root_name,
                version,
                collected: &collected,
                suggested: &self.suggested,
                scanning: is_scanning,
                coloring: &coloring,
            };
            frame::main_header(ui, |ui| {
                results::header(
                    ui,
                    scan,
                    summary,
                    &self.view,
                    self.session.last_duration(),
                    self.places.volume_of(&summary.root_path),
                    &mut actions,
                );
            });
            let (view, cache) = (&self.view, &mut self.maps);
            match view.map {
                MapView::Treemap => maps::treemap(ui, scan, view, cache, &mut actions),
                MapView::Sunburst => maps::sunburst(ui, scan, view, cache, &mut actions),
            }
        });
        self.queued.extend(actions);
    }

    /// What floats over the window: the review, the dialogs and the toast.
    fn overlays(&mut self, ctx: &egui::Context) {
        let p = theme::palette(ctx);
        let mut actions = Vec::new();
        if let (Some(review), Some(tree)) = (&mut self.review, self.session.tree()) {
            let coloring = self.view.coloring(tree, p);
            let mut events = Vec::new();
            flows::review(
                ctx,
                egui::Id::unique(env!("CARGO_PKG_NAME")),
                tree,
                &coloring,
                review,
                &mut events,
            );
            actions.extend(events.into_iter().map(Action::from));
        }
        if let Some(dialog) = self.dialog {
            let mut events = Vec::new();
            match dialog {
                Dialog::Settings => flows::dialogs::settings(
                    ctx,
                    "Colors for the whole app, including the map and the sunburst.",
                    theme::choice(ctx),
                    self.places.full_disk_access,
                    &mut events,
                ),
                Dialog::HiddenSpace => {
                    if let Some(summary) = self.session.summary() {
                        dialogs::hidden_space(ctx, summary, &mut actions);
                    }
                }
                Dialog::Locked => {
                    if let Some(tree) = self.session.tree() {
                        let version = self.session.version();
                        if self.locked.as_ref().is_none_or(|(v, _)| *v != version) {
                            self.locked = Some((version, dialogs::Locked::of(tree)));
                        }
                        let (_, locked) = self.locked.as_mut().expect("just listed");
                        dialogs::locked(
                            ctx,
                            locked,
                            self.places.full_disk_access,
                            tree.hidden_space().is_some(),
                            &mut actions,
                        );
                    }
                }
                Dialog::FullDiskAccess => flows::dialogs::full_disk_access(ctx, &mut events),
            }
            actions.extend(events.into_iter().map(Action::from));
        }
        let id = egui::Id::unique(env!("CARGO_PKG_NAME"));
        if let Some(status) = self.session.removal_status() {
            let message = flows::removal_message(status.how, status.done, status.total);
            flows::progress(ctx, id, &message);
        }
        flows::toast(ctx, id, &mut self.toast);
        self.queued.extend(actions);
    }

    /// Carries out what the person did while the frame was drawn.
    fn apply_queued(&mut self, ctx: &egui::Context) {
        for action in std::mem::take(&mut self.queued) {
            self.apply(ctx, action);
        }
    }

    fn picks(&self, ctx: &egui::Context, f: &mut dyn FnMut(Option<flows::Picks<'_>>)) {
        let Some(tree) = self.session.tree().filter(|_| self.has_results()) else {
            return f(None);
        };
        let coloring = self.view.coloring(tree, theme::palette(ctx));
        f(Some(flows::Picks {
            tree,
            marks: &coloring,
            collector: &self.collector,
            open: Some(self.view.zoom),
        }));
    }

    fn handle(&mut self, event: flows::Event) {
        self.queued.push(Action::from(event));
    }
}
