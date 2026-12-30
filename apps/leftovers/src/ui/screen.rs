//! Dustpanda Apps' screen: its state, its layout, and what each action does.

mod removing;

use super::icons::Icons;
use super::{header, list, opened, shelves};
use crate::find::{self, Domain, Kind as PieceKind, Places};
use crate::gather::Search;
use crate::inventory::{Entry, Inventory, Tab};
use crate::system;
use eframe::egui::{self, Align, Layout, Margin, Ui};
use flows::{Collector, Review, Watch};
use kit::format;
use kit::frame::{self, Surface, Tone};
use kit::shortcuts::{Shortcut, pressed};
use kit::theme::space;
use kit::theme::{self, Palette, ThemeChoice};
use kit::widgets::icons::Icon;
use kit::widgets::{self, Kind, Nav};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use sweep::scan::NodeId;
use sweep::system::platform;
use sweep::system::removal::Removal;

/// What is selected: an app (by its anchor) or one of its pieces.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Selected {
    App(NodeId),
    Piece(NodeId),
}

pub enum Action {
    /// Look through the apps again.
    Refresh,
    ChooseApp,
    Select(Selected),
    ToggleExpand(NodeId),
    /// Take an app apart in the map, or go back to all of them.
    Open(Option<NodeId>),
    /// Take the app this belongs to apart in the map, with it selected.
    OpenItem(NodeId),
    Back,
    Forward,
    SetTab(Tab),
    SetSearch(String),
    /// Gather or take back an app.
    ToggleCleanup(NodeId),
    /// Leave a piece out of its app's removal, or put it back in.
    ToggleLeftOut(NodeId),
    Reveal(NodeId),
    CopyPath(NodeId),
    Quit(NodeId),
    AskToRemove(Vec<NodeId>),
    RemoveFromCleanup(NodeId),
    /// Put the AI helper's suggestions the person chose in Cleanup.
    AddToCleanup(Vec<NodeId>),
    /// The items the AI helper suggests now.
    Suggest(Vec<NodeId>),
    Remove(Vec<NodeId>, Removal),
    CancelRemoval,
    ShowSettings,
    SetTheme(ThemeChoice),
    ShowFullDiskAccess,
    OpenFullDiskAccessSettings,
    CloseDialog,
    DismissError,
}

/// What the shared parts (`flows`) report, as Dustpanda Apps actions.
impl From<flows::Event> for Action {
    fn from(event: flows::Event) -> Self {
        use flows::Event;
        match event {
            Event::Review(ids) => Action::AskToRemove(ids),
            Event::Select(id) => Action::Select(Selected::App(id)),
            Event::Open(id) => Action::OpenItem(id),
            Event::RemoveFromCleanup(id) => Action::RemoveFromCleanup(id),
            Event::Remove(ids, how) => Action::Remove(ids, how),
            Event::Free(id) => Action::Quit(id),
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
enum Dialog {
    Settings,
    FullDiskAccess,
}

/// How the apps are shown, and what is selected and open.
#[derive(Default)]
pub struct View {
    pub tab: Tab,
    pub selected: Option<Selected>,
    /// Apps whose pieces show under them in the list.
    pub expanded: HashSet<NodeId>,
    /// The app taken apart in the map; every app when none.
    pub opened: Option<NodeId>,
    /// The app Back left, for Forward.
    pub forward: Option<NodeId>,
    pub search: String,
}

/// What the screens read each frame.
#[derive(Clone, Copy)]
pub struct Shown<'a> {
    pub inventory: &'a Inventory,
    pub view: &'a View,
    pub collected: &'a HashSet<NodeId>,
    /// What the AI helper suggests, marked in the list.
    pub suggested: &'a HashSet<NodeId>,
    pub left_out: &'a HashSet<NodeId>,
    pub running: &'a [PathBuf],
    pub icons: &'a Icons,
    pub palette: &'static Palette,
    pub now: u64,
    pub home: Option<&'a Path>,
    pub full_disk_access: Option<bool>,
    pub this_program: Option<&'a Path>,
}

impl<'a> Shown<'a> {
    /// The apps of the list shown that match the search, in order: installed apps oldest
    /// first, removed apps largest first. Pieces left out don't change the order, so rows
    /// stay put while pieces are ticked.
    pub fn apps(&self) -> Vec<&'a Entry> {
        let search = self.view.search.trim().to_lowercase();
        let mut apps: Vec<&Entry> = self
            .inventory
            .list(self.view.tab)
            .iter()
            .filter(|e| search.is_empty() || e.name.to_lowercase().contains(&search))
            .filter(|e| e.anchor().is_some())
            .collect();
        // The inventory already keeps removed apps largest first.
        if self.view.tab == Tab::Installed {
            apps.sort_by_key(|e| match e.last_used {
                0 => u64::MAX,
                t => t,
            });
        }
        apps
    }

    /// What "Choose all" is about: the apps of the list shown, but not those that can't go:
    /// the app this runs in, and the ones macOS protects (only their files would be removed).
    pub fn choosable(&self) -> Vec<NodeId> {
        let is_this_app = |entry: &Entry| {
            entry
                .bundle()
                .zip(self.this_program)
                .is_some_and(|(b, program)| program.starts_with(self.inventory.tree.path(b)))
        };
        self.apps()
            .into_iter()
            .filter(|entry| !entry.protected && !is_this_app(entry))
            .filter_map(Entry::anchor)
            .collect()
    }

    /// The app `anchor` stands for.
    pub fn app(&self, anchor: NodeId) -> Option<&'a Entry> {
        self.inventory
            .find(anchor)
            .map(|at| self.inventory.entry(at))
    }

