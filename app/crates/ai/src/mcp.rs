//! The tools Claude Code gets: a small MCP server over stdin and stdout (JSON-RPC, one
//! message per line). The app starts it by running itself with `FLAG <snapshot>`;
//! every app's `main` calls `run_from_args` first.
//!
//! The tools only read the snapshot. `propose_cleanup` changes nothing either: the app
//! sees the call in Claude Code's output and shows it as a suggestion, which reaches
//! Cleanup only when the person adds it.

use crate::snapshot::{Item, Snapshot};
use serde_json::{Value, json};
use std::io::{self, BufRead, Write};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// The argument that makes an app run as this server.
pub const FLAG: &str = "--tidybara-mcp";
/// The server's name in the MCP config; its tools are `mcp__tidybara__<tool>`.
pub const SERVER: &str = "tidybara";
/// The tools, by name.
pub const TOOLS: [&str; 4] = ["overview", "biggest", "item", "propose_cleanup"];
/// The tool whose calls become suggestions.
pub const PROPOSE: &str = "propose_cleanup";

/// A tool's full name, as Claude Code calls it.
pub fn full_name(tool: &str) -> String {
    format!("mcp__{SERVER}__{tool}")
}

/// The tool a full name stands for, if it is one of these.
pub fn tool_of(full: &str) -> Option<&str> {
    full.strip_prefix(&format!("mcp__{SERVER}__"))
        .filter(|tool| TOOLS.contains(tool))
}

/// Serves on stdin and stdout when the app was started with `FLAG <snapshot>`, and
/// returns the exit code; None when it wasn't (the app starts as usual).
pub fn run_from_args() -> Option<i32> {
    let mut args = std::env::args_os().skip(1);
    if args.next()? != FLAG {
        return None;
    }
    let Some(snapshot) = args.next() else {
        eprintln!("{FLAG} needs the snapshot's path");
        return Some(2);
    };
    let stdin = io::stdin();
    let stdout = io::stdout();
    match serve(Path::new(&snapshot), stdin.lock(), stdout.lock()) {
        Ok(()) => Some(0),
        Err(err) => {
            eprintln!("{err}");
            Some(1)
        }
    }
}

/// Answers each request in `input` until it ends.
pub fn serve(snapshot: &Path, input: impl BufRead, mut output: impl Write) -> io::Result<()> {
    for line in input.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(request) => handle(snapshot, &request),
            Err(err) => Some(error(Value::Null, -32700, &format!("Not JSON: {err}"))),
        };
        if let Some(reply) = reply {
            writeln!(output, "{reply}")?;
            output.flush()?;
        }
    }
    Ok(())
}

/// The answer to one request; None for a notification.
pub fn handle(snapshot: &Path, request: &Value) -> Option<Value> {
    let id = request.get("id")?.clone();
    let method = request["method"].as_str().unwrap_or_default();
    let result = match method {
        "initialize" => json!({
            "protocolVersion": request["params"]["protocolVersion"]
                .as_str()
                .unwrap_or("2025-06-18"),
            "capabilities": { "tools": {} },
            "serverInfo": { "name": SERVER, "version": env!("CARGO_PKG_VERSION") },
        }),
        "ping" => json!({}),
        "tools/list" => json!({ "tools": tool_list() }),
        "tools/call" => {
            let name = request["params"]["name"].as_str().unwrap_or_default();
            if !TOOLS.contains(&name) {
                return Some(error(id, -32602, &format!("Unknown tool: {name}")));
            }
            let args = &request["params"]["arguments"];
            match Snapshot::read(snapshot) {
                Ok(snapshot) => match call(&snapshot, name, args, now()) {
                    Ok(text) => json!({ "content": [{ "type": "text", "text": text }] }),
                    Err(text) => json!({
                        "content": [{ "type": "text", "text": text }],
                        "isError": true,
                    }),
                },
                Err(err) => json!({
                    "content": [{ "type": "text", "text": format!("The scan can't be read: {err}") }],
                    "isError": true,
                }),
            }
        }
        _ => return Some(error(id, -32601, &format!("Unknown method: {method}"))),
    };
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

fn error(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn tool_list() -> Value {
    json!([
        {
            "name": "overview",
            "description": "What was scanned: the folder, its total size and file count, what is already in Cleanup, and the biggest items at the top (directly inside it, or scanned apart from it). Start here.",
            "inputSchema": { "type": "object", "properties": {} },
        },
        {
            "name": "biggest",
            "description": "The biggest files and folders, biggest first, optionally only those inside a folder or only files or only folders.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "under": { "type": "string", "description": "Only items inside this folder (a full path)." },
                    "kind": { "type": "string", "enum": ["any", "file", "folder"] },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 100, "default": 20 },
                    "offset": { "type": "integer", "minimum": 0, "default": 0 },
                },
            },
        },
        {
            "name": "item",
            "description": "One file or folder by its full path: size, file count, age, the app's note, and the biggest items directly inside it. Works for what the person pointed at too, even outside the scan (outside_the_scan).",
            "inputSchema": {
                "type": "object",
                "properties": { "path": { "type": "string" } },
                "required": ["path"],
            },
        },
        {
            "name": PROPOSE,
            "description": "Suggest items for the person to clear. They are shown as a list the person can tick and add to Cleanup; nothing is moved or deleted. Only suggest items from the scan (never one outside_the_scan), by full path, each with a short reason.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "items": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "properties": {
                                "path": { "type": "string" },
                                "reason": { "type": "string" },
                            },
                            "required": ["path", "reason"],
                        },
                    },
                },
                "required": ["items"],
            },
        },
    ])
}

