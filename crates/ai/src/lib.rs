//! The Dustpanda apps' AI helper, without its window (that is `flows::helper`).
//!
//! The helper runs on the person's own Claude Code: the `claude` program they installed
//! and signed in to. Dustpanda never holds a key, and only Claude Code goes online.
//!
//! - `detect`    finding `claude` and whether it is signed in
//! - `session`   a conversation with it, one JSON message per line
//! - `model`     which models it can answer with
//! - `snapshot`  what it may know about a scan, in a file only its user can read
//! - `offer`     which of its suggestions the person is shown
//! - `mcp`       the read-only tools it gets, served by the app itself
//!
//! Every part that starts a program does its waiting on its own thread and is read
//! with a non-blocking `poll`, so the window never waits on Claude Code.

pub mod detect;
pub mod effort;
pub mod mcp;
pub mod model;
pub mod offer;
pub mod session;
pub mod snapshot;

/// Fake programs for tests: shell scripts standing in for `claude`.
#[doc(hidden)]
pub mod testing {
    use std::path::{Path, PathBuf};
    use std::process::Command;

    /// Writes an executable shell script `name` in `dir` running `body`.
    ///
    /// Another program writes it: Linux won't start a file that is open for writing, and
    /// a program that another test starts meanwhile would hold a file opened here open.
    pub fn fake_program(dir: &Path, name: &str, body: &str) -> PathBuf {
        let path = dir.join(name);
        let written = Command::new("/bin/sh")
            .args(["-c", r#"printf '%s' "$1" > "$2" && chmod 755 "$2""#, "sh"])
            .arg(format!("#!/bin/sh\n{body}\n"))
            .arg(&path)
            .status()
            .unwrap();
        assert!(written.success(), "could not write {}", path.display());
        path
    }

    /// A `claude` that is signed in and answers every message with `lines` (stream-json)
    /// and a finished result.
    pub fn answering_with(lines: &[String]) -> String {
        let mut body = String::from(
            "case \"$1\" in auth) echo '{\"loggedIn\": true}'; exit 0;; esac\n\
             while read line; do\ncat <<'DUSTPANDA_END'\n",
        );
        for line in lines {
            body.push_str(line);
            body.push('\n');
        }
        body.push_str(r#"{"type":"result","subtype":"success","is_error":false,"result":""}"#);
        body.push_str("\nDUSTPANDA_END\ndone");
        body
    }

    /// A stream line in which Claude Code suggests `items` (path, reason), all safe, for
    /// Cleanup.
    pub fn proposing(items: &[(&Path, &str)]) -> String {
        let items: Vec<_> = items
            .iter()
            .map(|(path, reason)| serde_json::json!({"path": path, "reason": reason, "safety": "safe"}))
            .collect();
        serde_json::json!({
            "type": "assistant",
            "message": {"content": [{
                "type": "tool_use",
                "id": "t1",
                "name": crate::mcp::full_name(crate::mcp::PROPOSE),
                "input": {"items": items},
            }]},
        })
        .to_string()
    }
}
