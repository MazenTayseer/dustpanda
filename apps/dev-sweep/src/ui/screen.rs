//! Dustpanda Dev's screen: its state, its layout, and what each action does.

use super::welcome::{self, Welcome};
use super::{list, map, places_menu, results};
use crate::report::{Report, Side, Tab};
use crate::rules::{CACHES, Finding, Kind as JunkKind, Rows, Section};
use crate::tools::{self, ToolItem};
use eframe::egui::{self, Align, Layout, Margin, RectAlign, Ui};
use flows::first_page::{Click, Start};
use flows::{Collector, Review};
use kit::format;
use kit::frame::{self, Surface, Tone};
use kit::shortcuts::{Shortcut, pressed};
use kit::theme::space;
use kit::theme::{self, Palette, ThemeChoice};
use kit::widgets::icons::Icon;
use kit::widgets::{self, Nav};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use sweep::scan::{NodeId, Removed, Session, Tree};
use sweep::system::platform;
use sweep::system::removal::Removal;

/// How many recent scans are remembered.
const MAX_RECENT: usize = 6;

/// A place scanned before, for the first page and the Scan menu.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct RecentScan {
    pub path: PathBuf,
    /// How much there was to clear in it.
    pub junk: u64,
    /// When it was scanned, in seconds since 1970.
    pub scanned_at: u64,
}

/// How the projects are ordered.
#[derive(Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum SortBy {
    Size,
    /// Least recently touched first.
    #[default]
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
    /// Turn the AI helper on, scan this place, then ask the question.
    ScanAndAsk(PathBuf, String),
    /// Choose this place on the first page, for its buttons to scan.
    PickPlace(PathBuf),
    /// Turn the AI helper on, and ask the question once the running scan is done.
    AskAfterScan(String),
    /// Don't ask the question that waits for the scan.
    RemoveQuestion,
    ChooseFolder,
    CancelScan,
    Rescan,
    Select(Selected),
    /// Select the scanned folder itself (nothing in it).
    SelectRoot,
    ToggleExpand(NodeId),
    /// Show a project's build folders in the map, or all projects.
    Open(Option<NodeId>),
    /// Show this project in the map, or a build folder or cache selected in its own.
    OpenItem(NodeId),
    Back,
    Forward,
    SetSort(SortBy),
    /// Show the build folders in projects, or the tool caches.
    SetTab(Tab),
    /// Fold or unfold a section of the Tool caches list.
    ToggleSection(Section),
    /// Gather these junk folders (bulk add says how many and how big).
    Add(Vec<NodeId>),
    /// Gather or take back one junk folder, or all of a project's.
    ToggleCleanup(Selected),
    Reveal(NodeId),
    CopyPath(NodeId),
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
    ClearRecent,
    DismissError,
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

