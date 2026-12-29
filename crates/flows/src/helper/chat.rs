//! The conversation the panel shows, and the Claude Code session behind it.

use ai::effort::Effort;
use ai::model::{Model, Models};
use ai::session::{Message, Options, Session, Trouble};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::refs::{self, Found, Links, Reference};
use super::suggest::Suggestion;
use crate::Picks;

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

/// What a question tells Claude Code of the scan, so it needn't look first: all of it with
/// the first question, then what is in Cleanup when that has changed.
pub(crate) struct Brief {
    /// Which scan (`Tree::scan`).
    pub scan: u64,
    pub text: String,
    /// What is in Cleanup, which `text` tells too.
    pub in_cleanup: Vec<String>,
    /// Only that, in words.
    pub cleanup: String,
}

/// How long Claude Code may take to stop before it is ended.
const STOP_LIMIT: Duration = Duration::from_secs(5);
/// After this long without a word, the chat says that it can be stopped.
const LONG: Duration = Duration::from_secs(30);

/// The conversation: what was said, the session, and the question being typed.
#[derive(Default)]
pub(crate) struct Chat {
    pub entries: Vec<Entry>,
    pub input: String,
    /// What the question being typed points at (its chips).
    pub chips: Vec<Reference>,
    /// What the person has open in the app, going along with the question being typed (the
    /// first chip) unless they take it off.
    pub open: Option<Reference>,
    /// Where that is, with its chip or without.
    here: Option<PathBuf>,
    /// The person took the chip of what is open off, or sent it: it stays off until they
    /// open something else.
    passed: bool,
    /// What the questions sent pointed at, for the snapshot.
    pub pointed: Vec<Reference>,
    pub picker: Picker,
    /// The paths in the answers that open in the map.
    pub links: Links,
    session: Option<Session>,
    /// The model the session was last told to answer with.
    told: Model,
    /// The one before, to go back to if that is refused.
    told_before: Model,
    /// What each model stands for, as Claude Code last said. Kept when starting over.
    pub models: Models,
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
    /// When Claude Code last said something, or was asked.
    heard: Option<Instant>,
    /// Claude is being asked again, and why.
    trouble: Option<Trouble>,
    /// When the person stopped the answer, until it ends.
    stopping: Option<Instant>,
    /// The plan's limit is reached, and when it starts anew: said if the answer fails.
    limit: Option<Option<u64>>,
    /// The plan's limit is close, and when it starts anew: said once the answer ends.
    close: Option<Option<u64>>,
    /// The person was told so.
    warned: bool,
    /// The scan the session was told about (`Brief`).
    briefed: Option<u64>,
    /// What was in Cleanup when the session was last told.
    told_cleanup: Vec<String>,
    /// A question was just asked: the panel scrolls to it.
    pub asked: bool,
    /// The session has answered: it knows things that go when it ends.
    answered: bool,
    /// Pieces of the current block of the answer came in, so its whole text, which
    /// follows them, is already shown.
    streamed: bool,
}

