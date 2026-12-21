//! The AI helper: a panel on the right of the window. It answers questions about what
//! the scan found and suggests what to clear, running on the person's own Claude Code
//! (`ai`). Its suggestions only reach Cleanup when the person adds them.
//!
//! The panel goes through these stages:
//! - **Off:** "Ask about this scan", until the person turns it on (remembered).
//! - **Checking:** looking for `claude` and whether it is signed in.
//! - **Missing, signed out, or failed:** a short line and Check Again.
//! - **Ready:** the chat.

mod chat;
mod panel;
mod scan;
mod suggest;

use ai::detect::Check;
pub use ai::detect::{Finder, Status};
use ai::mcp;
use ai::session::Options;
use ai::snapshot::Workspace;
use chat::{Chat, Entry};
use egui::{Context, Ui};
use kit::frame::Surface;
use scan::Fingerprint;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use suggest::Suggestion;

use crate::{Event, Picks};

/// What the helper remembers between launches.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct HelperSettings {
    /// The person turned it on (it is off until they do).
    pub turned_on: bool,
    /// The panel was open.
    pub open: bool,
}

/// What Claude Code is told about its part, after its own instructions.
const RULES: &str = "You are the AI helper inside Tidybara, a Mac app that shows what takes \
up disk space and helps people clear it. You help the person decide what to keep and \
what to clear. Answer in plain text without Markdown: short paragraphs, no headings, no \
bold, no tables. Be brief and concrete. Look at the scan with the tidybara tools before \
answering, and never guess sizes or paths. When you suggest what to clear, call \
propose_cleanup with the items and a short reason for each: the person sees them as a \
list and decides what to add to Cleanup. You cannot move, delete or open files, and you \
must never claim to have done so.";

/// Gives each helper in this process its own folder.
static RUNS: AtomicUsize = AtomicUsize::new(0);

/// Where the helper stands with Claude Code.
pub(crate) enum Stage {
    /// Not looked for yet.
    Unchecked,
    Checking(Check),
    Found(Status),
}

/// The helper: whether it is on and open, Claude Code's status, and the chat.
pub struct Helper {
    settings: HelperSettings,
    finder: Finder,
    stage: Stage,
    chat: Chat,
    /// The model Claude Code uses; its default when None.
    model: Option<String>,
    /// The app's name and what its scan covers, for the snapshot.
    app: &'static str,
    scope: &'static str,
    /// The folder with the snapshot, made once Claude Code is ready.
    workspace: Option<Workspace>,
    /// The scan the snapshot was taken of.
    written: Option<Fingerprint>,
    /// The suggested items the screen was last told to mark.
    marked: Vec<sweep::scan::NodeId>,
}

impl Default for Helper {
    fn default() -> Self {
        Helper::new(HelperSettings::default())
    }
}

impl Helper {
    pub fn new(settings: HelperSettings) -> Self {
        Helper {
            settings,
            finder: Finder::default(),
            stage: Stage::Unchecked,
            chat: Chat::default(),
            model: None,
            app: "Tidybara",
            scope: "the scan",
            workspace: None,
            written: None,
            marked: Vec::new(),
        }
    }

    /// Names the app and what its scan covers ("the folder the person scanned"), for
    /// Claude Code.
    pub fn for_app(mut self, app: &'static str, scope: &'static str) -> Self {
        self.set_app(app, scope);
        self
    }

    /// Talks about another app's scan from now on (the hub, when the section changes):
    /// starts a new chat, as Claude Code was told about the other one.
    pub fn set_app(&mut self, app: &'static str, scope: &'static str) {
        if (self.app, self.scope) != (app, scope) {
            self.app = app;
            self.scope = scope;
            self.start_over();
        }
    }

    /// Forgets the conversation and its suggestions, and stops Claude Code. The screen
    /// that was shown its suggestions should be told `Event::Suggest` with none.
    pub fn start_over(&mut self) {
        self.chat.clear();
        self.marked.clear();
        self.written = None;
    }

    /// Whether the conversation has anything in it.
    pub fn has_chat(&self) -> bool {
        !self.chat.entries.is_empty()
    }

    /// Where it looks for `claude` (tests point it at a folder with a fake one).
    pub fn with_finder(mut self, finder: Finder) -> Self {
        self.finder = finder;
        self
    }

    pub fn settings(&self) -> HelperSettings {
        self.settings
    }

    pub fn is_open(&self) -> bool {
        self.settings.open
    }

    pub fn set_open(&mut self, open: bool) {
        self.settings.open = open;
    }

    /// Claude Code's status, once it has been checked.
    pub fn status(&self) -> Option<&Status> {
        match &self.stage {
            Stage::Found(status) => Some(status),
            _ => None,
        }
    }

    /// Turns the helper on and looks for Claude Code.
    pub fn turn_on(&mut self) {
        self.settings.turned_on = true;
        self.check_again();
    }

    /// Looks for Claude Code again (after the person installed it or signed in).
    pub fn check_again(&mut self) {
        self.stage = Stage::Checking(Check::start(self.finder.clone()));
    }