/// What the shared parts (`flows`) report, as Dustpanda Dev actions.
impl From<flows::Event> for Action {
    fn from(event: flows::Event) -> Self {
        use flows::Event;
        match event {
            Event::Review(ids) => Action::AskToRemove(ids),
            Event::Select(id) => Action::Select(Selected::Folder(id)),
            Event::Open(id) => Action::OpenItem(id),
            Event::RemoveFromCleanup(id) => Action::RemoveFromCleanup(id),
            Event::Remove(ids, how) => Action::Remove(ids, how),
            // No build folder is ever held back, so nothing asks to be freed.
            Event::Free(id) => Action::Select(Selected::Folder(id)),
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

/// The places the first page and the Scan menu offer.
#[derive(Default)]
pub struct Places {
    pub home: Option<PathBuf>,
    /// `~/Developer`, when it exists.
    pub developer: Option<PathBuf>,
    /// macOS: whether the app has Full Disk Access.
    pub full_disk_access: Option<bool>,
    /// The startup disk's name, for "/" in paths.
    pub disk_name: String,
    loaded: bool,
}

impl Places {
    /// What a scanned place is called: the startup disk by its own name, a folder by the
    /// folder's.
    pub fn name_of(&self, path: &Path) -> String {
        if path == Path::new("/") {
            self.disk_name.clone()
        } else {
            super::file_name(path)
        }
    }

    fn refresh(&mut self) {
        self.home = std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(PathBuf::from);
        let existing = |path: PathBuf| path.is_dir().then_some(path);
        self.developer = self
            .home
            .as_ref()
            .and_then(|h| existing(h.join("Developer")));
        self.full_disk_access = platform::full_disk_access();
        self.disk_name = sweep::system::volumes::list()
            .into_iter()
            .find(|v| v.mount_point == "/")
            .map_or_else(|| "/".to_string(), |v| v.name);
        self.loaded = true;
    }
}

/// The view of a finished scan: how it is shown, and what is selected and open.
#[derive(Default)]
pub struct View {
    /// Which side of the report the list and the map show.
    pub tab: Tab,
    pub sort: SortBy,
    pub selected: Option<Selected>,
    pub expanded: HashSet<NodeId>,
    /// The sections of the Tool caches list that are folded.
    pub folded: HashSet<Section>,
    /// The group (project or tool) whose folders the map shows; all groups when none.
    pub opened: Option<NodeId>,
    /// The group Back left, for Forward.
    pub forward: Option<NodeId>,
}

/// What the screens of a finished scan read each frame.
#[derive(Clone, Copy)]
pub struct Scan<'a> {
    pub tree: &'a Tree,
    /// The scanned folder's name, or the disk's (see `Places::name_of`).
    pub root_name: &'a str,
    pub report: &'a Report,
    pub view: &'a View,
    pub collected: &'a HashSet<NodeId>,
    /// What the AI helper suggests, marked in the list.
    pub suggested: &'a HashSet<NodeId>,
    pub palette: &'static Palette,
    pub now: u64,
    pub scanning: bool,
    /// The folder the tool caches are under, to show their paths with "~".
    pub home: Option<&'a std::path::Path>,
}

impl Scan<'_> {
    /// The side of the report the list and the map show.
    pub fn side(&self) -> &Side {
        self.report.side(self.view.tab)
    }

    /// The color of group `rank` on side `tab`: how long it has been unused.
    pub fn color_in(&self, tab: Tab, rank: usize) -> egui::Color32 {
        match self.report.side(tab).groups[rank].last_touched {
            0 => self.palette.border_strong,
            t => self.palette.age[theme::age_step(self.now.saturating_sub(t))],
        }
    }

    /// The color of group `rank` on the side shown.
    pub fn group_color(&self, rank: usize) -> egui::Color32 {
        self.color_in(self.view.tab, rank)
    }

    /// The rank of the group open in the map.
    pub fn opened_group(&self) -> Option<usize> {
        self.view.opened.and_then(|id| self.side().group_rank(id))
    }

    /// Group `rank`'s name on side `tab`: the tool, or the project folder's name.
    pub fn name_in(&self, tab: Tab, rank: usize) -> String {
        let group = &self.report.side(tab).groups[rank];
        match group.tool {
            Some(tool) => tool.to_string(),
            None if group.id == Tree::ROOT => self.root_name.to_string(),
            None => self.tree.name(group.id),
        }
    }

    /// Group `rank`'s name on the side shown.
    pub fn group_name(&self, rank: usize) -> String {
        self.name_in(self.view.tab, rank)
    }

    /// `path` with the home folder shown as "~" ("~/.gradle").
    pub fn short_path(&self, path: &std::path::Path) -> String {
        match self.home.and_then(|home| path.strip_prefix(home).ok()) {
            Some(rest) if rest.as_os_str().is_empty() => "~".into(),
            Some(rest) => format!("~/{}", rest.display()),
            None => path.display().to_string(),
        }
    }

    /// Where group `rank` is: the project folder, or the folder that holds all of a
    /// tool's caches ("~/.gradle").
    pub fn group_path(&self, rank: usize) -> std::path::PathBuf {
        let side = self.side();
        let group = &side.groups[rank];
        if group.tool.is_none() {
            return self.tree.path(group.id);
        }
        let mut paths = group
            .findings
            .iter()
            .map(|&i| self.tree.path(side.findings[i].id));
        let mut common = paths.next().unwrap_or_default();
        for path in paths {
            while !path.starts_with(&common) && common.pop() {}
        }
        common
    }

    /// How a junk folder comes back, as a sentence. An AI model says how much it would
    /// download again.
    pub fn how_back(&self, finding: &Finding) -> String {
        if finding.download() {
            format!(
                "{} ({}).",
                finding.regenerate(),
                format::bytes(finding.size)
            )
        } else {
            finding.regenerate().to_string()
        }
    }

    /// Junk folder `id`'s name: its path inside its project ("node_modules",
    /// "web/node_modules"), what a tool cache is ("Download cache"), or the item a cache
    /// row stands for ("iOS 17.5 (21F79)", "openai/whisper-large-v3").
    pub fn folder_name(&self, id: NodeId) -> String {
        let Some(tab) = self.report.tab_of(id) else {
            return self.tree.name(id);
        };
        let side = self.report.side(tab);
        if let Some(finding) = side.finding(id).filter(|f| f.cache().is_some()) {
            return self.report.row_name(self.tree, finding);
        }
        let Some(rank) = side.group_rank_of(id) else {
            return self.tree.name(id);
        };
        let project = self.tree.path(side.groups[rank].id);
        let path = self.tree.path(id);
        path.strip_prefix(&project)
            .map_or_else(|_| self.tree.name(id), |p| p.display().to_string())
    }
}

/// How the shared Cleanup bar and review show a build folder: its project's age color,
/// and how it comes back.
impl flows::Marks for Scan<'_> {
    fn color(&self, id: NodeId) -> Option<egui::Color32> {
        let tab = self.report.tab_of(id)?;
        let rank = self.report.side(tab).group_rank_of(id)?;
        Some(self.color_in(tab, rank))
    }

    fn note(&self, id: NodeId) -> Option<String> {
        let tab = self.report.tab_of(id)?;
        let finding = self.report.side(tab).finding(id)?;
        Some(self.how_back(finding))
    }

    /// Only junk folders that aren't kept: never a whole project.
    fn suggest_as(&self, id: NodeId) -> Option<NodeId> {
        self.report
            .tab_of(id)
            .and_then(|tab| self.report.side(tab).finding(id))
            .is_some_and(|finding| !finding.kept)
            .then_some(id)
    }

    /// The build folder, cache or project it is, or is in.
    fn opens(&self, id: NodeId) -> Option<NodeId> {
        let projects = self.report.side(Tab::Projects);
        let has_place =
            |id: &NodeId| self.report.tab_of(*id).is_some() || projects.group_rank(*id).is_some();
        self.tree.ancestors(id).into_iter().rev().find(has_place)
    }

