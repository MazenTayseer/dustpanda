//! Finding Claude Code on this computer and whether it is signed in.
//!
//! An app opened from the Finder or the Dock doesn't get the shell's `PATH`, so `claude`
//! is looked for in the folders it is usually installed to as well, and last through a
//! login shell.

use std::ffi::OsString;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

/// The program's name.
pub const CLAUDE: &str = "claude";

/// Where the helper stands with Claude Code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    /// Installed and signed in.
    Ready(PathBuf),
    /// Installed, not signed in.
    SignedOut(PathBuf),
    /// Not found anywhere.
    Missing,
    /// Found, but it didn't say whether it is signed in (an old version, or it failed).
    Failed(PathBuf, String),
}

/// Where to look for `claude`.
#[derive(Clone, Debug)]
pub struct Finder {
    /// The `PATH` to search first.
    pub path_var: Option<OsString>,
    /// Folders to search after `PATH`, in order.
    pub dirs: Vec<PathBuf>,
    /// Whether to ask a login shell last (`zsh -lc 'command -v claude'`).
    pub login_shell: bool,
}

impl Default for Finder {
    /// This computer's `PATH`, the usual install folders, and a login shell.
    fn default() -> Self {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let mut dirs = Vec::new();
        if let Some(home) = &home {
            dirs.push(home.join(".local/bin"));
            dirs.push(home.join(".claude/local"));
            dirs.push(home.join(".npm-global/bin"));
            dirs.push(home.join(".bun/bin"));
        }
        dirs.push(PathBuf::from("/opt/homebrew/bin"));
        dirs.push(PathBuf::from("/usr/local/bin"));
        Finder {
            path_var: std::env::var_os("PATH"),
            dirs,
            login_shell: true,
        }
    }
}

impl Finder {
    /// Only these folders: no `PATH`, no login shell (tests).
    pub fn only(dirs: Vec<PathBuf>) -> Self {
        Finder {
            path_var: None,
            dirs,
            login_shell: false,
        }
    }

    /// The first `claude` that can be run.
    pub fn find(&self) -> Option<PathBuf> {
        let from_path = self
            .path_var
            .iter()
            .flat_map(std::env::split_paths)
            .collect::<Vec<_>>();
        from_path
            .iter()
            .chain(&self.dirs)
            .map(|dir| dir.join(CLAUDE))
            .find(|path| is_runnable(path))
            .or_else(|| self.login_shell.then(from_login_shell).flatten())
    }

    /// Finds `claude` and asks whether it is signed in. Blocks: run it off the UI thread
    /// (`Check::start`).
    pub fn status(&self) -> Status {
        match self.find() {
            None => Status::Missing,
            Some(path) => signed_in(&path),
        }
    }
}

/// Asks `claude auth status --json`, which says `"loggedIn": true` when signed in.
pub fn signed_in(claude: &Path) -> Status {
    signed_in_within(claude, TIMEOUT)
}

fn signed_in_within(claude: &Path, timeout: Duration) -> Status {
    let mut command = Command::new(claude);
    command.args(["auth", "status", "--json"]);
    let answer = match ask(command, None, timeout) {
        Ok(answer) => answer,
        Err(err) => return Status::Failed(claude.to_path_buf(), err.to_string()),
    };
    match serde_json::from_str::<serde_json::Value>(answer.said.trim()) {
        Ok(value) => match value.get("loggedIn").and_then(|v| v.as_bool()) {
            Some(true) => Status::Ready(claude.to_path_buf()),
            Some(false) => Status::SignedOut(claude.to_path_buf()),
            None => Status::Failed(claude.to_path_buf(), "no sign-in status".into()),
        },
        // Too old to know the question.
        Err(_) if answer.errors.contains("unknown option") => Status::Failed(
            claude.to_path_buf(),
            "this version is too old, update it".into(),
        ),
        // Signed out, some versions print an error and exit with a failure.
        Err(_) if !answer.success => Status::SignedOut(claude.to_path_buf()),
        Err(err) => Status::Failed(claude.to_path_buf(), err.to_string()),
    }
}

/// How long Claude Code, or a login shell, may take to answer.
pub(crate) const TIMEOUT: Duration = Duration::from_secs(15);

/// What a program printed, and whether it said it succeeded.
pub(crate) struct Answer {
    pub said: String,
    errors: String,
    success: bool,
}

