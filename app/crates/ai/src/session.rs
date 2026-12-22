//! A conversation with Claude Code: `claude -p` reading and writing one JSON message per
//! line (`--input-format stream-json --output-format stream-json`), kept running between
//! questions.
//!
//! Claude Code runs locked down: no built-in tools (no shell, no files, no web), none of
//! the person's own settings, hooks or CLAUDE.md files, only the MCP servers given here,
//! nothing that would ask for permission, nothing saved, in an empty folder.

use serde_json::{Value, json};
use std::ffi::OsString;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};

/// How to start Claude Code.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// The `claude` program.
    pub claude: PathBuf,
    /// The folder it runs in: an empty one, so there is nothing around it to read.
    pub cwd: PathBuf,
    /// A file with the MCP servers it may use (`--mcp-config`).
    pub mcp_config: Option<PathBuf>,
    /// The tools it may call, by full name (`mcp__tidybara__overview`).
    pub allowed_tools: Vec<String>,
    /// Added to Claude Code's own system prompt.
    pub system_prompt: String,
    /// A model alias or name; Claude Code's default when None.
    pub model: Option<String>,
}

impl Options {
    /// The arguments `claude` gets.
    pub fn args(&self) -> Vec<OsString> {
        let mut args: Vec<OsString> = [
            "-p",
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
            "--verbose",
            "--include-partial-messages",
            // No built-in tools: no shell, file reading or editing, no web.
            "--tools",
            "",
            // None of the person's settings, hooks, plugins or CLAUDE.md files.
            "--setting-sources",
            "",
            "--strict-mcp-config",
            // Nothing may ask for permission: what isn't allowed is refused.
            "--permission-prompts",
            "none",
            "--no-session-persistence",
        ]
        .into_iter()
        .map(OsString::from)
        .collect();
        if let Some(config) = &self.mcp_config {
            args.push("--mcp-config".into());
            args.push(config.into());
        }
        if !self.allowed_tools.is_empty() {
            args.push("--allowedTools".into());
            args.push(self.allowed_tools.join(",").into());
        }
        if !self.system_prompt.is_empty() {
            args.push("--append-system-prompt".into());
            args.push(self.system_prompt.clone().into());
        }
        if let Some(model) = &self.model {
            args.push("--model".into());
            args.push(model.into());
        }
        args
    }
}

/// What Claude Code said, in the order it said it.
#[derive(Clone, Debug, PartialEq)]
pub enum Message {
    /// It started and is ready for the first question.
    Started,
    /// A piece of the answer as it is written.
    TextDelta(String),
    /// A whole block of the answer, once written (the pieces of it came before as
    /// `TextDelta`s, unless partial messages are off).
    Text(String),
    /// It called a tool.
    ToolUse {
        id: String,
        name: String,
        input: Value,
    },
    /// The answer is finished. `error` holds why it failed, if it did.
    Done { error: Option<String> },
    /// The program ended, with the last thing it printed as an error.
    Exited(Option<String>),
}

/// Reads one line of Claude Code's output. Lines it doesn't know are skipped, so a new
/// kind of message from a newer Claude Code changes nothing.
pub fn parse(line: &str) -> Vec<Message> {
    let Ok(value) = serde_json::from_str::<Value>(line) else {
        return Vec::new();
    };
    let str_of = |v: &Value, key: &str| v.get(key).and_then(Value::as_str).map(str::to_owned);
    match value.get("type").and_then(Value::as_str) {
        Some("system") if str_of(&value, "subtype").as_deref() == Some("init") => {
            vec![Message::Started]
        }
        Some("stream_event") => {
            let delta = value.pointer("/event/delta");
            match delta.and_then(|d| str_of(d, "type")).as_deref() {
                Some("text_delta") => delta
                    .and_then(|d| str_of(d, "text"))
                    .map(Message::TextDelta)
                    .into_iter()
                    .collect(),
                _ => Vec::new(),
            }
        }
        Some("assistant") => value
            .pointer("/message/content")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|block| match str_of(block, "type").as_deref() {
                Some("text") => str_of(block, "text").map(Message::Text),
                Some("tool_use") => Some(Message::ToolUse {
                    id: str_of(block, "id").unwrap_or_default(),
                    name: str_of(block, "name").unwrap_or_default(),
                    input: block.get("input").cloned().unwrap_or(Value::Null),
                }),
                _ => None,
            })
            .collect(),
        Some("result") => {
            let failed = value
                .get("is_error")
                .and_then(Value::as_bool)
                .unwrap_or(false)
                || str_of(&value, "subtype").is_some_and(|s| s != "success");
            let error = failed.then(|| {
                str_of(&value, "result")
                    .filter(|s| !s.trim().is_empty())
                    .or_else(|| str_of(&value, "subtype"))
                    .unwrap_or_else(|| "Claude Code stopped".into())
            });
            vec![Message::Done { error }]
        }
        _ => Vec::new(),
    }
}