    fn name(&self, id: NodeId) -> Option<String> {
        let tab = self.report.tab_of(id)?;
        let rank = self.report.side(tab).group_rank_of(id)?;
        let group = self.name_in(tab, rank);
        Some(match tab {
            Tab::Projects => format!("{group}/{}", self.folder_name(id)),
            // A row per item: the item ("iOS 17.5 (21F79)", "openai/whisper-large-v3",
            // "Unavailable simulators"), unless it needs its tool ("Docker build cache").
            Tab::Caches
                if self
                    .report
                    .caches
                    .finding(id)
                    .is_some_and(|f| match f.kind {
                        JunkKind::Tool(kind, _) => {
                            let name = self.folder_name(id).to_lowercase();
                            kind.download || name.contains(&kind.tool.to_lowercase())
                        }
                        _ => f.cache().is_some_and(|c| c.rows != Rows::Whole),
                    }) =>
            {
                self.folder_name(id)
            }
            // "Gradle caches", "Xcode DerivedData".
            Tab::Caches => {
                let name = self.folder_name(id);
                let mut chars = name.chars();
                let name = match (chars.next(), chars.next()) {
                    (Some(first), Some(second)) if second.is_lowercase() => {
                        first.to_lowercase().chain(name.chars().skip(1)).collect()
                    }
                    _ => name,
                };
                format!("{group} {name}")
            }
        })
    }

    /// A tool's item is in no one folder: the command that clears it, or where its files are.
    fn place(&self, id: NodeId) -> Option<String> {
        let item = self.tool_item(id)?;
        Some(match &item.how {
            tools::How::Command(args) => results::command_line(args),
            tools::How::Trash(paths) => {
                let folder = paths.first().and_then(|p| {
                    p.ancestors()
                        .find(|a| a.file_name().is_some_and(|n| n == "models"))
                });
                match folder {
                    Some(folder) => format!("Its own files in {}", self.short_path(folder)),
                    None => "Its own files".into(),
                }
            }
            tools::How::Kept => return None,
        })
    }

    fn for_good(&self, id: NodeId) -> Option<String> {
        self.is_command(id)
            .then(|| "This can’t be undone.".to_string())
    }

    fn review_heading(&self, ids: &[NodeId]) -> Option<(String, String)> {
        let owners = self.command_owners(ids);
        if owners.is_empty() {
            return None;
        }
        let title = match ids {
            [id] => format!(
                "Clear “{}”?",
                flows::Marks::name(self, *id).unwrap_or_default()
            ),
            _ => format!("Clear {}?", format::plural(ids.len() as u64, "item")),
        };
        let mut blurb = match owners.as_slice() {
            [one] => format!("{one} clears its items with its own command, which can’t be undone."),
            many => format!(
                "{} clear their items with their own commands, which can’t be undone.",
                many.join(" and ")
            ),
        };
        if ids.iter().any(|&id| !self.is_command(id)) {
            blurb.push_str(" The rest goes to the Trash.");
        }
        Some((title, blurb))
    }

    fn remove_labels(&self, ids: &[NodeId]) -> Option<(String, String)> {
        if !ids.iter().any(|&id| self.is_command(id)) {
            return None;
        }
        let button = if ids.iter().all(|&id| self.is_command(id)) {
            "Clear…"
        } else {
            "Clear & Move to Trash…"
        };
        Some(("Review & Clear…".into(), button.into()))
    }
}

impl Scan<'_> {
    /// What a tool reported for this row, when it is one of the tools' items.
    fn tool_item(&self, id: NodeId) -> Option<&ToolItem> {
        self.report.tool_item(self.report.caches.finding(id)?)
    }

    /// True when the item's tool clears it with its own command.
    fn is_command(&self, id: NodeId) -> bool {
        self.tool_item(id)
            .is_some_and(|i| matches!(i.how, tools::How::Command(_)))
    }

    /// Whose commands clear some of these items ("Docker", "Xcode"), each once.
    fn command_owners(&self, ids: &[NodeId]) -> Vec<&'static str> {
        let mut owners = Vec::new();
        for item in ids.iter().filter_map(|&id| self.tool_item(id)) {
            let owner = tools::owner(item.kind);
            if matches!(item.how, tools::How::Command(_)) && !owners.contains(&owner) {
                owners.push(owner);
            }
        }
        owners
    }
}

/// Dustpanda Dev's screen: the scan, its report, what is shown and picked, and everything
/// drawn from it. The standalone app (`App`) puts it in its own window; the Dustpanda
/// hub puts the same screen in its card.
#[derive(Default)]
pub struct Screen {
    pub(super) session: Session,
    /// The scanned folder's name (see `Places::name_of`).
    root_name: String,
    /// The report of the scan, and the scan version it was made from.
    pub(super) report: Option<(u64, Report)>,
    pub(super) view: View,
    pub(super) places: Places,
    pub(super) recent: Vec<RecentScan>,
    pub(super) collector: Collector,
    /// What the AI helper suggests (marked in the list).
    pub(super) suggested: HashSet<NodeId>,
    review: Option<Review>,
    dialog: Option<Dialog>,
    /// A problem with an action (the scan's own problems are in the session).
    pub(super) error: Option<String>,
    pub(super) toast: Option<flows::Toast>,
    was_focused: bool,
    /// The first page's place and question.
    pub(super) start: Start,
    /// The time when this frame began, in seconds since 1970 (for "3 days ago").
    now: u64,
    /// Where to look for tool caches instead of the home folder (tests use a made-up one).
    pub(super) caches_home: Option<PathBuf>,
    /// What the tools reported for the scan shown.
    tool_items: Vec<ToolItem>,
    /// What they report for the scan running (filled on the scan thread), and the scan
    /// count it will have: it replaces `tool_items` once that scan's result is taken,
    /// never when it is cancelled.
    pending_tools: Arc<Mutex<Vec<ToolItem>>>,
    pending_for: u64,
    /// Asks the tools what they keep; `tools::probe` unless a test says otherwise.
    pub(super) probe: Option<Probe>,
    /// Tools clearing items with their own commands, on another thread.
    pub(super) clearing: Option<Clearing>,
    /// What the person did while this frame was drawn. The window must call
    /// `apply_queued` after drawing, every frame.
    queued: Vec<Action>,
}