    /// The app a piece belongs to.
    pub fn owner(&self, piece: NodeId) -> Option<&'a Entry> {
        self.inventory
            .owner(piece)
            .map(|at| self.inventory.entry(at))
    }

    /// The app taken apart in the map.
    pub fn opened(&self) -> Option<&'a Entry> {
        self.view.opened.and_then(|id| self.app(id))
    }

    pub fn is_removed(&self, entry: &Entry) -> bool {
        entry.bundle().is_none()
    }

    /// Its age step: how long since it was opened (a removed app: since its files changed).
    pub fn age_step(&self, entry: &Entry) -> usize {
        match entry.last_used {
            0 => 5,
            t => theme::age_step(self.now.saturating_sub(t)),
        }
    }

    /// The app's color in the charts: how long it has gone unopened.
    pub fn color(&self, entry: &Entry) -> egui::Color32 {
        match entry.last_used {
            0 => self.palette.border_strong,
            _ => self.palette.age[self.age_step(entry)],
        }
    }

    /// What removing the app frees: everything but the pieces left out.
    pub fn size(&self, entry: &Entry) -> u64 {
        let tree = &self.inventory.tree;
        entry
            .to_remove(self.left_out)
            .iter()
            .map(|p| tree.node(p.id).size)
            .sum()
    }

    /// The app's own icon, once it is read (a removed app has none).
    pub fn icon(&self, entry: &Entry) -> Option<&'a egui::TextureHandle> {
        self.icons.of(&self.inventory.tree.path(entry.bundle()?))
    }

    /// Whether a program inside the app is running.
    pub fn is_running(&self, entry: &Entry) -> bool {
        entry
            .bundle()
            .is_some_and(|b| system::is_running(&self.inventory.tree.path(b), self.running))
    }

    /// `path` with the home folder shown as "~".
    pub fn short_path(&self, path: &Path) -> String {
        match self.home.and_then(|home| path.strip_prefix(home).ok()) {
            Some(rest) => format!("~/{}", rest.display()),
            None => path.display().to_string(),
        }
    }

    /// Where a piece is: the folder it is in ("~/Library/Caches").
    pub fn piece_folder(&self, id: NodeId) -> String {
        let path = self.inventory.tree.path(id);
        path.parent()
            .map(|p| self.short_path(p))
            .unwrap_or_default()
    }

    /// "/Applications/Docker.app and 8 places in your Library", or for a removed app
    /// "5 places in your Library".
    pub fn place_line(&self, entry: &Entry) -> String {
        let places = entry
            .leftovers()
            .iter()
            .filter(|p| !self.left_out.contains(&p.id))
            .count() as u64;
        let library = format!("{} in your Library", format::plural(places, "place"));
        match entry.bundle() {
            Some(bundle) if places == 0 => self.inventory.tree.path(bundle).display().to_string(),
            Some(bundle) => format!(
                "{} and {library}",
                self.inventory.tree.path(bundle).display()
            ),
            None => library,
        }
    }

    /// "opened 8 months ago", "open now", "last used 2 years ago".
    pub fn used_line(&self, entry: &Entry) -> String {
        if self.is_running(entry) {
            return "open now".into();
        }
        let verb = if self.is_removed(entry) {
            "last used"
        } else {
            "opened"
        };
        match entry.last_used {
            0 => format!("never {verb}"),
            t if self.now.saturating_sub(t) < 86_400 => format!("{verb} today"),
            t => format!("{verb} {}", format::ago(self.now.saturating_sub(t))),
        }
    }

    /// How many of the app's chosen pieces are in /Library, where removing asks for a password.
    pub fn needs_password(&self, entry: &Entry) -> usize {
        entry
            .to_remove(self.left_out)
            .iter()
            .filter(|p| p.domain == Domain::System)
            .count()
    }

    /// What goes with the app, in a sentence: "Its container, caches and settings go
    /// with it (16.9 GB)."
    pub fn goes_with(&self, entry: &Entry) -> String {
        let tree = &self.inventory.tree;
        let pieces: Vec<_> = entry
            .to_remove(self.left_out)
            .into_iter()
            .filter(|p| p.kind != PieceKind::App)
            .collect();
        if self.is_removed(entry) {
            return "Left by an app you removed. Nothing on this Mac uses them now.".into();
        }
        if pieces.is_empty() {
            return "It keeps nothing in your Library.".into();
        }
        let mut kinds: Vec<(PieceKind, u64)> = Vec::new();
        for piece in &pieces {
            let size = tree.node(piece.id).size;
            match kinds.iter_mut().find(|(k, _)| *k == piece.kind) {
                Some((_, total)) => *total += size,
                None => kinds.push((piece.kind, size)),
            }
        }
        kinds.sort_by_key(|(_, size)| std::cmp::Reverse(*size));
        let names: Vec<String> = kinds
            .iter()
            .take(3)
            .map(|(k, _)| k.label().to_lowercase())
            .collect();
        let names = match names.as_slice() {
            [one] => one.clone(),
            [a, b] => format!("{a} and {b}"),
            [a, b, c] if kinds.len() == 3 => format!("{a}, {b} and {c}"),
            [a, b, _] => format!("{a}, {b} and more"),
            _ => String::new(),
        };
        let total: u64 = pieces.iter().map(|p| tree.node(p.id).size).sum();
        format!("Its {names} go with it ({}).", format::bytes(total))
    }
}

