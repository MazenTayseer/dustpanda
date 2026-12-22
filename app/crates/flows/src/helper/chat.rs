//! The conversation the panel shows, and the Claude Code session behind it.

use ai::session::{Message, Options, Session};

use super::suggest::Suggestion;

/// One thing in the conversation, in the order it happened.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Entry {
    /// What the person asked.
    User(String),
    /// Claude's answer (it grows while it is written).
    Assistant(String),
    /// A line about something that went wrong.
    Notice(String),
    /// What Claude Code looked at with a tool ("Looked at Movies").
    Looked(String),
    /// Items it suggests clearing.
    Suggestion(Suggestion),
}

/// The conversation: what was said, the session, and the question being typed.
#[derive(Default)]
pub(crate) struct Chat {
    pub entries: Vec<Entry>,
    pub input: String,
    session: Option<Session>,
    /// A question is out and the answer isn't finished.
    pub waiting: bool,
    /// Pieces of the current block of the answer came in, so its whole text, which
    /// follows them, is already shown.
    streamed: bool,
}

impl Chat {
    /// Sends what was typed, starting Claude Code first if it isn't running.
    pub fn send(&mut self, options: impl FnOnce() -> Options) {
        let text = self.input.trim().to_owned();
        if text.is_empty() || self.waiting {
            return;
        }
        self.input.clear();
        self.entries.push(Entry::User(text.clone()));
        if self.session.is_none() {
            match Session::start(&options()) {
                Ok(session) => self.session = Some(session),
                Err(err) => {
                    self.entries
                        .push(Entry::Notice(format!("Claude Code didn't start: {err}")));
                    return;
                }
            }
        }
        let session = self.session.as_mut().expect("started above");
        match session.send(&text) {
            Ok(()) => {
                self.waiting = true;
                self.streamed = false;
            }
            Err(err) => {
                self.session = None;
                self.entries
                    .push(Entry::Notice(format!("Claude Code stopped: {err}")));
            }
        }
    }

    /// Adds a line about something that went wrong.
    pub fn notice(&mut self, text: &str) {
        self.entries.push(Entry::Notice(text.to_owned()));
    }

    /// Starts over: forgets the conversation and stops Claude Code.
    pub fn clear(&mut self) {
        *self = Chat::default();
    }

    /// Takes in what Claude Code said since the last frame, and returns its tool calls
    /// for the panel to act on.
    pub fn poll(&mut self) -> Vec<(String, serde_json::Value)> {
        let messages = match &self.session {
            Some(session) => session.poll(),
            None => return Vec::new(),
        };
        let mut tools = Vec::new();
        for message in messages {
            match message {
                Message::Started => {}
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
                    tools.push((name, input));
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
        tools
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
