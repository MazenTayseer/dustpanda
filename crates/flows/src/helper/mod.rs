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

use ai::detect::Check;
pub use ai::detect::{Finder, Status};
use ai::session::Options;
use chat::Chat;
use egui::{Context, Ui};
use kit::frame::Surface;
use std::path::PathBuf;
use std::time::Duration;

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
bold, no tables. Be brief and concrete. You cannot move, delete or open files, and you \
must never claim to have done so.";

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
        }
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
        let _tools = self.chat.poll();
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
        let _ = picks;
        let mut did = Vec::new();
        let view = self.view();
        panel::show(ui, surface, &view, &mut self.chat, &mut did);
        for action in did {
            self.act(ui.ctx(), action, &mut events);
        }
        events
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

    fn send(&mut self) {
        let Some(claude) = self.claude() else { return };
        let model = self.model.clone();
        self.chat.send(|| Options {
            claude,
            cwd: std::env::temp_dir().join(format!("tidybara-ai-{}", std::process::id())),
            system_prompt: RULES.into(),
            model,
            ..Default::default()
        });
    }

    fn act(&mut self, ctx: &Context, action: panel::Did, _events: &mut Vec<Event>) {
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
        }
    }
}