/// Runs a tool on the snapshot: its text answer, or why it couldn't.
pub fn call(snapshot: &Snapshot, tool: &str, args: &Value, now: u64) -> Result<String, String> {
    let describe = |item: &Item| describe(snapshot, item, now);
    let value = match tool {
        "overview" => json!({
            "app": snapshot.app,
            "scanned": snapshot.scope,
            "root": snapshot.root,
            "size": size_text(snapshot.total_size),
            "bytes": snapshot.total_size,
            "files": snapshot.total_files,
            "in_cleanup": snapshot.in_cleanup,
            "biggest_inside": snapshot
                .tops()
                .into_iter()
                .take(15)
                .map(describe)
                .collect::<Vec<_>>(),
            "note": truncated_note(snapshot),
        }),
        "biggest" => {
            let under = args["under"].as_str();
            let kind = args["kind"].as_str().unwrap_or("any");
            let limit = args["limit"].as_u64().unwrap_or(20).clamp(1, 100) as usize;
            let offset = args["offset"].as_u64().unwrap_or(0) as usize;
            let mut items: Vec<&Item> = snapshot
                .items
                .iter()
                .filter(|item| item.path != snapshot.root)
                .filter(|item| under.is_none_or(|under| Snapshot::is_under(&item.path, under)))
                .filter(|item| match kind {
                    "file" => !item.folder,
                    "folder" => item.folder,
                    _ => true,
                })
                .collect();
            items.sort_by_key(|item| std::cmp::Reverse(item.size));
            let total = items.len();
            json!({
                "items": items.into_iter().skip(offset).take(limit).map(describe).collect::<Vec<_>>(),
                "matching": total,
                "note": truncated_note(snapshot),
            })
        }
        "item" => {
            let path = args["path"].as_str().ok_or("Give the item's full path.")?;
            let item = snapshot.item(path).ok_or_else(|| {
                format!("{path} isn't in the scan, or is too small to be listed.")
            })?;
            let mut value = describe(item);
            value["biggest_inside"] = snapshot
                .children(&item.path)
                .into_iter()
                .take(20)
                .map(describe)
                .collect();
            value
        }
        PROPOSE => {
            let items = args["items"].as_array().ok_or("Give a list of items.")?;
            let (found, missing): (Vec<&str>, Vec<&str>) = items
                .iter()
                .filter_map(|item| item["path"].as_str())
                .partition(|path| snapshot.scanned_item(path).is_some());
            if found.is_empty() {
                return Err("None of these are in the scan; nothing was shown.".into());
            }
            let total: u64 = found
                .iter()
                .filter_map(|path| snapshot.scanned_item(path))
                .map(|item| item.size)
                .sum();
            json!({
                "shown": found.len(),
                "size": size_text(total),
                "not_in_the_scan": missing,
                "next": "The person sees these as suggestions and decides what to add to Cleanup. Nothing has been moved or deleted. Don't repeat the list; say in a sentence what they are.",
            })
        }
        _ => return Err(format!("Unknown tool: {tool}")),
    };
    Ok(value.to_string())
}