/// Runs `command`, tells it `input` if there is any, and reads what it prints, for at most
/// `timeout`; then it is stopped. `input` is short: it has to fit in the pipe.
pub(crate) fn ask(
    mut command: Command,
    input: Option<&str>,
    timeout: Duration,
) -> io::Result<Answer> {
    let mut child = command
        .stdin(input.map_or_else(Stdio::null, |_| Stdio::piped()))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    if let (Some(mut stdin), Some(input)) = (child.stdin.take(), input) {
        // It may have ended already: then what it printed says why.
        let _ = stdin.write_all(input.as_bytes());
    }
    // Read on other threads, and never waited for past the end: something the program
    // left running may keep its output open.
    let read = |mut pipe: Box<dyn Read + Send>| {
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = pipe.read_to_end(&mut bytes);
            let _ = tx.send(String::from_utf8_lossy(&bytes).into_owned());
        });
        rx
    };
    let said = read(Box::new(child.stdout.take().expect("piped stdout")));
    let errors = read(Box::new(child.stderr.take().expect("piped stderr")));
    let end = Instant::now() + timeout;
    let left = || end.saturating_duration_since(Instant::now());
    let answer = (|| {
        let said = said.recv_timeout(left()).ok()?;
        let errors = errors.recv_timeout(left()).ok()?;
        loop {
            match child.try_wait() {
                Ok(Some(status)) => {
                    return Some(Answer {
                        said,
                        errors,
                        success: status.success(),
                    });
                }
                Ok(None) if !left().is_zero() => std::thread::sleep(Duration::from_millis(5)),
                _ => return None,
            }
        }
    })();
    answer.ok_or_else(|| {
        let _ = child.kill();
        let _ = child.wait();
        io::Error::new(io::ErrorKind::TimedOut, "it took too long")
    })
}

/// A check running on its own thread.
pub struct Check(Receiver<Status>);

impl Check {
    pub fn start(finder: Finder) -> Self {
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("ai-detect".into())
            .spawn(move || {
                let _ = tx.send(finder.status());
            })
            .expect("start the Claude Code check");
        Check(rx)
    }

    /// The answer, once there is one.
    pub fn poll(&self) -> Option<Status> {
        match self.0.try_recv() {
            Ok(status) => Some(status),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Status::Missing),
        }
    }
}

fn is_runnable(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        path.metadata()
            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        path.is_file()
    }
}

fn from_login_shell() -> Option<PathBuf> {
    let mut command = Command::new("/bin/zsh");
    command.args(["-lc", "command -v claude"]);
    let answer = ask(command, None, TIMEOUT).ok()?;
    let path = PathBuf::from(answer.said.trim());
    (path.is_absolute() && is_runnable(&path)).then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::fake_program;

    #[test]
    fn missing_when_no_folder_has_it() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            Finder::only(vec![dir.path().into()]).status(),
            Status::Missing
        );
    }

    #[test]
    fn a_file_that_cannot_run_is_not_found() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(CLAUDE), "not a program").unwrap();
        assert_eq!(Finder::only(vec![dir.path().into()]).find(), None);
    }

    #[test]
    fn found_in_a_later_folder() {
        let empty = tempfile::tempdir().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = fake_program(dir.path(), CLAUDE, r#"echo '{"loggedIn": true}'"#);
        let finder = Finder::only(vec![empty.path().into(), dir.path().into()]);
        assert_eq!(finder.find(), Some(path.clone()));
        assert_eq!(finder.status(), Status::Ready(path));
    }

    #[test]
    fn path_comes_before_the_usual_folders() {
        let first = tempfile::tempdir().unwrap();
        let second = tempfile::tempdir().unwrap();
        let on_path = fake_program(first.path(), CLAUDE, "true");
        fake_program(second.path(), CLAUDE, "true");
        let finder = Finder {
            path_var: Some(first.path().as_os_str().to_owned()),
            dirs: vec![second.path().into()],
            login_shell: false,
        };
        assert_eq!(finder.find(), Some(on_path));
    }

    #[test]
    fn signed_out() {
        let dir = tempfile::tempdir().unwrap();
        let path = fake_program(dir.path(), CLAUDE, r#"echo '{"loggedIn": false}'"#);
        assert_eq!(signed_in(&path), Status::SignedOut(path));
    }

    #[test]
    fn an_error_and_a_failure_count_as_signed_out() {
        let dir = tempfile::tempdir().unwrap();
        let path = fake_program(dir.path(), CLAUDE, "echo 'Not logged in' >&2; exit 1");
        assert_eq!(signed_in(&path), Status::SignedOut(path));
    }

    #[test]
    fn a_version_too_old_to_say_is_not_called_signed_out() {
        let dir = tempfile::tempdir().unwrap();
        let script = "echo \"error: unknown option '--json'\" >&2; exit 1";
        let path = fake_program(dir.path(), CLAUDE, script);
        assert!(matches!(signed_in(&path), Status::Failed(_, why) if why.contains("too old")));
    }

    #[test]
    fn a_claude_that_never_answers_is_given_up_on() {
        let dir = tempfile::tempdir().unwrap();
        let path = fake_program(dir.path(), CLAUDE, "exec sleep 60");
        let started = Instant::now();
        let status = signed_in_within(&path, Duration::from_millis(300));
        assert!(
            matches!(&status, Status::Failed(_, why) if why.contains("too long")),
            "{status:?}"
        );
        assert!(started.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn an_answer_without_a_status_fails() {
        let dir = tempfile::tempdir().unwrap();
        let path = fake_program(dir.path(), CLAUDE, "echo '{}'");
        assert!(matches!(signed_in(&path), Status::Failed(..)));
    }

    #[test]
    fn checks_off_the_calling_thread() {
        let dir = tempfile::tempdir().unwrap();
        let path = fake_program(dir.path(), CLAUDE, r#"echo '{"loggedIn": true}'"#);
        let check = Check::start(Finder::only(vec![dir.path().into()]));
        let status = loop {
            if let Some(status) = check.poll() {
                break status;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        assert_eq!(status, Status::Ready(path));
    }
}
