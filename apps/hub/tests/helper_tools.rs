//! Claude Code starts the app itself to use the AI helper's tools (`ai::mcp`).

use std::io::Write;
use std::process::{Command, Stdio};

/// The app answers as a tool server and ends with its input, instead of opening a window.
#[test]
fn the_app_serves_the_helpers_tools_instead_of_opening() {
    let dir = tempfile::tempdir().unwrap();
    let snapshot = dir.path().join("snapshot.json");
    let mut child = Command::new(env!("CARGO_BIN_EXE_hub"))
        .arg(ai::mcp::FLAG)
        .arg(&snapshot)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let question = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#;
    let mut stdin = child.stdin.take().unwrap();
    writeln!(stdin, "{question}").unwrap();
    drop(stdin);
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let said = String::from_utf8_lossy(&output.stdout);
    for tool in ai::mcp::TOOLS {
        assert!(said.contains(tool), "{tool} missing: {said}");
    }
}