/// What the screen remembers between launches (the window keeps the theme).
#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct ScreenSettings {
    pub sort: SortBy,
    pub recent: Vec<RecentScan>,
}

/// An item a tool's command cleared, or tried to: its size, and what went wrong.
type Cleared = (NodeId, u64, Result<(), String>);

/// Items being cleared by their tools' commands.
pub struct Clearing {
    /// Each item, its size and how its command went; sent once all have run.
    done: std::sync::mpsc::Receiver<Vec<Cleared>>,
    /// The scan the items are from: a new scan's tools say again what is left.
    scan: u64,
    /// What was already cleared without a command (Ollama models, to the Trash).
    cleared: u64,
    freed: u64,
}

/// Asks the tools under a home folder what they keep (see `tools::probe`).
pub type Probe = fn(&Path, &AtomicBool) -> Vec<ToolItem>;

/// The finished scan as the views read it (`Scan`), or None while there is none (or a new
/// scan runs). Built from the screen's fields one by one, so the caller may still change
/// the others.
macro_rules! shown {
    ($screen:expr, $palette:expr, $collected:expr, $home:expr) => {{
        let new_scan = $screen.session.status().is_some_and(|s| s.is_new_scan);
        match ($screen.session.tree(), &$screen.report) {
            (Some(tree), Some((_, report))) if !new_scan => Some(Scan {
                tree,
                root_name: &$screen.root_name,
                report,
                view: &$screen.view,
                collected: $collected,
                suggested: &$screen.suggested,
                palette: $palette,
                now: $screen.now,
                scanning: $screen.session.is_scanning(),
                home: $home,
            }),
            _ => None,
        }
    }};
}

impl Screen {
    pub fn new(settings: ScreenSettings) -> Self {
        let mut screen = Screen {
            recent: settings.recent,
            ..Screen::default()
        };
        screen.view.sort = settings.sort;
        screen
    }

    pub fn settings(&self) -> ScreenSettings {
        ScreenSettings {
            sort: self.view.sort,
            recent: self.recent.clone(),
        }
    }