/// How the shared Cleanup bar and review show an app: one item for the app and
/// everything it keeps.
impl flows::Marks for Shown<'_> {
    fn color(&self, id: NodeId) -> Option<egui::Color32> {
        self.app(id).map(|e| self.color(e))
    }

    fn name(&self, id: NodeId) -> Option<String> {
        self.app(id).map(|e| e.name.clone())
    }

    fn size(&self, id: NodeId) -> Option<u64> {
        self.app(id).map(|e| self.size(e))
    }

    /// What an app keeps that it is, or is in.
    fn opens(&self, id: NodeId) -> Option<NodeId> {
        let chain = self.inventory.tree.ancestors(id);
        chain.into_iter().rev().find(|&id| self.owner(id).is_some())
    }

    /// A removed app has no last opening, only the last change of its files.
    fn opened(&self, id: NodeId) -> Option<u64> {
        self.app(id)
            .filter(|e| !self.is_removed(e))
            .map(|e| e.last_used)
    }

    fn place(&self, id: NodeId) -> Option<String> {
        self.app(id).map(|e| self.place_line(e))
    }

    fn note(&self, id: NodeId) -> Option<String> {
        self.app(id).map(|e| self.goes_with(e))
    }

    /// Only whole apps: a file an app keeps offers the app with everything it keeps.
    fn suggest_as(&self, id: NodeId) -> Option<NodeId> {
        self.app(id)
            .or_else(|| self.owner(id))
            .and_then(Entry::anchor)
    }

    /// An open app waits: its files are in use until it quits.
    fn held(&self, id: NodeId) -> Option<flows::Hold> {
        let entry = self.app(id).filter(|e| self.is_running(e))?;
        Some(flows::Hold {
            why: format!(
                "{} is open. Quit it first; its files are in use.",
                entry.name
            ),
            free: entry
                .bundle_id
                .is_some()
                .then(|| format!("Quit {}", entry.name)),
        })
    }

    fn caution(&self, id: NodeId) -> Option<String> {
        let entry = self.app(id)?;
        match self.needs_password(entry) {
            0 => None,
            1 => Some("One item is in /Library and asks for your password".into()),
            n => Some(format!(
                "{n} items are in /Library and ask for your password"
            )),
        }
    }

    fn review_heading(&self, ids: &[NodeId]) -> Option<(String, String)> {
        let title = match ids {
            [id] => format!("Remove “{}”?", self.app(*id)?.name),
            _ => format!("Remove {}?", format::plural(ids.len() as u64, "app")),
        };
        let blurb = "Each app goes with everything it keeps in your Library. Move them to the Trash to keep a way back, or delete them permanently to free the space right away.";
        Some((title, blurb.into()))
    }

    fn review_count(&self, ids: &[NodeId]) -> Option<String> {
        let places: usize = ids
            .iter()
            .filter_map(|&id| self.app(id))
            .map(|e| e.to_remove(self.left_out).len())
            .sum();
        Some(format!(
            "in {}, {}",
            format::plural(ids.len() as u64, "app"),
            format::plural(places as u64, "place")
        ))
    }
}

/// How items that need the password are removed.
#[derive(Clone, Copy)]
pub(super) struct AdminRemoval(pub fn(&[PathBuf], Removal, &Places) -> Result<(), String>);

