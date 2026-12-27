//! The conversation the panel shows, and the Claude Code session behind it.

use ai::effort::Effort;
use ai::model::{self, Model};
use ai::session::{Message, Options, Session};

use super::refs::{self, Found, Reference};
use super::suggest::Suggestion;

/// One thing in the conversation, in the order it happened.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Entry {
    /// What the person asked, and what they pointed at with it.
    User(String, Vec<Pointed>),
    /// Claude's answer (it grows while it is written).
    Assistant(String),
    /// A line about something that went wrong.
    Notice(String),
    /// What Claude Code looked at with a tool ("Looked at Movies").
    Looked(String),
    /// Items it suggests clearing.
    Suggestion(Suggestion),
}

/// How a question shows what it pointed at.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Pointed {
    pub name: String,
    pub folder: bool,
}

/// The picker of items to point at: what is typed in its search, and what it finds.
#[derive(Default)]
pub(crate) struct Picker {
    pub query: String,
    /// The query `found` is for (None: nothing searched yet).
    pub searched: Option<String>,
    pub found: Vec<Found>,
    /// What was typed last, and when: the search waits for a pause.
    pub typing: Option<(String, std::time::Instant)>,
    /// How many items the scan held when `found` was searched.
    pub nodes: usize,
}

/// The conversation: what was said, the session, and the question being typed.
#[derive(Default)]
pub(crate) struct Chat {
    pub entries: Vec<Entry>,
    pub input: String,
    /// What the question being typed points at (its chips).
    pub chips: Vec<Reference>,
    /// What the questions sent pointed at, for the snapshot.
    pub pointed: Vec<Reference>,
    pub picker: Picker,
    session: Option<Session>,
    /// The model the session was last told to answer with.
    told: Model,
    /// The one before, to go back to if that is refused.
    told_before: Model,
    /// The model that answers, as Claude Code last named it, and the choice it was for.
    /// Kept when starting over.
    answering: Option<(Model, String)>,
    /// Claude Code refused a model: that one, and the one to go back to.
    pub refused: Option<(Model, Model)>,
    /// The effort the session was last told, and the one before.
    told_effort: Effort,
    told_effort_before: Effort,
    /// Claude Code refused an effort: that one, and the one to go back to.
    pub refused_effort: Option<(Effort, Effort)>,
    /// The groups of steps opened to show them all, by the entry each starts at.
    pub opened: std::collections::HashSet<usize>,
    /// A question is out and the answer isn't finished.
    pub waiting: bool,
    /// Pieces of the current block of the answer came in, so its whole text, which
    /// follows them, is already shown.
    streamed: bool,
}

impl Chat {
    /// Sends what was typed, for `model` to answer with `effort`, starting Claude Code first if it
    /// isn't running. A running one changes both and keeps the conversation. `options` hold
    /// the same effort.
    pub fn send(&mut self, model: Model, effort: Effort, options: impl FnOnce() -> Options) {
        if !self.can_send() {
            return;
        }
        let typed = self.input.trim().to_owned();
        let text = refs::question(&typed, &self.chips);
        self.input.clear();
        let shown = self
            .chips
            .iter()
            .map(|chip| Pointed {
                name: chip.name.clone(),
                folder: chip.folder,
            })
            .collect();
        self.pointed.append(&mut self.chips);
        self.entries.push(Entry::User(typed, shown));
        if self.session.is_none() {
            match Session::start(&options()) {
                // It starts with its default, and is told of another below: a refusal then
                // comes back the same way as in a running chat.
                Ok(session) => {
                    self.session = Some(session);
                    self.told = Model::Default;
                    self.told_effort = effort;
                }
                Err(err) => {
                    self.entries
                        .push(Entry::Notice(format!("Claude Code didn’t start: {err}")));
                    return;
                }
            }
        }
        let session = self.session.as_ref().expect("started above");
        if self.told != model {
            self.told_before = std::mem::replace(&mut self.told, model);
            session.set_model(model.alias());
        }
        if self.told_effort != effort {
            self.told_effort_before = std::mem::replace(&mut self.told_effort, effort);
            session.set_effort(effort.alias());
        }
        session.send(&text);
        self.waiting = true;
        self.streamed = false;
    }

    /// Whether what is typed and pointed at can be sent now: something to send, no answer
    /// being written, nothing still being measured.
    pub fn can_send(&self) -> bool {
        !self.waiting
            && (!self.input.trim().is_empty() || !self.chips.is_empty())
            && !self.chips.iter().any(Reference::is_measuring)
    }

    /// Points the question being typed at `reference`, unless it already is.
    pub fn point(&mut self, reference: Reference) {
        if !self.chips.iter().any(|chip| chip.path == reference.path) {
            self.chips.push(reference);
        }
    }

    /// Points the question being typed at `path`, reusing what is known of it when an
    /// earlier question already pointed there.
    pub fn point_at(&mut self, path: std::path::PathBuf, tree: &sweep::scan::Tree) {
        let known = self
            .pointed
            .iter()
            .find(|reference| reference.path == path)
            .and_then(Reference::again);
        self.point(known.unwrap_or_else(|| Reference::new(path, tree)));
    }

    /// Picks up finished measurings; true when one changed.
    pub fn poll_measuring(&mut self) -> bool {
        let mut changed = false;
        for reference in self.chips.iter_mut().chain(&mut self.pointed) {
            changed |= reference.poll();
        }
        changed
    }

    /// Adds a line about something that went wrong.
    pub fn notice(&mut self, text: &str) {
        self.entries.push(Entry::Notice(text.to_owned()));
    }

    /// Starts over: forgets the conversation and stops Claude Code.
    pub fn clear(&mut self) {
        *self = Chat {
            answering: self.answering.take(),
            ..Chat::default()
        };
    }