    pub(super) fn apply(&mut self, ctx: &egui::Context, action: Action) {
        match action {
            Action::Scan(path) => {
                self.start_scan(path);
            }
            Action::ScanAndAsk(path, question) => {
                if self.start_scan(path) {
                    self.start.ask_after_scan(ctx, question);
                }
            }
            Action::PickPlace(path) => self.start.picked = Some(path),
            Action::AskAfterScan(question) => self.start.ask_after_scan(ctx, question),
            Action::RemoveQuestion => self.start.waiting = None,
            Action::ChooseFolder => {
                if let Some(path) = rfd::FileDialog::new()
                    .set_title("Choose a folder to look for build folders in")
                    .pick_folder()
                {
                    self.open_folder(path);
                }
            }
            Action::CancelScan => self.session.cancel(),
            Action::Rescan => {
                if let Some(tree) = self.session.tree() {
                    let root = tree.root_path.clone();
                    self.start_scan(root);
                }
            }
            Action::Select(selected) => {
                let Some((_, report)) = &self.report else {
                    return;
                };
                // A folder from the other side (picked in the Cleanup bar) shows its side.
                if let Selected::Folder(id) = selected
                    && let Some(tab) = report.tab_of(id)
                    && tab != self.view.tab
                {
                    self.view.tab = tab;
                    self.view.opened = None;
                    self.view.forward = None;
                }
                self.view.selected = Some(selected);
                // What is picked shows in the list, so its section unfolds.
                let side = report.side(self.view.tab);
                let rank = match selected {
                    Selected::Folder(id) => side.group_rank_of(id),
                    Selected::Project(id) => side.group_rank(id),
                };
                if let Some(section) = rank.and_then(|r| side.groups[r].section) {
                    self.view.folded.remove(&section);
                }
                match selected {
                    // A junk folder shows in its group, in the list and in the map.
                    Selected::Folder(id) => {
                        if let Some(rank) = report.side(self.view.tab).group_rank_of(id) {
                            let project = report.side(self.view.tab).groups[rank].id;
                            self.view.expanded.insert(project);
                            if self.view.opened != Some(project) {
                                self.view.opened = Some(project);
                                self.view.forward = None;
                            }
                        }
                    }
                    // Another project shows among all of them.
                    Selected::Project(id) => {
                        if self.view.opened.is_some_and(|open| open != id) {
                            self.view.forward = self.view.opened.take();
                        }
                    }
                }
            }
            Action::SelectRoot => {
                self.view.selected = None;
                if self.view.opened.is_some() {
                    self.view.forward = self.view.opened.take();
                }
            }
            Action::Open(project) => {
                if let Some(id) = project {
                    self.view.expanded.insert(id);
                    self.view.forward = None;
                } else if self.view.opened.is_some() {
                    self.view.forward = self.view.opened;
                }
                self.view.opened = project;
            }
            Action::OpenItem(id) => {
                let Some((_, report)) = &self.report else {
                    return;
                };
                if report.tab_of(id).is_some() {
                    self.apply(ctx, Action::Select(Selected::Folder(id)));
                } else {
                    self.apply(ctx, Action::SetTab(Tab::Projects));
                    self.apply(ctx, Action::Select(Selected::Project(id)));
                    self.apply(ctx, Action::Open(Some(id)));
                }
            }
            Action::Back => {
                if self.view.opened.is_some() {
                    self.view.forward = self.view.opened.take();
                }
            }
            Action::Forward => {
                if let Some(id) = self.view.forward.take() {
                    self.view.opened = Some(id);
                    self.view.expanded.insert(id);
                }
            }
            Action::ToggleExpand(id) => {
                if !self.view.expanded.remove(&id) {
                    self.view.expanded.insert(id);
                }
            }
            Action::SetSort(sort) => self.view.sort = sort,
            Action::SetTab(tab) => {
                if self.view.tab != tab {
                    self.view.tab = tab;
                    self.view.selected = None;
                    self.view.opened = None;
                    self.view.forward = None;
                }
            }
            Action::ToggleSection(section) => {
                if !self.view.folded.remove(&section) {
                    self.view.folded.insert(section);
                }
            }
            Action::Add(ids) => self.add(&ids),
            Action::ToggleCleanup(selected) => self.toggle(selected),
            Action::Reveal(id) => {
                if let Some(tree) = self.session.tree()
                    && let Err(err) = platform::reveal_in_file_manager(&tree.path(id))
                {
                    self.error = Some(flows::cannot_show(&tree.path(id), &err));
                }
            }
            Action::CopyPath(id) => {
                if let Some(tree) = self.session.tree() {
                    ctx.copy_text(tree.path(id).display().to_string());
                    self.show_done("Path copied");
                }
            }
            Action::AskToRemove(ids) => {
                self.review = self
                    .session
                    .tree()
                    .map(|tree| Review::new(tree, &ids, false));
            }
            Action::RemoveFromCleanup(id) => self.collector.remove(&[id]),
            Action::AddToCleanup(ids) => {
                self.suggested.retain(|id| !ids.contains(id));
                self.add(&ids);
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
            Action::ClearRecent => self.recent.clear(),
            Action::DismissError => {
                self.error = None;
                self.session.clear_error();
            }
        }
    }

    /// How many folders are in Cleanup.
    #[cfg(test)]
    pub(super) fn cleanup_len(&self) -> usize {
        self.collector.items().len()
    }

    /// Looks for tool caches under `home` instead of the home folder, asking the tools
    /// with `probe` (a window's tests use a made-up home and made-up tools).
    pub fn look_for_tools_in(&mut self, home: PathBuf, probe: Probe) {
        self.caches_home = Some(home);
        self.probe = Some(probe);
    }

    /// The folder the tool caches are under: the home folder.
    fn caches_home(&self) -> Option<PathBuf> {
        self.caches_home
            .clone()
            .or_else(|| self.places.home.clone())
    }

    /// A folder that was chosen or dropped: picked on the first page, whose button scans
    /// it (with the question, if there is one), and scanned at once anywhere else.
    pub fn open_folder(&mut self, path: PathBuf) {
        let on_first_page = self.session.tree().is_none() && !self.session.is_scanning();
        if on_first_page && path.is_dir() {
            self.start.picked = Some(path);
        } else {
            self.start_scan(path);
        }
    }

    /// Scans `path`, and the tool caches in the home folder along with it. False when it
    /// was refused, which the toast explains.
    pub fn start_scan(&mut self, path: PathBuf) -> bool {
        self.error = None;
        self.session.clear_error();
        if !self.places.loaded {
            self.places.refresh();
        }
        let caches = self
            .caches_home()
            .map(|home| CACHES.iter().map(|c| home.join(c.path)).collect())
            .unwrap_or_default();
        // The tools are asked once the folders are scanned, on the scan thread; what they
        // report is attached to the scan and kept here for the report.
        let items = Arc::new(Mutex::new(Vec::new()));
        let found_items = items.clone();
        let scan = self.session.scan_count() + 1;
        let probe = self.probe.unwrap_or(tools::probe);
        let home = self.caches_home();
        let result = self
            .session
            .start_scan_with_probe(path, caches, move |cancel| {
                let found = home.map(|home| probe(&home, cancel)).unwrap_or_default();
                let entries = found.iter().map(|i| (i.key.clone(), i.entry())).collect();
                *items.lock().unwrap_or_else(|e| e.into_inner()) = found;
                entries
            });
        match result {
            Ok(()) => {
                self.pending_tools = found_items;
                self.pending_for = scan;
                true
            }
            // Refused, as while another scan runs: that one keeps what its tools report.
            Err(message) => {
                self.show_note(message);
                false
            }
        }
    }

    /// Remembers a finished scan for the first page and the Scan menu.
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
        // The cleanup bar shows what comes in, so only nothing new needs saying.
        let before = self.collector.items().len();
        // What is kept is never gathered.
        for &id in ids.iter().filter(|&&id| !report.caches.is_kept(id)) {
            self.collector.add(tree, id);
        }
        if self.collector.items().len() == before {
            self.show_note("Already in Cleanup");
        }
    }