impl Default for AdminRemoval {
    fn default() -> Self {
        AdminRemoval(system::remove_as_admin)
    }
}

/// Dustpanda Apps' screen: the apps found, what is shown and picked, and everything drawn
/// from it. The standalone app (`App`) puts it in its own window; the Dustpanda hub
/// puts the same screen in its card.
#[derive(Default)]
pub struct Screen {
    pub(super) inventory: Option<Inventory>,
    pub(super) search: Option<Search>,
    pub(super) view: View,
    pub(super) collector: Collector,
    /// What the AI helper suggests (marked in the list).
    pub(super) suggested: HashSet<NodeId>,
    /// Pieces left out of their app's removal.
    left_out: HashSet<NodeId>,
    review: Option<Review>,
    dialog: Option<Dialog>,
    /// A problem with an action.
    pub(super) error: Option<String>,
    toast: Option<flows::Toast>,
    /// The programs running, as last read.
    pub(super) running: Vec<PathBuf>,
    running_watch: Watch<Vec<PathBuf>>,
    /// Why an app that was asked to quit didn't, once it has said so.
    quit_failed: Arc<Mutex<Option<String>>>,
    pub(super) icons: Icons,
    pub(super) full_disk_access: Option<bool>,
    disk_name: String,
    /// The program running this, to know its own app in the list.
    pub(super) this_program: Option<PathBuf>,
    /// An app to show once the search is done (given on the command line).
    pending: Option<PathBuf>,
    was_focused: bool,
    /// The time when this frame began, in seconds since 1970 (for "opened 3 days ago").
    now: u64,
    /// Whether the first search has started (it starts on the first poll).
    started: bool,
    /// What the person did while this frame was drawn. The window must call
    /// `apply_queued` after drawing, every frame.
    queued: Vec<Action>,
    /// Where to look instead of this computer (tests use a made-up one, without Spotlight
    /// and with the running programs fixed).
    pub(super) places: Option<Places>,
    pub(super) made_up: bool,
    /// Removes what needs the password (tests swap it for one that asks no one).
    pub(super) remove_as_admin: AdminRemoval,
    /// Apps being removed, on another thread.
    pub(super) removing: Option<removing::Removing>,
}

/// The apps as the views read them (`Shown`), or None until the first search is done.
/// Built from the screen's fields one by one, so the caller may still change the others.
macro_rules! shown {
    ($screen:expr, $palette:expr, $collected:expr, $home:expr) => {
        $screen.inventory.as_ref().map(|inventory| Shown {
            inventory,
            view: &$screen.view,
            collected: $collected,
            suggested: &$screen.suggested,
            left_out: &$screen.left_out,
            running: &$screen.running,
            icons: &$screen.icons,
            palette: $palette,
            now: $screen.now,
            home: $home,
            full_disk_access: $screen.full_disk_access,
            this_program: $screen.this_program.as_deref(),
        })
    };
}

/// What the screen remembers between launches: nothing yet (the window keeps the
/// theme), but the same shape as the other apps' screens.
#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct ScreenSettings {}

impl Screen {
    /// Dustpanda Apps' screen on this computer. It starts looking through the apps when it is
    /// first polled.
    pub fn new(_settings: ScreenSettings) -> Self {
        Screen {
            places: Places::here(),
            this_program: std::env::current_exe().ok(),
            ..Screen::default()
        }
    }

    pub fn settings(&self) -> ScreenSettings {
        ScreenSettings {}
    }

    /// Shows an app taken apart: now, or once the apps are found.
    pub fn open(&mut self, app: PathBuf) {
        if self.inventory.is_some() {
            self.show_app(app);
        } else {
            self.pending = Some(app);
        }
    }

    fn home(&self) -> Option<PathBuf> {
        self.places.as_ref().map(|places| places.home.clone())
    }

    /// Starts looking through the apps (again).
    pub(super) fn refresh(&mut self) {
        self.started = true;
        if self.places.is_none() && !self.made_up {
            self.places = Places::here();
        }
        // Without a home folder there is nowhere to look; `header::no_home` says so.
        let Some(places) = self.places.clone() else {
            return;
        };
        self.full_disk_access = platform::full_disk_access();
        self.disk_name = sweep::system::volumes::list()
            .into_iter()
            .find(|v| v.mount_point == "/")
            .map_or_else(|| "Macintosh HD".to_string(), |v| v.name);
        self.search = Some(Search::start(places, !self.made_up));
    }

