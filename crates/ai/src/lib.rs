//! The Tidybara apps' AI helper, without its window (that is `flows::helper`).
//!
//! The helper runs on the person's own Claude Code: the `claude` program they installed
//! and signed in to. Tidybara never holds a key and makes no network calls itself.
//!
//! - `detect`    finding `claude` and whether it is signed in
//! - `session`   a conversation with it, one JSON message per line
//! - `snapshot`  what it may know about a scan, in a file only its user can read
//! - `mcp`       the read-only tools it gets, served by the app itself
//!
//! Every part that starts a program does its waiting on its own thread and is read
//! with a non-blocking `poll`, so the window never waits on Claude Code.

pub mod detect;
pub mod mcp;
pub mod session;
pub mod snapshot;

/// Fake programs for tests: shell scripts standing in for `claude`.
#[doc(hidden)]
pub mod testing {
    use std::path::{Path, PathBuf};

    /// Writes an executable shell script `name` in `dir` running `body`.
    pub fn fake_program(dir: &Path, name: &str, body: &str) -> PathBuf {
        let path = dir.join(name);
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        path
    }
}