    /// Types `text` and sends it, as the person would (tests).
    pub fn ask(&mut self, text: &str) {
        self.chat.input = text.to_owned();
        self.send();
    }

    /// Whether an answer is being written.
    pub fn is_waiting(&self) -> bool {
        self.chat.waiting
    }

    /// Picks up a finished check and what Claude Code said. Called every frame while
    /// the panel is open.
    fn poll(&mut self, ctx: &Context) {
        if self.settings.turned_on && matches!(self.stage, Stage::Unchecked) {
            self.check_again();
        }
        if let Stage::Checking(check) = &self.stage {
            match check.poll() {
                Some(status) => self.stage = Stage::Found(status),
                None => ctx.request_repaint_after(Duration::from_millis(100)),
            }
        }
        if self.chat.waiting {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
    }

    /// The top bar's button that opens and closes the panel.
    pub fn button(&mut self, ui: &mut Ui) {
        if panel::toggle_button(ui, self.settings.open).clicked() {
            self.settings.open = !self.settings.open;
        }
    }

    /// The panel on the right of the window, drawn before the screen's content while it
    /// is open. `picks` is what the screen shows (None before a scan). Returns what the
    /// person did that the screen carries out.
    pub fn panel(&mut self, ui: &mut Ui, picks: Option<Picks<'_>>, surface: Surface) -> Vec<Event> {
        let mut events = Vec::new();
        if !self.settings.open {
            return events;
        }
        self.poll(ui.ctx());
        if let Some(picks) = &picks {
            self.refresh(picks);
        }
        for (name, input) in self.chat.poll() {
            if let Some(line) = looked_at(&name, &input) {
                self.chat.entries.push(Entry::Looked(line));
            } else if mcp::tool_of(&name) == Some(mcp::PROPOSE)
                && let Some(picks) = &picks
                && let Some(card) = Suggestion::from_call(&input, picks)
            {
                self.chat.entries.push(Entry::Suggestion(card));
            }
        }
        let mut did = Vec::new();
        let view = self.view();
        panel::show(ui, surface, &view, &mut self.chat, &mut did);
        for action in did {
            self.act(ui.ctx(), action, &mut events);
        }
        let marked = self.suggested();
        if marked != self.marked {
            self.marked = marked.clone();
            events.push(Event::Suggest(marked));
        }
        events
    }

    /// The items on suggestion cards not added yet, for the screen to mark.
    fn suggested(&self) -> Vec<sweep::scan::NodeId> {
        self.chat
            .entries
            .iter()
            .filter_map(|entry| match entry {
                Entry::Suggestion(card) if !card.added => Some(card),
                _ => None,
            })
            .flat_map(|card| card.items.iter().map(|item| item.id))
            .collect()
    }

    /// The suggestion card at `entry`.
    fn card(&mut self, entry: usize) -> Option<&mut Suggestion> {
        match self.chat.entries.get_mut(entry) {
            Some(Entry::Suggestion(card)) => Some(card),
            _ => None,
        }
    }

    fn view(&self) -> panel::View {
        if !self.settings.turned_on {
            return panel::View::Off;
        }
        match &self.stage {
            Stage::Unchecked | Stage::Checking(_) => panel::View::Checking,
            Stage::Found(Status::Missing) => panel::View::Missing,
            Stage::Found(Status::SignedOut(_)) => panel::View::SignedOut,
            Stage::Found(Status::Failed(_, why)) => panel::View::Failed(why.clone()),
            Stage::Found(Status::Ready(_)) => panel::View::Ready,
        }
    }

    fn claude(&self) -> Option<PathBuf> {
        match &self.stage {
            Stage::Found(Status::Ready(path)) => Some(path.clone()),
            _ => None,
        }
    }

    /// Rewrites the snapshot when what the screen shows has changed, once Claude Code
    /// is ready.
    fn refresh(&mut self, picks: &Picks<'_>) {
        if self.claude().is_none() {
            return;
        }
        let fingerprint = Fingerprint::of(picks);
        if self.written.as_ref() == Some(&fingerprint) {
            return;
        }
        for entry in &mut self.chat.entries {
            if let Entry::Suggestion(card) = entry {
                card.relink(picks.tree);
            }
        }
        if !self.make_workspace() {
            return;
        }
        let Some(workspace) = &self.workspace else {
            return;
        };
        let snapshot = scan::snapshot(self.app, self.scope, picks, scan::MAX);
        match snapshot.write(&workspace.snapshot()) {
            Ok(()) => self.written = Some(fingerprint),
            Err(err) => eprintln!("AI helper: the snapshot wasn't written: {err}"),
        }
    }

    /// Makes the helper's folder if it isn't there yet; false when it can't be made.
    fn make_workspace(&mut self) -> bool {
        if self.workspace.is_some() {
            return true;
        }
        let run = RUNS.fetch_add(1, Ordering::Relaxed);
        if run == 0 {
            ai::snapshot::remove_stale(&std::env::temp_dir());
        }
        let dir = std::env::temp_dir().join(format!(
            "{}{}-{run}",
            ai::snapshot::PREFIX,
            std::process::id()
        ));
        match Workspace::create(dir) {
            Ok(workspace) => {
                self.workspace = Some(workspace);
                true
            }
            Err(err) => {
                eprintln!("AI helper: no folder for the snapshot: {err}");
                false
            }
        }
    }

    fn send(&mut self) {
        let Some(claude) = self.claude() else { return };
        // Claude Code always runs in the helper's own empty folder, never elsewhere.
        if !self.make_workspace() {
            self.chat
                .notice("Claude Code didn't start: no folder for it to run in.");
            return;
        }
        let model = self.model.clone();
        let mcp_config = self.workspace.as_ref().and_then(|workspace| {
            let program = std::env::current_exe().ok()?;
            workspace.mcp_config(&program, &[mcp::FLAG]).ok()
        });
        let Some(cwd) = self.workspace.as_ref().map(Workspace::cwd) else {
            return;
        };
        let allowed_tools = match mcp_config {
            Some(_) => mcp::TOOLS.iter().map(|tool| mcp::full_name(tool)).collect(),
            None => Vec::new(),
        };
        let system_prompt = format!(
            "{RULES} You are in {}, looking at {}.",
            self.app, self.scope
        );
        self.chat.send(|| Options {
            claude,
            cwd,
            mcp_config,
            allowed_tools,
            system_prompt,
            model,
        });
    }

    fn act(&mut self, ctx: &Context, action: panel::Did, events: &mut Vec<Event>) {
        match action {
            panel::Did::TurnOn => self.turn_on(),
            panel::Did::NotNow | panel::Did::Close => self.settings.open = false,
            panel::Did::CheckAgain => self.check_again(),
            panel::Did::CopySignIn => ctx.copy_text(ai::detect::CLAUDE.to_string()),
            panel::Did::GetClaudeCode => {
                ctx.open_url(egui::OpenUrl::new_tab("https://code.claude.com"));
            }
            panel::Did::Send => self.send(),
            panel::Did::NewChat => self.chat.clear(),
            panel::Did::Tick(entry, item) => {
                if let Some(item) = self.card(entry).and_then(|card| card.items.get_mut(item)) {
                    item.ticked = !item.ticked;
                }
            }
            panel::Did::AddToCleanup(entry) => {
                if let Some(card) = self.card(entry) {
                    let ids: Vec<_> = card
                        .items
                        .iter()
                        .filter(|item| item.ticked)
                        .map(|item| item.id)
                        .collect();
                    if !ids.is_empty() {
                        card.added = true;
                        events.push(Event::AddToCleanup(ids));
                    }
                }
            }
        }
    }
}

/// How the apps mark an item the helper suggests: a dashed line around `points` (a
/// closed outline), in the accent color, so it reads apart from Cleanup's solid one.
pub fn paint_suggested(painter: &egui::Painter, points: &[egui::Pos2], p: &kit::theme::Palette) {
    let Some(&first) = points.first() else { return };
    let mut closed = points.to_vec();
    closed.push(first);
    painter.extend(egui::Shape::dashed_line(
        &closed,
        egui::Stroke::new(2.0, p.accent),
        6.0,
        4.0,
    ));
}

/// How the apps mark a row the helper suggests: its sparkle, in the accent color,
/// centered at `at`. Returns the space it took.
pub fn paint_suggested_mark(
    painter: &egui::Painter,
    at: egui::Pos2,
    p: &kit::theme::Palette,
) -> egui::Rect {
    let rect = egui::Rect::from_center_size(at, egui::Vec2::splat(14.0));
    kit::widgets::icons::paint(painter, rect, kit::widgets::icons::Icon::Sparkle, p.accent);
    rect
}

/// The corners of `rect`, for `paint_suggested`.
pub fn rect_points(rect: egui::Rect) -> [egui::Pos2; 4] {
    [
        rect.left_top(),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
    ]
}

/// The line the chat shows when Claude Code used a tool to look at the scan.
fn looked_at(name: &str, input: &serde_json::Value) -> Option<String> {
    let last = |path: &str| {
        std::path::Path::new(path)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_owned())
    };
    Some(match mcp::tool_of(name)? {
        "overview" => "Looked at the scan".to_owned(),
        "biggest" => match input["under"].as_str() {
            Some(under) => format!("Looked at the biggest items in {}", last(under)),
            None => "Looked at the biggest items".to_owned(),
        },
        "item" => format!(
            "Looked at {}",
            last(input["path"].as_str().unwrap_or("an item"))
        ),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn says_what_it_looked_at() {
        assert_eq!(
            looked_at("mcp__tidybara__overview", &json!({})).as_deref(),
            Some("Looked at the scan")
        );
        assert_eq!(
            looked_at("mcp__tidybara__biggest", &json!({"under": "/x/Movies/"})).as_deref(),
            Some("Looked at the biggest items in Movies")
        );
        assert_eq!(
            looked_at("mcp__tidybara__item", &json!({"path": "/x/a.zip"})).as_deref(),
            Some("Looked at a.zip")
        );
        assert_eq!(looked_at("mcp__tidybara__propose_cleanup", &json!({})), None);
        assert_eq!(looked_at("Bash", &json!({})), None);
    }
}