    /// `chosen` as the panel names it: with its version ("Opus 5.5") once Claude Code has
    /// said which one it stands for.
    pub fn model_name(&self, chosen: Model) -> String {
        match &self.answering {
            Some((choice, id)) if *choice == chosen => model::display_name(id),
            _ => chosen.name().to_owned(),
        }
    }

    /// What was looked at in a row from the entry at `start` on.
    pub fn steps_from(&self, start: usize) -> Vec<&str> {
        self.entries[start..]
            .iter()
            .map_while(|entry| match entry {
                Entry::Looked(line) => Some(line.as_str()),
                _ => None,
            })
            .collect()
    }

    /// Takes in what Claude Code said since the last frame. `shown` is how the chat shows a
    /// tool call, by its name and input, if it does: it goes where it happened, between
    /// what was said before it and after.
    pub fn poll(&mut self, shown: impl Fn(&str, &serde_json::Value) -> Option<Entry>) {
        let messages = match &self.session {
            Some(session) => session.poll(),
            None => return,
        };
        for message in messages {
            match message {
                Message::Model(id) => self.answering = Some((self.told, id)),
                Message::ModelRefused(why) => {
                    self.entries.push(Entry::Notice(format!(
                        "Claude Code can’t use {}: {why}",
                        self.told.name()
                    )));
                    self.refused = Some((self.told, self.told_before));
                    self.told = self.told_before;
                }
                Message::EffortRefused(why) => {
                    self.entries.push(Entry::Notice(format!(
                        "Claude Code can’t use {} effort: {why}",
                        self.told_effort.name().to_lowercase()
                    )));
                    self.refused_effort = Some((self.told_effort, self.told_effort_before));
                    self.told_effort = self.told_effort_before;
                }
                Message::TextDelta(text) => {
                    self.streamed = true;
                    self.answer().push_str(&text);
                }
                // Its pieces came first while partial messages are on: then the
                // whole text, of this block or any other of the same answer, is
                // already shown.
                Message::Text(text) => {
                    if !self.streamed {
                        self.answer().push_str(&text);
                    }
                }
                Message::ToolUse { name, input, .. } => {
                    // A new block of the answer may follow the tool's result.
                    self.streamed = false;
                    self.end_answer();
                    self.entries.extend(shown(&name, &input));
                }
                Message::Done { error } => {
                    self.waiting = false;
                    self.end_answer();
                    if let Some(error) = error {
                        self.entries.push(Entry::Notice(error));
                    }
                }
                Message::Exited(why) => {
                    let was_waiting = std::mem::take(&mut self.waiting);
                    self.session = None;
                    self.end_answer();
                    if was_waiting || why.is_some() {
                        let why = why.unwrap_or_else(|| "it ended without an answer".into());
                        self.entries
                            .push(Entry::Notice(format!("Claude Code stopped: {why}")));
                    }
                }
            }
        }
    }

    /// The answer being written: the last entry if it is one, else a new one.
    fn answer(&mut self) -> &mut String {
        if !matches!(self.entries.last(), Some(Entry::Assistant(_))) {
            self.entries.push(Entry::Assistant(String::new()));
        }
        match self.entries.last_mut() {
            Some(Entry::Assistant(text)) => text,
            _ => unreachable!(),
        }
    }

    /// Ends the answer being written, trimmed; drops it if nothing was written.
    fn end_answer(&mut self) {
        if let Some(Entry::Assistant(text)) = self.entries.last_mut() {
            let trimmed = text.trim().to_owned();
            if trimmed.is_empty() {
                self.entries.pop();
            } else {
                *text = trimmed;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    /// Asks `question` of a fake Claude Code and waits for the answer to end.
    fn ask(chat: &mut Chat, dir: &std::path::Path, script: &str, question: &str) {
        let claude = ai::testing::fake_program(dir, "claude", script);
        chat.input = question.into();
        chat.send(Model::Default, Effort::default(), || Options {
            claude,
            cwd: dir.join("empty"),
            ..Default::default()
        });
        let deadline = Instant::now() + Duration::from_secs(10);
        while chat.waiting {
            chat.poll(|_, _| None);
            assert!(Instant::now() < deadline, "no end: {:?}", chat.entries);
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn a_claude_that_exits_at_once_says_why() {
        let dir = tempfile::tempdir().unwrap();
        let mut chat = Chat::default();
        let script = "echo \"error: unknown option '--effort'\" >&2; exit 1";
        ask(&mut chat, dir.path(), script, "What is big?");
        let Some(Entry::Notice(why)) = chat.entries.last() else {
            panic!("no notice: {:?}", chat.entries);
        };
        assert!(why.contains("unknown option '--effort'"), "{why}");
    }

    #[test]
    fn an_answer_cut_off_by_a_crash_is_kept_and_the_next_question_works() {
        let dir = tempfile::tempdir().unwrap();
        let mut chat = Chat::default();
        let delta =
            r#"{"type":"stream_event","event":{"delta":{"type":"text_delta","text":"Movies ta"}}}"#;
        let crash = format!("read line; echo '{delta}'; echo 'out of memory' >&2; exit 1");
        ask(&mut chat, dir.path(), &crash, "What is big?");
        assert!(chat.entries.contains(&Entry::Assistant("Movies ta".into())));
        assert!(
            matches!(chat.entries.last(), Some(Entry::Notice(why)) if why.contains("out of memory"))
        );

        let done = r#"{"type":"result","subtype":"success","is_error":false}"#;
        let works = format!(
            "read line; echo '{}'; echo '{done}'",
            delta.replace("Movies ta", "Movies.")
        );
        ask(&mut chat, dir.path(), &works, "Again?");
        assert_eq!(
            chat.entries.last(),
            Some(&Entry::Assistant("Movies.".into()))
        );
    }
}