/// A question as Claude Code reads it on its input.
pub fn user_line(text: &str) -> String {
    json!({"type": "user", "message": {"role": "user", "content": text}}).to_string()
}

/// A running conversation. Dropping it stops Claude Code.
pub struct Session {
    child: Child,
    stdin: Option<ChildStdin>,
    rx: Receiver<Message>,
}

impl Session {
    /// Starts Claude Code. Its output is read on a thread of its own.
    pub fn start(options: &Options) -> io::Result<Session> {
        std::fs::create_dir_all(&options.cwd)?;
        let mut child = Command::new(&options.claude)
            .args(options.args())
            .current_dir(&options.cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let stdout = child.stdout.take().expect("piped stdout");
        let stderr = child.stderr.take().expect("piped stderr");
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("ai-session".into())
            .spawn(move || read_output(stdout, stderr, tx))?;
        Ok(Session {
            stdin: child.stdin.take(),
            child,
            rx,
        })
    }

    /// Asks a question. The answer comes through `poll`.
    pub fn send(&mut self, text: &str) -> io::Result<()> {
        let stdin = self
            .stdin
            .as_mut()
            .ok_or_else(|| io::Error::new(io::ErrorKind::BrokenPipe, "Claude Code has stopped"))?;
        writeln!(stdin, "{}", user_line(text))?;
        stdin.flush()
    }

    /// What Claude Code said since the last call.
    pub fn poll(&self) -> Vec<Message> {
        self.rx.try_iter().collect()
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.stdin = None;
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Reads stdout line by line until it closes, then says how the program ended, with
/// the last line it printed on stderr.
fn read_output(stdout: impl Read, stderr: impl Read + Send + 'static, tx: Sender<Message>) {
    let errors = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = BufReader::new(stderr).read_to_string(&mut text);
        text
    });
    for line in BufReader::new(stdout).lines() {
        let Ok(line) = line else { break };
        for message in parse(&line) {
            if tx.send(message).is_err() {
                return;
            }
        }
    }
    let errors = errors.join().unwrap_or_default();
    let last = errors
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .map(|l| l.trim().to_owned());
    let _ = tx.send(Message::Exited(last));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::fake_program;
    use std::time::{Duration, Instant};

    const RECORDED: &str = include_str!("../tests/fixtures/hello.jsonl");

    #[test]
    fn reads_a_recorded_answer() {
        let messages: Vec<_> = RECORDED.lines().flat_map(parse).collect();
        assert_eq!(messages.first(), Some(&Message::Started));
        assert!(messages.contains(&Message::TextDelta("hello\n\nNone".into())));
        assert!(messages.contains(&Message::Text("hello\n\nNone".into())));
        assert_eq!(messages.last(), Some(&Message::Done { error: None }));
    }

    #[test]
    fn reads_a_tool_call() {
        let line = r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"t1","name":"mcp__tidybara__overview","input":{"limit":3}}]}}"#;
        assert_eq!(
            parse(line),
            vec![Message::ToolUse {
                id: "t1".into(),
                name: "mcp__tidybara__overview".into(),
                input: json!({"limit": 3}),
            }]
        );
    }

    #[test]
    fn a_failed_answer_says_why() {
        let line =
            r#"{"type":"result","subtype":"success","is_error":true,"result":"Not logged in"}"#;
        assert_eq!(
            parse(line),
            vec![Message::Done {
                error: Some("Not logged in".into())
            }]
        );
        let line = r#"{"type":"result","subtype":"error_max_turns","is_error":false}"#;
        assert_eq!(
            parse(line),
            vec![Message::Done {
                error: Some("error_max_turns".into())
            }]
        );
    }

    #[test]
    fn unknown_lines_are_skipped() {
        assert!(parse("not json").is_empty());
        assert!(parse(r#"{"type":"rate_limit_event"}"#).is_empty());
        assert!(parse(r#"{"type":"something_new","x":1}"#).is_empty());
    }

    #[test]
    fn locked_down_arguments() {
        let options = Options {
            claude: "claude".into(),
            mcp_config: Some("/tmp/mcp.json".into()),
            allowed_tools: vec!["mcp__tidybara__overview".into(), "mcp__tidybara__item".into()],
            system_prompt: "Be brief.".into(),
            ..Default::default()
        };
        let args: Vec<String> = options
            .args()
            .into_iter()
            .map(|a| a.into_string().unwrap())
            .collect();
        let after = |flag: &str| {
            let i = args
                .iter()
                .position(|a| a == flag)
                .unwrap_or_else(|| panic!("{flag}"));
            args[i + 1].clone()
        };
        assert_eq!(after("--tools"), "");
        assert_eq!(after("--setting-sources"), "");
        assert_eq!(after("--permission-prompts"), "none");
        assert_eq!(after("--mcp-config"), "/tmp/mcp.json");
        assert_eq!(
            after("--allowedTools"),
            "mcp__tidybara__overview,mcp__tidybara__item"
        );
        assert_eq!(after("--append-system-prompt"), "Be brief.");
        assert!(args.contains(&"--strict-mcp-config".into()));
        assert!(args.contains(&"--no-session-persistence".into()));
        assert!(!args.contains(&"--model".into()));
    }

    fn wait_for(session: &Session, done: impl Fn(&Message) -> bool) -> Vec<Message> {
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut seen = Vec::new();
        loop {
            seen.extend(session.poll());
            if seen.iter().any(&done) {
                return seen;
            }
            assert!(Instant::now() < deadline, "no answer: {seen:?}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn talks_to_a_fake_claude_code() {
        let dir = tempfile::tempdir().unwrap();
        let fixture = dir.path().join("hello.jsonl");
        std::fs::write(&fixture, RECORDED).unwrap();
        // Answers every question with the recorded answer, and keeps what it was asked.
        let script = format!(
            "while read line; do echo \"$line\" >> '{asked}'; cat '{fixture}'; done",
            asked = dir.path().join("asked").display(),
            fixture = fixture.display(),
        );
        let claude = fake_program(dir.path(), "claude", &script);
        let options = Options {
            claude,
            cwd: dir.path().join("empty"),
            ..Default::default()
        };
        let mut session = Session::start(&options).unwrap();
        session.send("Say hello").unwrap();
        let seen = wait_for(&session, |m| matches!(m, Message::Done { .. }));
        assert!(seen.contains(&Message::TextDelta("hello\n\nNone".into())));
        session.send("Again").unwrap();
        wait_for(&session, |m| matches!(m, Message::Done { .. }));
        let asked = std::fs::read_to_string(dir.path().join("asked")).unwrap();
        assert_eq!(asked.lines().count(), 2);
        assert_eq!(asked.lines().next().unwrap(), user_line("Say hello"));
    }

    #[test]
    fn says_when_claude_code_stops() {
        let dir = tempfile::tempdir().unwrap();
        let claude = fake_program(dir.path(), "claude", "echo 'Invalid API key' >&2; exit 1");
        let options = Options {
            claude,
            cwd: dir.path().join("empty"),
            ..Default::default()
        };
        let session = Session::start(&options).unwrap();
        let seen = wait_for(&session, |m| matches!(m, Message::Exited(_)));
        assert!(seen.contains(&Message::Exited(Some("Invalid API key".into()))));
    }
}