    /// Waits for the search to finish (tests).
    #[cfg(test)]
    pub(super) fn wait_for_search(&mut self) {
        let started = std::time::Instant::now();
        while self.search.is_some() && started.elapsed() < Duration::from_secs(20) {
            self.take_search();
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Picks up a finished search: a fresh start, nothing gathered or selected.
    fn take_search(&mut self) {
        let Some(inventory) = self.search.as_ref().and_then(Search::poll) else {
            return;
        };
        self.search = None;
        self.inventory = Some(inventory);
        self.collector.clear();
        self.left_out.clear();
        self.review = None;
        let tab = self.view.tab;
        let search = std::mem::take(&mut self.view.search);
        self.view = View {
            tab,
            search,
            ..View::default()
        };
        if let Some(path) = self.pending.take() {
            self.show_app(path);
        }
    }

    pub(super) fn apply(&mut self, ctx: &egui::Context, action: Action) {
        match action {
            Action::Refresh => {
                // Not while removing: a new search would give the pieces new ids.
                if self.search.is_none() && self.removing.is_none() {
                    self.refresh();
                }
            }
            Action::ChooseApp => {
                let start = self.places.as_ref().map_or_else(
                    || PathBuf::from("/Applications"),
                    |p| p.root.join("Applications"),
                );
                if let Some(path) = rfd::FileDialog::new()
                    .set_title("Choose an app to remove")
                    .set_directory(start)
                    .add_filter("Apps", &["app"])
                    .pick_file()
                {
                    self.show_app(path);
                }
            }
            Action::Select(selected) => self.select(selected),
            Action::ToggleExpand(id) => {
                if !self.view.expanded.remove(&id) {
                    self.view.expanded.insert(id);
                }
            }
            Action::Open(anchor) => {
                if anchor.is_none() {
                    self.go_back();
                } else {
                    self.view.opened = anchor;
                    self.view.forward = None;
                    if let Some(id) = anchor {
                        self.view.selected = Some(Selected::App(id));
                    }
                }
            }
            Action::OpenItem(id) => {
                let anchor = self.inventory.as_ref().and_then(|inventory| {
                    let at = inventory.owner(id)?;
                    inventory.entry(at).anchor()
                });
                if let Some(anchor) = anchor {
                    // Shows its list first, when that is the other one.
                    self.select(if id == anchor {
                        Selected::App(id)
                    } else {
                        Selected::Piece(id)
                    });
                    self.view.opened = Some(anchor);
                    self.view.forward = None;
                }
            }
            Action::Back => self.go_back(),
            Action::Forward => {
                if let Some(id) = self.view.forward.take() {
                    self.view.opened = Some(id);
                    self.view.selected = Some(Selected::App(id));
                }
            }
            Action::SetTab(tab) => {
                if self.view.tab != tab {
                    self.view.tab = tab;
                    self.view.selected = None;
                    self.view.opened = None;
                    self.view.forward = None;
                }
            }
            Action::SetSearch(text) => self.view.search = text,
            Action::ToggleCleanup(anchor) => self.toggle(anchor),
            Action::ToggleLeftOut(id) => {
                if !self.left_out.remove(&id) {
                    self.left_out.insert(id);
                }
            }
            Action::Reveal(id) => {
                if let Some(path) = self.path_of(id)
                    && let Err(err) = platform::reveal_in_file_manager(&path)
                {
                    self.error = Some(flows::cannot_show(&path, &err));
                }
            }
            Action::CopyPath(id) => {
                if let Some(path) = self.path_of(id) {
                    ctx.copy_text(path.display().to_string());
                    self.show_done("Path copied");
                }
            }
            Action::Quit(anchor) => {
                let id = self.entry(anchor).and_then(|e| e.bundle_id.clone());
                if let Some(id) = id {
                    // It may ask to save first, so nothing waits for it here.
                    let (failed, ctx) = (self.quit_failed.clone(), ctx.clone());
                    std::thread::spawn(move || {
                        if let Err(err) = system::quit(&id) {
                            *failed.lock().unwrap_or_else(|e| e.into_inner()) = Some(err);
                            ctx.request_repaint();
                        }
                    });
                }
                self.running_watch.read_again();
            }
            Action::AskToRemove(ids) => {
                self.review = self
                    .inventory
                    .as_ref()
                    .map(|inv| Review::new(&inv.tree, &ids, false));
            }
            Action::RemoveFromCleanup(id) => self.collector.remove(&[id]),
            Action::AddToCleanup(ids) => {
                self.suggested.retain(|id| !ids.contains(id));
                for id in ids {
                    if !self.collector.ids().contains(&id) {
                        self.toggle(id);
                    }
                }
            }
            Action::Suggest(ids) => self.suggested = ids.into_iter().collect(),
            Action::Remove(ids, how) => self.remove(&ids, how),
            Action::CancelRemoval => self.review = None,
            Action::ShowSettings => self.dialog = Some(Dialog::Settings),
            Action::SetTheme(id) => theme::apply(ctx, id),
            Action::ShowFullDiskAccess => self.dialog = Some(Dialog::FullDiskAccess),
            Action::OpenFullDiskAccessSettings => {
                if let Err(err) = platform::open_full_disk_access_settings() {
                    self.error = Some(err.to_string());
                }
            }
            Action::CloseDialog => self.dialog = None,
            Action::DismissError => self.error = None,
        }
    }

    /// How many apps are in Cleanup.
    #[cfg(test)]
    pub(super) fn cleanup_len(&self) -> usize {
        self.collector.items().len()
    }

    fn entry(&self, anchor: NodeId) -> Option<&Entry> {
        let inventory = self.inventory.as_ref()?;
        inventory.find(anchor).map(|at| inventory.entry(at))
    }

    fn path_of(&self, id: NodeId) -> Option<PathBuf> {
        self.inventory.as_ref().map(|inv| inv.tree.path(id))
    }

    fn go_back(&mut self) {
        if self.view.opened.is_some() {
            self.view.forward = self.view.opened.take();
        }
    }

    fn select(&mut self, selected: Selected) {
        let Some(inventory) = &self.inventory else {
            return;
        };
        let anchor = match selected {
            Selected::App(id) => Some(id),
            Selected::Piece(id) => inventory
                .owner(id)
                .and_then(|at| inventory.entry(at).anchor()),
        };
        // An app from the other list (picked in the Cleanup bar) shows its list.
        if let Some((tab, _)) = anchor.and_then(|a| inventory.find(a))
            && tab != self.view.tab
        {
            self.view.tab = tab;
            self.view.opened = None;
            self.view.forward = None;
        }
        // Another app than the one taken apart goes back to all of them.
        if let Some(open) = self.view.opened
            && anchor != Some(open)
        {
            self.view.forward = self.view.opened.take();
        }
        if let (Selected::Piece(_), Some(anchor)) = (selected, anchor) {
            self.view.expanded.insert(anchor);
        }
        self.view.selected = Some(selected);
    }

    /// Shows an app found anywhere: selected and taken apart, added to the list first
    /// when it is somewhere else than the app folders.
    fn show_app(&mut self, path: PathBuf) {
        if self.search.is_some() {
            self.pending = Some(path);
            return;
        }
        let (Some(inventory), Some(places)) = (&mut self.inventory, &self.places) else {
            return;
        };
        let Some(app) = find::read_app(&path) else {
            self.error = Some(format!(
                "“{}” isn’t an app. Choose one whose name ends in .app.",
                path.display()
            ));
            return;
        };
        let others: HashSet<String> = inventory
            .installed
            .iter()
            .filter_map(|e| e.bundle_id.clone())
            .filter(|id| Some(id) != app.bundle_id.as_ref())
            .collect();
        let leftovers = find::leftovers_of(places, &app, &others);
        let opened = if self.made_up {
            None
        } else {
            system::last_opened(std::slice::from_ref(&app.path))
                .first()
                .copied()
                .flatten()
        };
        let anchor = inventory.add((app, opened, leftovers));
        self.view.tab = Tab::Installed;
        self.view.search.clear();
        self.view.selected = Some(Selected::App(anchor));
        self.view.opened = Some(anchor);
        self.view.forward = None;
    }

    /// Gathers an app, or takes it back when it is gathered.
    fn toggle(&mut self, anchor: NodeId) {
        let Some(inventory) = &self.inventory else {
            return;
        };
        if self.collector.ids().contains(&anchor) {
            self.collector.remove(&[anchor]);
            return;
        }
        self.collector.add(&inventory.tree, anchor);
    }

    /// The message on screen now, if any.
    #[cfg(test)]
    pub(super) fn toast_text(&self) -> Option<&str> {
        self.toast.as_ref().map(|t| t.message.as_str())
    }

    /// Says something was done.
    fn show_done(&mut self, message: impl Into<String>) {
        self.toast = Some(flows::Toast::done(message));
    }
}

/// The top bar: back and forward, where the map is, look again, Choose App…, settings.
fn toolbar(
    ui: &mut Ui,
    shown: Option<&Shown>,
    searching: bool,
    disk_name: &str,
    helper: &mut dyn FnMut(&mut Ui),
    actions: &mut Vec<Action>,
) {
    ui.spacing_mut().item_spacing.x = 2.0;
    let opened = shown.and_then(|s| s.opened());
    let can_forward = shown.is_some_and(|s| s.view.forward.is_some());
    match widgets::nav_buttons(ui, opened.is_some(), can_forward) {
        Some(Nav::Back) => actions.push(Action::Back),
        Some(Nav::Forward) => actions.push(Action::Forward),
        None => {}
    }
    let tab = shown.map_or(Tab::Installed, |s| s.view.tab);
    let place = match tab {
        Tab::Installed => "Applications",
        Tab::Removed => "Already removed",
    };
    let parts: Vec<(String, bool)> = match opened {
        Some(entry) => vec![(place.to_string(), true), (entry.name.clone(), false)],
        None => vec![(disk_name.to_string(), false), (place.to_string(), false)],
    };
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.add_space(space::INSET - space::ICON_BUTTON_SLACK);
        ui.spacing_mut().item_spacing.x = 10.0;
        if widgets::settings_button(ui).clicked() {
            actions.push(Action::ShowSettings);
        }
        helper(ui);
        if widgets::button_sized(ui, "Choose App…", Kind::Normal, !searching, 36.0)
            .on_hover_text("Pick an app anywhere on your Mac to see what it keeps")
            .clicked()
        {
            actions.push(Action::ChooseApp);
        }
        if widgets::icon_button(
            ui,
            Icon::Rescan,
            "Look through your apps again",
            false,
            !searching,
        )
        .clicked()
        {
            actions.push(Action::Refresh);
        }
        ui.add_space(12.0);
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            if widgets::breadcrumbs(ui, &parts) == Some(0) && opened.is_some() {
                actions.push(Action::Back);
            }
        });
    });
}