    /// Gathers a junk folder or a project's junk, or takes it back when it is all gathered.
    fn toggle(&mut self, selected: Selected) {
        let Some((_, report)) = &self.report else {
            return;
        };
        let ids: Vec<NodeId> = match selected {
            Selected::Folder(id) => vec![id],
            // A project's build folders, or a tool's caches.
            Selected::Project(id) => [&report.projects, &report.caches]
                .into_iter()
                .find_map(|side| side.group_rank(id).map(|r| side.ids_of(r)))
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
        // The tools' own items: cleared by their commands, or their own files trashed.
        let tool_items: Vec<(NodeId, ToolItem)> = match &self.report {
            Some((_, report)) => ids
                .iter()
                .filter_map(|&id| {
                    let item = report.tool_item(report.caches.finding(id)?)?;
                    Some((id, item.clone()))
                })
                .collect(),
            None => Vec::new(),
        };
        let ids: Vec<NodeId> = ids
            .iter()
            .copied()
            .filter(|id| !tool_items.iter().any(|(other, _)| other == id))
            .collect();
        let mut failures = Vec::new();
        // The folders go on another thread; `finish_removal` takes what was done.
        if !ids.is_empty()
            && let Err(message) = self.session.start_removal(&ids, how)
        {
            failures.push(message);
        }
        failures.extend(self.clear_tool_items(tool_items, how));
        if !failures.is_empty() {
            self.error = Some(failures.join("\n"));
        }
    }

    /// Takes what a finished removal did: only what is gone from the disk counts.
    fn finish_removal(&mut self, removed: Removed) {
        // Never delete for good without asking: offer it in its own question.
        if let (Some(reason), Some(tree)) = (removed.trash_error, self.session.tree()) {
            self.review = Some(Review::after_trash_failed(
                tree,
                &removed.untrashable,
                reason,
            ));
        }
        if let Some(tree) = self.session.tree() {
            self.collector.prune(tree);
        }
        if !removed.gone.is_empty() {
            let items = format::plural(removed.gone.len() as u64, "item");
            let freed = format::bytes(removed.freed);
            self.show_done(match removed.how {
                Removal::Trash => format!("Moved {items} to the Trash · {freed}"),
                Removal::Delete => format!("Deleted {items} · {freed} freed"),
            });
        }
        if !removed.failures.is_empty() {
            let failures = removed.failures.join("\n");
            self.error = Some(match self.error.take() {
                Some(earlier) => format!("{earlier}\n{failures}"),
                None => failures,
            });
        }
    }

    /// Clears the tools' items: an Ollama model's own files go as `how` says, at once;
    /// the rest by their tools' commands, on another thread (see `finish_clearing`).
    fn clear_tool_items(&mut self, items: Vec<(NodeId, ToolItem)>, how: Removal) -> Vec<String> {
        let (mut cleared, mut freed, mut failures) = (0, 0, Vec::new());
        let mut commands = Vec::new();
        for (id, item) in items {
            match &item.how {
                tools::How::Command(_) => commands.push((id, item)),
                tools::How::Trash(paths) => match self.remove_files(paths, how) {
                    Ok(()) => {
                        self.session.forget(id);
                        cleared += 1;
                        freed += item.size;
                    }
                    Err(err) => failures.push(format!("{}: {err}", item.name)),
                },
                tools::How::Kept => {}
            }
        }
        if commands.is_empty() {
            if cleared > 0 {
                self.show_cleared(cleared, freed);
            }
            return failures;
        }
        // One clearing at a time: a second would hide what the first one did.
        if self.clearing.is_some() {
            if cleared > 0 {
                self.show_cleared(cleared, freed);
            }
            failures.push("Still clearing the last items. Try again once that is done.".into());
            return failures;
        }
        let (send, done) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let results = commands
                .into_iter()
                .map(|(id, item)| (id, item.size, tools::clear(&item.how)))
                .collect();
            let _ = send.send(results);
        });
        self.clearing = Some(Clearing {
            done,
            scan: self.session.scan_count(),
            cleared,
            freed,
        });
        failures
    }

    /// Removes files of the scan by their paths (an Ollama model's manifest and blobs).
    fn remove_files(&mut self, paths: &[PathBuf], how: Removal) -> Result<(), String> {
        for path in paths {
            let Some(id) = self.session.tree().and_then(|tree| tree.find(path)) else {
                return Err(format!(
                    "{} isn’t in this scan. Scan again, then try once more.",
                    path.display()
                ));
            };
            self.session.remove(id, how).map_err(|e| e.message)?;
        }
        Ok(())
    }

    /// Takes what the tools' commands did, once they have all run.
    fn finish_clearing(&mut self, ctx: &egui::Context) {
        let Some(clearing) = &self.clearing else {
            return;
        };
        let results = match clearing.done.try_recv() {
            Ok(results) => results,
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(100));
                return;
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => Vec::new(),
        };
        let clearing = self.clearing.take().expect("checked above");
        let same_scan = self.session.scan_count() == clearing.scan;
        let (mut cleared, mut freed) = (clearing.cleared, clearing.freed);
        let mut failures = Vec::new();
        for (id, size, result) in results {
            match result {
                Ok(()) => {
                    // A new scan asked the tools again: its rows are already right.
                    if same_scan {
                        self.session.forget(id);
                    }
                    cleared += 1;
                    freed += size;
                }
                Err(err) => failures.push(err),
            }
        }
        if cleared > 0 {
            self.show_cleared(cleared, freed);
        }
        if !failures.is_empty() {
            self.error = Some(failures.join("\n"));
        }
    }

    fn show_cleared(&mut self, cleared: u64, freed: u64) {
        self.show_done(format!(
            "Cleared {} · {} freed",
            format::plural(cleared, "item"),
            format::bytes(freed)
        ));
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

/// The bar above the results: back and forward, where the map is, rescan, scan (with a
/// menu of other places) and settings.
fn toolbar(
    ui: &mut Ui,
    scan: &Scan,
    places: &Places,
    recent: &[RecentScan],
    helper: &mut dyn FnMut(&mut Ui),
    actions: &mut Vec<Action>,
) {
    ui.spacing_mut().item_spacing.x = 2.0;
    match widgets::nav_buttons(ui, scan.view.opened.is_some(), scan.view.forward.is_some()) {
        Some(Nav::Back) => actions.push(Action::Back),
        Some(Nav::Forward) => actions.push(Action::Forward),
        None => {}
    }
    // The folders above the scan, the scanned folder (back to all projects), and the
    // open project.
    let root = &scan.tree.root_path;
    let mut parts = root
        .parent()
        .map(|parent| widgets::path_parts(parent, &places.disk_name))
        .unwrap_or_default();
    let root_index = parts.len();
    parts.push((scan.root_name.to_string(), true));
    if let Some(rank) = scan.opened_group() {
        parts.push((scan.group_name(rank), false));
    }
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.add_space(space::INSET - space::ICON_BUTTON_SLACK);
        ui.spacing_mut().item_spacing.x = 10.0;
        settings_button(ui, actions);
        helper(ui);
        let (scan_button, more) =
            widgets::split_button(ui, "Scan Folder…", "Scan another place", !scan.scanning);
        if scan_button.clicked() {
            actions.push(Action::ChooseFolder);
        }
        widgets::menu::dropdown(&more, RectAlign::BOTTOM_END, 280.0, |ui| {
            places_menu::show(ui, places, recent, Some(root), actions)
        });
        if widgets::icon_button(
            ui,
            Icon::Rescan,
            "Scan this folder again",
            false,
            !scan.scanning,
        )
        .clicked()
        {
            actions.push(Action::Rescan);
        }
        ui.add_space(12.0);
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            if widgets::breadcrumbs(ui, &parts) == Some(root_index) {
                actions.push(Action::Open(None));
            }
        });
    });
}