impl Chat {
    /// Sends what was typed, for `model` to answer with `effort`, starting Claude Code first if it
    /// isn't running. A running one changes both and keeps the conversation. `options` hold
    /// the same effort. `brief` goes along unless the session has it.
    pub fn send(
        &mut self,
        model: Model,
        effort: Effort,
        brief: Option<Brief>,
        options: impl FnOnce() -> Options,
    ) {
        if !self.can_send() {
            return;
        }
        let typed = self.input.trim().to_owned();
        let mut text = refs::question(&typed, self.open.as_ref(), &self.chips);
        self.input.clear();
        let shown = self
            .open
            .iter()
            .chain(&self.chips)
            .map(|chip| Pointed {
                name: chip.name.clone(),
                folder: chip.folder,
            })
            .collect();
        let sent = self.pointed.len();
        self.pointed.extend(self.open.take());
        self.pointed.append(&mut self.chips);
        self.passed |= self.pointed[sent..]
            .iter()
            .any(|reference| Some(&reference.path) == self.here.as_ref());
        self.entries.push(Entry::User(typed, shown));
        self.asked = true;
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
        if let Some(brief) = brief {
            let news = if self.briefed != Some(brief.scan) {
                Some(brief.text)
            } else if self.told_cleanup != brief.in_cleanup {
                Some(brief.cleanup)
            } else {
                None
            };
            if let Some(news) = news {
                text = format!("{news}\n\nThe person asks:\n{text}");
            }
            self.briefed = Some(brief.scan);
            self.told_cleanup = brief.in_cleanup;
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
        self.heard = Some(Instant::now());
        self.trouble = None;
        self.stopping = None;
        self.limit = None;
    }

    /// Stops the answer being written. The conversation goes on.
    pub fn stop(&mut self) {
        if let Some(session) = &self.session
            && self.waiting
            && self.stopping.is_none()
        {
            session.stop();
            self.stopping = Some(Instant::now());
        }
    }

    pub fn is_stopping(&self) -> bool {
        self.stopping.is_some()
    }

    /// What the chat is waiting for, in a line. None while it is only thinking or
    /// writing.
    pub fn waits_for(&self) -> Option<&'static str> {
        if !self.waiting {
            return None;
        }
        if self.stopping.is_some() {
            return Some("Stopping…");
        }
        match self.trouble {
            Some(Trouble::Busy) => Some("Claude is busy. Trying again…"),
            Some(Trouble::Unreachable) => {
                Some("Can’t reach Claude. Check your internet connection. Trying again…")
            }
            None if self.heard.is_some_and(|at| at.elapsed() > LONG) => {
                Some("Still thinking. You can stop it and ask again.")
            }
            None => None,
        }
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

    /// Finds the paths in the answers that open in the map; none without a scan.
    pub fn find_links(&mut self, picks: Option<&Picks<'_>>) {
        let Some(picks) = picks else {
            self.links = Links::default();
            return;
        };
        let answers = self.entries.iter().filter_map(|entry| match entry {
            Entry::Assistant(text) => Some(text.as_str()),
            _ => None,
        });
        self.links.update(picks, answers);
    }

    /// Tells what the person has open now, None while that is all of the scan.
    pub fn look_at(&mut self, open: Option<Reference>) {
        let here = open.as_ref().map(|open| open.path.clone());
        if self.here != here {
            self.here = here;
            self.passed = false;
        }
        self.open = open.filter(|open| {
            // One chip is enough when they point at it too.
            !self.passed && !self.chips.iter().any(|chip| chip.path == open.path)
        });
    }

    /// What the snapshot lists apart: what the questions pointed at, this one's chips, and
    /// what is open once it goes along (`sends`).
    pub fn references(&self, sends: bool) -> impl Iterator<Item = &Reference> {
        let open = self.open.as_ref().filter(|_| sends);
        self.pointed.iter().chain(open).chain(&self.chips)
    }

    /// Takes the chip of what is open off the question being typed.
    pub fn look_away(&mut self) {
        self.open = None;
        self.passed = true;
    }

    /// Takes a chip off the question being typed.
    pub fn unpoint(&mut self, index: usize) {
        if index < self.chips.len() {
            let chip = self.chips.remove(index);
            // The chip of what is open doesn't come in its place.
            self.passed |= self.here.as_ref() == Some(&chip.path);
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
            models: std::mem::take(&mut self.models),
            ..Chat::default()
        };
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
        if !messages.is_empty() {
            self.heard = Some(Instant::now());
        }
        for message in messages {
            match message {
                Message::Model(id) => self.models.set(self.told, &id),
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
                Message::Retrying(trouble) => self.trouble = Some(trouble),
                Message::Limit {
                    reached: true,
                    resets_at,
                } => self.limit = Some(resets_at),
                Message::Limit { resets_at, .. } => self.close = Some(resets_at),
                Message::Started => self.trouble = None,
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
                    self.answered = true;
                    self.end_answer();
                    let stopped = self.stopping.take().is_some();
                    let limit = self.limit.take();
                    match error {
                        _ if stopped => self.notice(STOPPED),
                        Some(_) if limit.is_some() => self.notice(&format!(
                            "You’ve reached your Claude plan’s limit.{}",
                            resets(limit.flatten())
                        )),
                        Some(error) => self.notice(&error),
                        None => {}
                    }
                    if let Some(resets_at) = self.close.take()
                        && limit.is_none()
                        && !std::mem::replace(&mut self.warned, true)
                    {
                        self.notice(&format!(
                            "You’re close to your Claude plan’s limit.{}",
                            resets(resets_at)
                        ));
                    }
                }
                Message::Exited(why) => {
                    let was_waiting = std::mem::take(&mut self.waiting);
                    let stopped = self.stopping.is_some();
                    self.end_answer();
                    if stopped {
                        self.notice(STOPPED);
                    } else if was_waiting || why.is_some() {
                        let why = why.unwrap_or_else(|| "it ended without an answer".into());
                        self.entries
                            .push(Entry::Notice(format!("Claude Code stopped: {why}")));
                    }
                    self.forget();
                }
            }
        }
        // It didn't hear the stop: it is ended instead.
        if self.stopping.is_some_and(|at| at.elapsed() > STOP_LIMIT) {
            self.waiting = false;
            self.end_answer();
            self.notice(STOPPED);
            self.forget();
        }
    }