/// A problem, across the top of the work area, with a way to dismiss it.
fn error_strip(ui: &mut Ui, surface: Surface, message: &str, actions: &mut Vec<Action>) {
    let margin = surface.banner_margin();
    if frame::banner(ui, Tone::Caution, message, &["Dismiss"], margin).is_some() {
        actions.push(Action::DismissError);
    }
}

/// The time now, in seconds since 1970.
fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// How a window drives the screen (the standalone app's, or the Dustpanda hub's).
impl flows::Screen for Screen {
    /// Things to do every frame before drawing, shown or not: pick up the search, check
    /// what runs. Every screen a window holds is polled.
    fn poll(&mut self, ctx: &egui::Context) {
        debug_assert!(
            self.queued.is_empty(),
            "the last frame's actions were not carried out (call `apply_queued`)"
        );
        self.now = now_secs();
        if !self.started {
            self.refresh();
        }
        if self.search.is_some() {
            self.take_search();
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        if self.removing.is_some() {
            self.finish_removing();
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));
        if focused && !self.was_focused && !self.made_up {
            self.full_disk_access = platform::full_disk_access();
        }
        self.was_focused = focused;
        // Which apps are open, every couple of seconds.
        if !self.made_up {
            let every = Duration::from_secs(2);
            if self.inventory.is_some()
                && let Some(running) = self
                    .running_watch
                    .poll(ctx, every, system::running_programs)
            {
                self.running.clone_from(running);
            }
            ctx.request_repaint_after(every);
        }
        let quit_failed = self
            .quit_failed
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        if quit_failed.is_some() {
            self.error = quit_failed;
        }
        if let Some(inventory) = &self.inventory {
            let bundles = inventory
                .installed
                .iter()
                .filter_map(|app| app.bundle())
                .map(|id| inventory.tree.path(id));
            self.icons.load(ctx, bundles);
            self.icons.poll(ctx);
        }
    }