/// The gear at the right end of the bar. ⌘, opens the same settings.
fn settings_button(ui: &mut Ui, actions: &mut Vec<Action>) {
    if widgets::settings_button(ui).clicked() {
        actions.push(Action::ShowSettings);
    }
}

/// A problem, across the top of the work area, with a way to dismiss it.
fn error_strip(ui: &mut Ui, surface: Surface, message: &str, actions: &mut Vec<Action>) {
    let margin = surface.banner_margin();
    if frame::banner(ui, Tone::Caution, message, &["Dismiss"], margin).is_some() {
        actions.push(Action::DismissError);
    }
}

/// The time now, in seconds since 1970.
pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// How a window drives the screen (the standalone app's, or the Dustpanda hub's).
impl flows::Screen for Screen {
    /// Things to do every frame before drawing, shown or not: pick up scan results,
    /// refresh places, finish the tools' commands. Every screen a window holds is polled.
    fn poll(&mut self, ctx: &egui::Context) {
        debug_assert!(
            self.queued.is_empty(),
            "the last frame's actions were not carried out (call `apply_queued`)"
        );
        self.now = now_secs();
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
            self.view.opened = None;
            self.view.forward = None;
            self.collector.clear();
            self.review = None;
        }
        if let Some(removed) = self.session.poll_removal() {
            self.finish_removal(removed);
        }
        if self.session.is_scanning() || self.session.is_removing() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        self.finish_clearing(ctx);
        // The report follows the scan: rebuilt after a scan and after removing.
        let version = self.session.version();
        if let Some(tree) = self.session.tree()
            && self.report.as_ref().is_none_or(|(v, _)| *v != version)
        {
            if self.session.scan_count() == self.pending_for {
                self.tool_items = std::mem::take(
                    &mut *self.pending_tools.lock().unwrap_or_else(|e| e.into_inner()),
                );
                self.pending_for = 0;
            }
            let report = Report::new(tree, self.caches_home().as_deref(), &self.tool_items);
            let root = tree.root_path.clone();
            self.root_name = self.places.name_of(&root);
            self.collector.prune(tree);
            if let Some(Selected::Folder(id) | Selected::Project(id)) = self.view.selected
                && !tree.contains(id)
            {
                self.view.selected = None;
            }
            if self.view.opened.is_some_and(|id| {
                !tree.contains(id) || report.side(self.view.tab).group_rank(id).is_none()
            }) {
                self.view.opened = None;
            }
            self.view.forward = None;
            // The tool caches count where they are: in Home, not in a projects folder.
            let caches = self.caches_home().filter(|home| home.starts_with(&root));
            let caches = caches.map_or(0, |_| report.caches.total);
            self.remember(root, report.projects.total + caches);
            self.report = Some((version, report));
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
            if pressed(ctx, Shortcut::Rescan) {
                self.queued.push(Action::Rescan);
            }
        }
        if pressed(ctx, Shortcut::Back) {
            self.queued.push(Action::Back);
        }
        if pressed(ctx, Shortcut::Forward) {
            self.queued.push(Action::Forward);
        }
    }

    /// The bar's contents, right of the window buttons: where you are, the tabs and the
    /// scan menu (just Settings before there are results).
    fn toolbar(&mut self, ui: &mut Ui, helper: &mut dyn FnMut(&mut Ui)) {
        let p = theme::palette(ui.ctx());
        let collected = self.collector.ids();
        let home = self.caches_home();
        let mut actions = Vec::new();
        let shown = shown!(self, p, &collected, home.as_deref());
        if let Some(scan) = &shown {
            toolbar(ui, scan, &self.places, &self.recent, helper, &mut actions);
        } else {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(space::INSET - space::ICON_BUTTON_SLACK);
                settings_button(ui, &mut actions);
            });
        }
        self.queued.extend(actions);
    }

    /// Whether there are results to gather from, so the cleanup bar is shown.
    fn has_results(&self) -> bool {
        let new_scan = self.session.status().is_some_and(|s| s.is_new_scan);
        self.session.tree().is_some() && self.report.is_some() && !new_scan
    }

    fn takes_questions(&self) -> bool {
        !self.has_results()
    }

    fn busy(&self) -> bool {
        self.session.is_scanning() || self.session.is_removing() || self.clearing.is_some()
    }

    /// The cleanup bar's contents: the gathered folders and the button that reviews them.
    /// Draws nothing while there are no results (the window checks `has_results` first;
    /// this guards against a window that doesn't).
    fn cleanup_bar(&mut self, ui: &mut Ui) {
        let p = theme::palette(ui.ctx());
        let collected = self.collector.ids();
        let home = self.caches_home();
        let mut events = Vec::new();
        let busy = self.busy();
        if let Some(scan) = shown!(self, p, &collected, home.as_deref()) {
            flows::bar(
                ui,
                match self.view.tab {
                    Tab::Projects => {
                        "Tick the build folders you can do without, then clear them together."
                    }
                    Tab::Caches => "Tick the caches you can do without, then clear them together.",
                },
                "item",
                scan.tree,
                &scan,
                &self.collector,
                busy,
                &mut events,
            );
        }
        self.queued.extend(events.into_iter().map(Action::from));
    }

    /// The screen's content: the error strip, the folder panel on the left and the map,
    /// or on their own the first page, which also shows a new scan's progress. `surface` says whether
    /// its parts are rounded panels (the standalone window) or panes in one card (the hub).
    fn body(&mut self, ui: &mut Ui, surface: Surface) {
        let p = theme::palette(ui.ctx());
        let collected = self.collector.ids();
        let home = self.caches_home();
        let new_scan = self.session.status().filter(|s| s.is_new_scan);
        let now = self.now;
        let mut actions = Vec::new();
        let shown = shown!(self, p, &collected, home.as_deref());
        if let Some(message) = self.error.as_deref().or(self.session.error()) {
            error_strip(ui, surface, message, &mut actions);
        }
        // Nothing found yet, so nothing to list on the left.
        let (Some(scan), Some(summary), None) = (&shown, self.session.summary(), &new_scan) else {
            frame::whole_panel(ui, surface, |ui| {
                let page = Welcome {
                    places: &self.places,
                    recent: &self.recent,
                    now,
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
        self.start.ask_waiting(ui.ctx(), super::AI_HELPER.0);
        // The folder panel on the left: the projects.
        frame::side_panel(ui, surface, "dev-folders", 290.0, 480.0, |ui| {
            frame::details_strip(ui, "dev-selection", |ui| {
                results::selection_bar(ui, scan, &mut actions)
            });
            list::list(ui, scan, &mut actions);
        });
        frame::main_panel(ui, surface, |ui| {
            frame::main_header(ui, |ui| {
                results::header(
                    ui,
                    scan,
                    summary,
                    self.session.last_duration(),
                    self.places.full_disk_access,
                    &mut actions,
                );
            });
            if scan.side().findings.is_empty() {
                frame::pane(ui, surface, Margin::same(16), |ui| {
                    results::nothing(ui, scan, &mut actions)
                });
            } else {
                map::map(ui, scan, &mut actions);
            }
        });
        self.queued.extend(actions);
    }

    /// What floats over the window: the review, the dialogs and the toast.
    fn overlays(&mut self, ctx: &egui::Context) {
        let p = theme::palette(ctx);
        let collected = self.collector.ids();
        let home = self.caches_home();
        let mut actions = Vec::new();
        let shown = shown!(self, p, &collected, home.as_deref());
        if let (Some(review), Some(scan)) = (&mut self.review, &shown) {
            let mut events = Vec::new();
            flows::review(
                ctx,
                egui::Id::unique(env!("CARGO_PKG_NAME")),
                scan.tree,
                scan,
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
                    self.places.full_disk_access,
                    &mut events,
                ),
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
        let collected = self.collector.ids();
        let home = self.caches_home();
        let Some(scan) = shown!(self, theme::palette(ctx), &collected, home.as_deref()) else {
            return f(None);
        };
        f(Some(flows::Picks {
            tree: scan.tree,
            marks: &scan,
            collector: &self.collector,
            open: self.view.opened,
        }));
    }

    fn handle(&mut self, event: flows::Event) {
        self.queued.push(Action::from(event));
    }
}