fn describe(snapshot: &Snapshot, item: &Item, now: u64) -> Value {
    let mut value = json!({
        "path": item.path,
        "kind": if item.folder { "folder" } else { "file" },
        "size": size_text(item.size),
        "bytes": item.size,
    });
    if item.folder {
        value["files"] = item.files.into();
    }
    if item.modified > 0 && now >= item.modified {
        value["changed_days_ago"] = ((now - item.modified) / 86_400).into();
    }
    if let Some(note) = &item.note {
        value["note"] = note.clone().into();
    }
    if item.outside {
        value["outside_the_scan"] = true.into();
    }
    if snapshot.in_cleanup.iter().any(|p| p == &item.path) {
        value["in_cleanup"] = true.into();
    }
    value
}

fn truncated_note(snapshot: &Snapshot) -> Value {
    if snapshot.truncated {
        format!(
            "Only the {} biggest items are listed; smaller ones aren't.",
            snapshot.items.len()
        )
        .into()
    } else {
        Value::Null
    }
}

/// A size as the Finder writes it (1000 bytes to the KB).
pub fn size_text(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["KB", "MB", "GB", "TB", "PB"];
    if bytes < 1000 {
        return format!("{bytes} bytes");
    }
    let mut size = bytes as f64;
    let mut unit = "";
    for next in UNITS {
        size /= 1000.0;
        unit = next;
        if size < 1000.0 {
            break;
        }
    }
    if size < 10.0 {
        format!("{size:.1} {unit}")
    } else {
        format!("{size:.0} {unit}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snapshot::Item;

    fn sample() -> Snapshot {
        let item = |path: &str, size, folder| Item {
            path: path.into(),
            size,
            files: 1,
            modified: 0,
            folder,
            ..Default::default()
        };
        Snapshot {
            app: "Tidybara Disk".into(),
            scope: "the scanned folder".into(),
            root: "/home".into(),
            total_size: 100_000_000,
            total_files: 4,
            in_cleanup: vec!["/home/Downloads".into()],
            items: vec![
                item("/home", 100_000_000, true),
                item("/home/Movies", 60_000_000, true),
                item("/home/Movies/big.mov", 50_000_000, false),
                item("/home/Downloads", 30_000_000, true),
                item("/home/Movies/small.mov", 10_000_000, false),
            ],
            truncated: true,
            ..Default::default()
        }
    }

    fn rpc(snapshot: &Path, requests: &[Value]) -> Vec<Value> {
        let input: String = requests.iter().map(|r| format!("{r}\n")).collect();
        let mut output = Vec::new();
        serve(snapshot, input.as_bytes(), &mut output).unwrap();
        String::from_utf8(output)
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    #[test]
    fn answers_initialize_list_and_call() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("s.json");
        sample().write(&path).unwrap();
        let replies = rpc(
            &path,
            &[
                json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}),
                json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
                json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}),
                json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"overview","arguments":{}}}),
                json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"delete","arguments":{}}}),
                json!({"jsonrpc":"2.0","id":5,"method":"resources/list"}),
            ],
        );
        assert_eq!(replies.len(), 5, "the notification gets no answer");
        assert_eq!(replies[0]["result"]["protocolVersion"], "2025-06-18");
        assert_eq!(replies[0]["result"]["serverInfo"]["name"], "tidybara");
        let names: Vec<_> = replies[1]["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, TOOLS);
        let text = replies[2]["result"]["content"][0]["text"].as_str().unwrap();
        assert!(
            text.contains("/home/Movies") && text.contains("60 MB"),
            "{text}"
        );
        assert_eq!(replies[3]["error"]["code"], -32602);
        assert_eq!(replies[4]["error"]["code"], -32601);
    }

    #[test]
    fn a_missing_snapshot_is_an_error_answer() {
        let replies = rpc(
            Path::new("/nonexistent/s.json"),
            &[json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"overview"}})],
        );
        assert_eq!(replies[0]["result"]["isError"], true);
    }

    #[test]
    fn biggest_filters_and_pages() {
        let snapshot = sample();
        let text = call(&snapshot, "biggest", &json!({"kind":"file"}), 0).unwrap();
        let value: Value = serde_json::from_str(&text).unwrap();
        let paths: Vec<_> = value["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["path"].as_str().unwrap())
            .collect();
        assert_eq!(paths, ["/home/Movies/big.mov", "/home/Movies/small.mov"]);
        assert!(
            value["note"]
                .as_str()
                .unwrap()
                .contains("Only the 5 biggest")
        );

        let text = call(
            &snapshot,
            "biggest",
            &json!({"under":"/home/Movies","limit":1,"offset":1}),
            0,
        )
        .unwrap();
        let value: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(value["matching"], 3);
        assert_eq!(value["items"][0]["path"], "/home/Movies/big.mov");
    }

    #[test]
    fn item_tells_its_age_and_what_is_inside() {
        let mut snapshot = sample();
        snapshot.items[1].modified = 1_000_000;
        let text = call(
            &snapshot,
            "item",
            &json!({"path":"/home/Movies"}),
            1_000_000 + 3 * 86_400,
        )
        .unwrap();
        let value: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(value["changed_days_ago"], 3);
        assert_eq!(value["biggest_inside"][0]["path"], "/home/Movies/big.mov");
        let text = call(&snapshot, "item", &json!({"path":"/home/Downloads"}), 0).unwrap();
        assert!(text.contains("\"in_cleanup\":true"));
        assert!(call(&snapshot, "item", &json!({"path":"/etc"}), 0).is_err());
    }

    #[test]
    fn proposals_outside_the_scan_are_left_out() {
        let snapshot = sample();
        let text = call(
            &snapshot,
            PROPOSE,
            &json!({"items":[
                {"path":"/home/Movies/big.mov","reason":"old"},
                {"path":"/etc/passwd","reason":"?"}
            ]}),
            0,
        )
        .unwrap();
        let value: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(value["shown"], 1);
        assert_eq!(value["not_in_the_scan"][0], "/etc/passwd");
        assert!(
            call(
                &snapshot,
                PROPOSE,
                &json!({"items":[{"path":"/etc","reason":""}]}),
                0
            )
            .is_err()
        );
    }

    #[test]
    fn items_the_person_pointed_at_can_be_looked_at_but_not_proposed() {
        let mut snapshot = sample();
        snapshot.referenced = vec![
            Item {
                path: "/elsewhere/Archive".into(),
                size: 7_000_000,
                folder: true,
                outside: true,
                ..Default::default()
            },
            Item {
                path: "/elsewhere/Archive/old.zip".into(),
                size: 5_000_000,
                outside: true,
                ..Default::default()
            },
            // Too small to be among the biggest, but pointed at.
            Item {
                path: "/home/Movies/tiny.txt".into(),
                size: 10,
                ..Default::default()
            },
        ];
        let text = call(&snapshot, "item", &json!({"path":"/elsewhere/Archive"}), 0).unwrap();
        let value: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(value["outside_the_scan"], true);
        assert_eq!(
            value["biggest_inside"][0]["path"],
            "/elsewhere/Archive/old.zip"
        );
        assert!(
            call(
                &snapshot,
                "item",
                &json!({"path":"/home/Movies/tiny.txt"}),
                0
            )
            .is_ok()
        );

        let text = call(
            &snapshot,
            PROPOSE,
            &json!({"items":[
                {"path":"/home/Movies/tiny.txt","reason":"small"},
                {"path":"/elsewhere/Archive","reason":"old"}
            ]}),
            0,
        )
        .unwrap();
        let value: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(value["shown"], 1);
        assert_eq!(value["not_in_the_scan"][0], "/elsewhere/Archive");
    }

    #[test]
    fn names_and_sizes() {
        assert_eq!(full_name("item"), "mcp__tidybara__item");
        assert_eq!(tool_of("mcp__tidybara__biggest"), Some("biggest"));
        assert_eq!(tool_of("mcp__tidybara__rm"), None);
        assert_eq!(tool_of("Bash"), None);
        assert_eq!(size_text(999), "999 bytes");
        assert_eq!(size_text(1_500), "1.5 KB");
        assert_eq!(size_text(60_000_000), "60 MB");
        assert_eq!(size_text(2_300_000_000_000), "2.3 TB");
    }
}