    /// The keyboard and dropped files: only the screen shown takes them.
    fn handle_input(&mut self, ctx: &egui::Context) {
        // Dropping an app onto the window shows it.
        let dropped = ctx.input(|i| {
            i.raw
                .dropped_files
                .first()
                .map(|f| f.path().to_path_buf())
                .filter(|p| !p.as_os_str().is_empty())
        });
        if let Some(path) = dropped {
            self.show_app(path);
        }
        if pressed(ctx, Shortcut::Settings) {
            self.dialog = Some(Dialog::Settings);
        }
        if self.search.is_none() {
            if pressed(ctx, Shortcut::Open) {
                self.queued.push(Action::ChooseApp);
            }
            if pressed(ctx, Shortcut::Rescan) {
                self.queued.push(Action::Refresh);
            }
        }
        if pressed(ctx, Shortcut::Back) {
            self.queued.push(Action::Back);
        }
        if pressed(ctx, Shortcut::Forward) {
            self.queued.push(Action::Forward);
        }
        let quiet = self.review.is_none() && self.dialog.is_none();
        if quiet
            && self.view.opened.is_some()
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            self.go_back();
        }
    }

    /// The bar's contents, right of the window buttons: Installed and Already removed,
    /// the search, Choose App and Settings.
    fn toolbar(&mut self, ui: &mut Ui, helper: &mut dyn FnMut(&mut Ui)) {
        let p = theme::palette(ui.ctx());
        let collected = self.collector.ids();
        let home = self.home();
        let mut actions = Vec::new();
        let shown = shown!(self, p, &collected, home.as_deref());
        toolbar(
            ui,
            shown.as_ref(),
            flows::Screen::busy(self),
            &self.disk_name,
            helper,
            &mut actions,
        );
        self.queued.extend(actions);
    }

    /// Whether the apps have been found, so the cleanup bar is shown.
    fn has_results(&self) -> bool {
        self.inventory.is_some()
    }

    fn busy(&self) -> bool {
        self.search.is_some() || self.removing.is_some()
    }

    /// The cleanup bar's contents: the gathered apps and the button that reviews them.
    /// Draws nothing while there are no results (the window checks `has_results` first;
    /// this guards against a window that doesn't).
    fn cleanup_bar(&mut self, ui: &mut Ui) {
        let p = theme::palette(ui.ctx());
        let collected = self.collector.ids();
        let home = self.home();
        let mut events = Vec::new();
        if let Some(shown) = shown!(self, p, &collected, home.as_deref()) {
            flows::bar(
                ui,
                match self.view.tab {
                    Tab::Installed => {
                        "Tick the apps you don’t use, then move them to the Trash with everything they keep."
                    }
                    Tab::Removed => {
                        "Tick the removed apps whose files you no longer need, then move them to the Trash."
                    }
                },
                "app",
                &shown.inventory.tree,
                &shown,
                &self.collector,
                flows::Screen::busy(self),
                &mut events,
            );
        }
        self.queued.extend(events.into_iter().map(Action::from));
    }

    /// The screen's content: the error strip, the app panel on the left and the map of
    /// apps (or one app taken apart). `surface` says whether its parts are rounded panels
    /// (the standalone window) or panes in one card (the hub).
    fn body(&mut self, ui: &mut Ui, surface: Surface) {
        let p = theme::palette(ui.ctx());
        let collected = self.collector.ids();
        let home = self.home();
        let mut actions = Vec::new();
        let shown = shown!(self, p, &collected, home.as_deref());
        if let Some(message) = &self.error {
            error_strip(ui, surface, message, &mut actions);
        }
        frame::side_panel(
            ui,
            surface,
            "leftovers-apps",
            300.0,
            520.0,
            |ui| match &shown {
                Some(shown) => {
                    frame::details_strip(ui, "leftovers-details", |ui| {
                        list::details(ui, shown, &mut actions)
                    });
                    list::list(ui, shown, &mut actions);
                }
                None if self.search.is_none() => {}
                None => header::waiting_list(ui),
            },
        );
        frame::main_panel(ui, surface, |ui| match &shown {
            None if self.search.is_none() => frame::pane(ui, surface, Margin::same(16), |ui| {
                header::no_home(ui, &mut actions)
            }),
            None => frame::pane(ui, surface, Margin::same(16), |ui| {
                let started = self.search.as_ref().map(|s| s.started);
                header::waiting(ui, started, self.full_disk_access)
            }),
            Some(shown) => {
                frame::main_header(ui, |ui| header::header(ui, shown, &mut actions));
                let margin = if shown.opened().is_some() {
                    space::INSET
                } else {
                    space::CHART_INSET
                };
                frame::pane(ui, surface, Margin::same(margin as i8), |ui| {
                    if let Some(entry) = shown.opened() {
                        opened::opened(ui, shown, entry, &mut actions);
                    } else if shown.apps().is_empty() {
                        header::nothing(ui, shown);
                    } else {
                        shelves::shelves(ui, shown, &mut actions);
                    }
                });
            }
        });
        self.queued.extend(actions);
    }

    /// What floats over the window: the review, the dialogs and the toast.
    fn overlays(&mut self, ctx: &egui::Context) {
        let p = theme::palette(ctx);
        let collected = self.collector.ids();
        let home = self.home();
        let mut actions = Vec::new();
        let shown = shown!(self, p, &collected, home.as_deref());
        if let (Some(review), Some(shown)) = (&mut self.review, &shown) {
            let mut events = Vec::new();
            flows::review(
                ctx,
                egui::Id::unique(env!("CARGO_PKG_NAME")),
                &shown.inventory.tree,
                shown,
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
                    "Colors for the whole app, including the map.",
                    theme::choice(ctx),
                    self.full_disk_access,
                    &mut events,
                ),
                Dialog::FullDiskAccess => flows::dialogs::full_disk_access(ctx, &mut events),
            }
            actions.extend(events.into_iter().map(Action::from));
        }
        let id = egui::Id::unique(env!("CARGO_PKG_NAME"));
        if let Some(removing) = &self.removing {
            flows::progress(ctx, id, &removing.message());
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
        let collected = self.collector.ids();
        let home = self.home();
        let Some(shown) = shown!(self, theme::palette(ctx), &collected, home.as_deref()) else {
            return f(None);
        };
        f(Some(flows::Picks {
            tree: &shown.inventory.tree,
            marks: &shown,
            collector: &self.collector,
            open: self.view.opened,
        }));
    }

    fn handle(&mut self, event: flows::Event) {
        self.queued.push(Action::from(event));
    }
}