    /// Lets go of a session that ended, and says so when what was said went with it.
    fn forget(&mut self) {
        self.session = None;
        self.stopping = None;
        self.briefed = None;
        if std::mem::take(&mut self.answered) {
            self.notice(FORGOTTEN);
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

const STOPPED: &str = "You stopped this answer.";
/// Claude Code ended, and the next question starts another one.
const FORGOTTEN: &str =
    "Claude no longer remembers this chat. Your next question starts from the scan alone.";

/// " It resets in 2 hours.", when that is known.
fn resets(at: Option<u64>) -> String {
    let left = at.and_then(|at| at.checked_sub(ai::mcp::now()));
    match left {
        None | Some(0) => String::new(),
        Some(seconds) => {
            let minutes = seconds.div_ceil(60);
            let (n, unit) = match minutes {
                0..60 => (minutes, "minute"),
                60..2880 => ((minutes + 30) / 60, "hour"),
                _ => ((minutes + 720) / 1440, "day"),
            };
            format!(" It resets in {}.", kit::format::plural(n, unit))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Asks `question` of a fake Claude Code and waits for the answer to end.
    fn ask(chat: &mut Chat, dir: &std::path::Path, script: &str, question: &str) {
        let claude = ai::testing::fake_program(dir, "claude", script);
        send(chat, dir, claude, question, None);
        wait(chat, |chat| !chat.waiting);
    }

    fn send(
        chat: &mut Chat,
        dir: &std::path::Path,
        claude: std::path::PathBuf,
        question: &str,
        brief: Option<Brief>,
    ) {
        chat.input = question.into();
        chat.send(Model::Default, Effort::default(), brief, || Options {
            claude,
            cwd: dir.join("empty"),
            ..Default::default()
        });
    }

    fn wait(chat: &mut Chat, done: impl Fn(&Chat) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !done(chat) {
            chat.poll(|_, _| None);
            assert!(Instant::now() < deadline, "no end: {:?}", chat.entries);
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn notices(chat: &Chat) -> Vec<&str> {
        let mut notices = Vec::new();
        for entry in &chat.entries {
            if let Entry::Notice(text) = entry {
                notices.push(text.as_str());
            }
        }
        notices
    }

    const DONE: &str = r#"{"type":"result","subtype":"success","is_error":false}"#;
    const FAILED: &str = r#"{"type":"result","subtype":"success","is_error":true,"result":"no"}"#;

    #[test]
    fn a_stopped_answer_is_kept_and_the_chat_goes_on() {
        let dir = tempfile::tempdir().unwrap();
        // Writes a piece, ends the answer once told to stop as Claude Code does (with an
        // error), and answers the next question in the same run.
        let delta =
            r#"{"type":"stream_event","event":{"delta":{"type":"text_delta","text":"One two"}}}"#;
        let script = format!(
            "read line; echo '{delta}'; read stop; echo \"$stop\" > '{}'\n\
             echo '{{\"type\":\"result\",\"subtype\":\"error_during_execution\",\"is_error\":true}}'\n\
             read line; echo '{DONE}'; read end",
            dir.path().join("stop").display()
        );
        let claude = ai::testing::fake_program(dir.path(), "claude", &script);
        let mut chat = Chat::default();
        chat.stop();
        assert!(!chat.is_stopping(), "nothing to stop");
        send(&mut chat, dir.path(), claude.clone(), "Count", None);
        wait(&mut chat, |chat| chat.entries.len() == 2);
        chat.stop();
        assert_eq!(chat.waits_for(), Some("Stopping…"));
        wait(&mut chat, |chat| !chat.waiting);
        assert_eq!(chat.entries[1], Entry::Assistant("One two".into()));
        assert_eq!(notices(&chat), [STOPPED]);
        let stop = std::fs::read_to_string(dir.path().join("stop")).unwrap();
        assert!(stop.contains("interrupt"), "{stop}");

        send(&mut chat, dir.path(), claude, "Again", None);
        wait(&mut chat, |chat| !chat.waiting);
        assert_eq!(notices(&chat), [STOPPED], "the same run answered");
    }

    #[test]
    fn a_claude_that_doesnt_stop_is_ended() {
        let dir = tempfile::tempdir().unwrap();
        let claude = ai::testing::fake_program(dir.path(), "claude", "exec sleep 60");
        let mut chat = Chat::default();
        send(&mut chat, dir.path(), claude, "Count", None);
        chat.stop();
        chat.stopping = chat.stopping.map(|at| at - STOP_LIMIT);
        chat.poll(|_, _| None);
        assert!(!chat.waiting && chat.session.is_none() && !chat.is_stopping());
        assert_eq!(notices(&chat), [STOPPED]);
    }

    #[test]
    fn says_when_claude_is_busy_until_it_answers() {
        let dir = tempfile::tempdir().unwrap();
        let started = r#"{"type":"stream_event","event":{"type":"message_start"}}"#;
        let retry = |status: &str| {
            format!(r#"{{"type":"system","subtype":"api_retry","error_status":{status}}}"#)
        };
        let script = format!(
            "read line; echo '{}'; read line; echo '{started}'; read line; echo '{DONE}'; read end",
            retry("529")
        );
        let claude = ai::testing::fake_program(dir.path(), "claude", &script);
        let mut chat = Chat::default();
        send(&mut chat, dir.path(), claude, "Hi", None);
        assert_eq!(chat.waits_for(), None);
        wait(&mut chat, |chat| chat.waits_for().is_some());
        assert_eq!(chat.waits_for(), Some("Claude is busy. Trying again…"));
        // It answers now, but thinks first.
        chat.session.as_ref().unwrap().send("go on");
        wait(&mut chat, |chat| chat.waits_for().is_none());
        assert!(chat.waiting);
        chat.session.as_ref().unwrap().send("go on");
        wait(&mut chat, |chat| !chat.waiting);
        assert_eq!(chat.waits_for(), None);
        assert!(notices(&chat).is_empty());
    }

    #[test]
    fn a_long_wait_says_it_can_be_stopped() {
        let mut chat = Chat {
            waiting: true,
            heard: Some(Instant::now()),
            ..Default::default()
        };
        assert_eq!(chat.waits_for(), None);
        chat.heard = chat.heard.map(|at| at - LONG);
        assert!(chat.waits_for().unwrap().contains("stop it"));
    }

    #[test]
    fn the_plans_limit_is_said_once_close_and_when_reached() {
        let dir = tempfile::tempdir().unwrap();
        let limit = |status: &str| {
            let at = ai::mcp::now() + 2 * 3600;
            format!(
                r#"{{"type":"rate_limit_event","rate_limit_info":{{"status":"{status}","resetsAt":{at}}}}}"#
            )
        };
        let piece = |text: &str| {
            format!(
                r#"{{"type":"stream_event","event":{{"delta":{{"type":"text_delta","text":"{text}"}}}}}}"#
            )
        };
        let (close, reached) = (limit("allowed_warning"), limit("rejected"));
        let script = format!(
            "read line; echo '{}'; echo '{close}'; echo '{}'; echo '{DONE}'\n\
             read line; echo '{close}'; echo '{reached}'; echo '{DONE}'\n\
             read line; echo '{reached}'; echo '{FAILED}'; read end",
            piece("Mov"),
            piece("ies"),
        );
        let mut chat = Chat::default();
        for _ in 0..3 {
            ask(&mut chat, dir.path(), &script, "Hi");
        }
        // It waits for the answer to end, so it splits nothing.
        assert_eq!(chat.entries[1], Entry::Assistant("Movies".into()));
        // The second was answered all the same, by what the person pays beyond the plan.
        assert_eq!(
            notices(&chat),
            [
                "You’re close to your Claude plan’s limit. It resets in 2 hours.",
                "You’ve reached your Claude plan’s limit. It resets in 2 hours.",
            ]
        );
    }

    #[test]
    fn a_limit_says_when_it_starts_anew() {
        let now = ai::mcp::now();
        assert_eq!(resets(None), "");
        assert_eq!(resets(Some(now - 5)), "");
        assert_eq!(resets(Some(now + 90)), " It resets in 2 minutes.");
        assert_eq!(resets(Some(now + 3 * 86_400)), " It resets in 3 days.");
    }

    /// The scan's summary goes with its first question, again for a new scan, and again to
    /// a Claude Code started anew.
    #[test]
    fn a_scans_first_question_brings_its_summary() {
        let dir = tempfile::tempdir().unwrap();
        let asked = dir.path().join("asked");
        let script = format!(
            "while read line; do echo \"$line\" >> '{}'; case \"$line\" in *crash*) exit 1;; esac; \
             echo '{DONE}'; done",
            asked.display()
        );
        let claude = ai::testing::fake_program(dir.path(), "claude", &script);
        let mut chat = Chat::default();
        let questions = [("a", 1), ("b", 1), ("c", 2), ("crash", 2), ("d", 2)];
        for (question, scan) in questions {
            let brief = Brief {
                scan,
                text: format!("SUMMARY{scan}"),
                in_cleanup: Vec::new(),
                cleanup: String::new(),
            };
            send(&mut chat, dir.path(), claude.clone(), question, Some(brief));
            wait(&mut chat, |chat| !chat.waiting);
        }
        let asked = std::fs::read_to_string(asked).unwrap();
        let briefs: Vec<_> = asked
            .lines()
            .map(|line| ["SUMMARY1", "SUMMARY2"].map(|text| line.contains(text)))
            .collect();
        let (none, first, second) = ([false; 2], [true, false], [false, true]);
        assert_eq!(briefs, [first, none, second, none, second]);
        // The chat shows only what the person typed.
        assert_eq!(chat.entries[0], Entry::User("a".into(), Vec::new()));
    }

    #[test]
    fn a_crash_that_loses_the_chat_says_so() {
        let dir = tempfile::tempdir().unwrap();
        let script = format!("read line; echo '{DONE}'; read line; echo oops >&2; exit 1");
        let mut chat = Chat::default();
        ask(&mut chat, dir.path(), &script, "One");
        ask(&mut chat, dir.path(), &script, "Two");
        assert_eq!(notices(&chat), ["Claude Code stopped: oops", FORGOTTEN]);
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
            "read line; echo '{}'; echo '{done}'; read end",
            delta.replace("Movies ta", "Movies.")
        );
        ask(&mut chat, dir.path(), &works, "Again?");
        assert_eq!(
            chat.entries.last(),
            Some(&Entry::Assistant("Movies.".into()))
        );
    }
}
