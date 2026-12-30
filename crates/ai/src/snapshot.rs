//! What the helper may know about a scan: the biggest items with their sizes, dates and
//! notes. The app writes it to a file only its user can read; the MCP server
//! (`mcp`) reads it for every question, so a new scan is seen without restarting.
//! Nothing inside the files is ever in it.

use serde::{Deserialize, Serialize};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// The most items a snapshot lists; smaller ones are left out (`truncated`).
pub const MAX_ITEMS: usize = 2000;

/// A scan, as the helper sees it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    /// Which app took it ("Dustpanda Disk").
    pub app: String,
    /// What the scan covers, in the app's words ("the scanned folder").
    pub scope: String,
    /// The scanned folder.
    pub root: String,
    pub total_size: u64,
    pub total_files: u64,
    /// Paths already in Cleanup.
    pub in_cleanup: Vec<String>,
    /// The biggest items, biggest first. A folder comes before what is in it.
    pub items: Vec<Item>,
    /// Smaller items were left out.
    pub truncated: bool,
    /// What the person pointed at in their questions, with the biggest items directly
    /// inside: items of the scan too small to be listed, and files and folders outside
    /// it (`outside`).
    #[serde(default)]
    pub referenced: Vec<Item>,
    /// Free space on the disk the scan is on, and how much that disk holds.
    #[serde(default)]
    pub free: Option<(u64, u64)>,
    /// Folders the scan couldn't open: what is in them isn't counted.
    #[serde(default)]
    pub unreadable: u64,
    /// The whole scan's files by type, biggest first.
    #[serde(default)]
    pub types: Vec<TypeTotal>,
}

/// All files of one type.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TypeTotal {
    /// One of `TYPES`.
    pub file_type: String,
    pub size: u64,
    pub files: u64,
}

/// The types of files, as the helper names them.
pub const TYPES: [&str; 9] = [
    "image", "video", "audio", "document", "archive", "code", "app", "data", "other",
];

/// One file or folder.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub path: String,
    pub size: u64,
    pub files: u64,
    /// Last change, in seconds since 1970 (0 when unknown).
    pub modified: u64,
    pub folder: bool,
    /// What the app knows about it (Dustpanda Dev: how it comes back).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Not in the scan: the person pointed at it, and Dustpanda measured it apart.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub outside: bool,
    /// A file's type, one of `TYPES`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_type: Option<String>,
    /// Why it can't go to Cleanup.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocked: Option<String>,
    /// What to know before clearing it ("asks for your password").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warning: Option<String>,
    /// Clearing it skips the Trash.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub for_good: bool,
    /// The item that goes in its place (Dustpanda Apps: a file an app keeps stands for
    /// the app).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goes_as: Option<String>,
    /// Its size with everything that goes with it, when that is more than itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size_with_all: Option<u64>,
    /// When the app was last opened, in seconds since 1970 (0: no record of it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opened: Option<u64>,
}

impl Item {
    /// What clearing it frees.
    pub fn cleared_size(&self) -> u64 {
        self.size_with_all.unwrap_or(self.size)
    }
}

impl Snapshot {
    /// Writes it to `path`, readable by its owner only, replacing what was there
    /// in one step.
    pub fn write(&self, path: &Path) -> io::Result<()> {
        let json = serde_json::to_vec(self).map_err(io::Error::other)?;
        let partial = path.with_extension("partial");
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&partial)?;
        file.write_all(&json)?;
        file.sync_all()?;
        std::fs::rename(&partial, path)
    }

    pub fn read(path: &Path) -> io::Result<Snapshot> {
        let bytes = std::fs::read(path)?;
        serde_json::from_slice(&bytes).map_err(io::Error::other)
    }

    /// Every item: the scan's biggest, then what the person pointed at.
    fn all(&self) -> impl Iterator<Item = &Item> {
        self.items.iter().chain(&self.referenced)
    }

    /// The item at `path`, listed or pointed at.
    pub fn item(&self, path: &str) -> Option<&Item> {
        let path = trim(path);
        self.all().find(|item| item.path == path)
    }

    /// The item at `path` when it is in the scan (not measured apart).
    pub fn scanned_item(&self, path: &str) -> Option<&Item> {
        let path = trim(path);
        self.all().find(|item| item.path == path && !item.outside)
    }

    /// The items directly inside `path`, biggest first.
    pub fn children(&self, path: &str) -> Vec<&Item> {
        let path = trim(path);
        let mut seen = std::collections::HashSet::new();
        let mut children: Vec<&Item> = self
            .all()
            .filter(|item| Path::new(&item.path).parent() == Some(Path::new(path)))
            .filter(|item| seen.insert(item.path.as_str()))
            .collect();
        children.sort_by_key(|item| std::cmp::Reverse(item.size));
        children
    }

    /// What is directly inside the scanned folder, and the folders scanned apart from it
    /// (those whose folder isn't listed), biggest first.
    pub fn tops(&self) -> Vec<&Item> {
        let paths: std::collections::HashSet<&str> =
            self.items.iter().map(|item| item.path.as_str()).collect();
        let root = Path::new(trim(&self.root));
        let mut tops: Vec<&Item> = self
            .items
            .iter()
            .filter(|item| item.path != self.root)
            .filter(|item| match Path::new(&item.path).parent() {
                Some(parent) => {
                    parent == root || !paths.contains(parent.to_str().unwrap_or_default())
                }
                None => false,
            })
            .collect();
        tops.sort_by_key(|item| std::cmp::Reverse(item.size));
        tops
    }

    /// Whether `path` is `under` or inside it.
    pub fn is_under(path: &str, under: &str) -> bool {
        Path::new(path).starts_with(trim(under))
    }
}

/// Which of `paths` aren't inside another of them.
pub fn outermost<'a>(paths: impl IntoIterator<Item = &'a Path>) -> Vec<bool> {
    let paths: Vec<&Path> = paths.into_iter().collect();
    let all: std::collections::HashSet<&Path> = paths.iter().copied().collect();
    paths
        .iter()
        .map(|path| !path.ancestors().skip(1).any(|folder| all.contains(folder)))
        .collect()
}

/// A path without a slash at its end ("/" stays).
fn trim(path: &str) -> &str {
    match path.trim_end_matches('/') {
        "" if path.starts_with('/') => "/",
        trimmed => trimmed,
    }
}

/// Where the helper keeps its files for one run of the app: a folder only its user can
/// open, removed when the app quits.
pub struct Workspace {
    dir: PathBuf,
}

impl Workspace {
    /// Makes `dir` (and empties it if an earlier run left it behind).
    pub fn create(dir: PathBuf) -> io::Result<Workspace> {
        let _ = std::fs::remove_dir_all(&dir);
        let mut builder = std::fs::DirBuilder::new();
        builder.recursive(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(&dir)?;
        Ok(Workspace { dir })
    }

    /// The folder Claude Code runs in: empty, so there is nothing around it to read.
    pub fn cwd(&self) -> PathBuf {
        self.dir.join("cwd")
    }

    pub fn snapshot(&self) -> PathBuf {
        self.dir.join("snapshot.json")
    }

    /// Writes the MCP config that starts `program args… <snapshot>` as the server
    /// "dustpanda", and returns its path.
    pub fn mcp_config(&self, program: &Path, args: &[&str]) -> io::Result<PathBuf> {
        std::fs::create_dir_all(self.cwd())?;
        let mut all: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        all.push(self.snapshot().to_string_lossy().into_owned());
        let config = serde_json::json!({
            "mcpServers": {
                crate::mcp::SERVER: {
                    "type": "stdio",
                    "command": program,
                    "args": all,
                }
            }
        });
        let path = self.dir.join("mcp.json");
        std::fs::write(&path, config.to_string())?;
        Ok(path)
    }
}

/// What every helper folder's name starts with, before the run's process id.
pub const PREFIX: &str = "dustpanda-ai-";

/// Removes the folders in `parent` that runs which have ended left behind (a crash or a
/// force quit skips the cleanup on quitting). Folders of runs still going are kept.
pub fn remove_stale(parent: &Path) {
    let Ok(entries) = std::fs::read_dir(parent) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(pid) = name
            .to_str()
            .and_then(|name| name.strip_prefix(PREFIX))
            .and_then(|rest| rest.split('-').next())
            .and_then(|pid| pid.parse::<u32>().ok())
        else {
            continue;
        };
        if pid != std::process::id() && !running(pid) {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// Whether a process with this id is running (and is this user's).
fn running(pid: u32) -> bool {
    std::process::Command::new("/bin/kill")
        .args(["-0", &pid.to_string()])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) fn sample() -> Snapshot {
        let item = |path: &str, size, folder| Item {
            path: path.into(),
            size,
            files: 1,
            modified: 0,
            folder,
            ..Default::default()
        };
        Snapshot {
            app: "Dustpanda Disk".into(),
            scope: "the scanned folder".into(),
            root: "/home".into(),
            total_size: 100,
            total_files: 4,
            in_cleanup: vec![],
            items: vec![
                item("/home/Movies", 60, true),
                item("/home/Movies/big.mov", 50, false),
                item("/home/Downloads", 30, true),
                item("/home/Movies/small.mov", 10, false),
            ],
            truncated: false,
            ..Default::default()
        }
    }

    #[test]
    fn writes_and_reads_back_for_its_owner_only() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("s.json");
        sample().write(&path).unwrap();
        assert_eq!(Snapshot::read(&path).unwrap(), sample());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
    }

    #[test]
    fn finds_items_and_their_children() {
        let snapshot = sample();
        assert_eq!(snapshot.item("/home/Movies/").unwrap().size, 60);
        let children: Vec<_> = snapshot
            .children("/home/Movies")
            .iter()
            .map(|i| i.path.as_str())
            .collect();
        assert_eq!(children, ["/home/Movies/big.mov", "/home/Movies/small.mov"]);
        assert!(Snapshot::is_under("/home/Movies/big.mov", "/home/Movies/"));
        let mut attached = snapshot.clone();
        attached.items.push(Item {
            path: "/elsewhere/.npm".into(),
            size: 40,
            ..Default::default()
        });
        let tops: Vec<_> = attached.tops().iter().map(|i| i.path.as_str()).collect();
        assert_eq!(tops, ["/home/Movies", "/elsewhere/.npm", "/home/Downloads"]);
        assert!(!Snapshot::is_under("/home/MoviesOld", "/home/Movies"));
    }

    #[test]
    fn what_is_inside_another_isnt_outermost() {
        let paths = ["/a/b", "/a", "/ab", "/c/d"].map(Path::new);
        assert_eq!(outermost(paths), [false, true, true, true]);
    }

    /// A file written by an earlier version still reads.
    #[test]
    fn missing_facts_are_left_empty() {
        let json = r#"{"app":"","scope":"","root":"/","total_size":0,"total_files":0,
            "in_cleanup":[],"items":[{"path":"/a","size":1,"files":1,"modified":0,"folder":false}],
            "truncated":false}"#;
        let snapshot: Snapshot = serde_json::from_str(json).unwrap();
        assert_eq!(snapshot.free, None);
        assert_eq!(snapshot.items[0].cleared_size(), 1);
    }

    #[test]
    fn folders_left_by_runs_that_ended_are_removed() {
        let parent = tempfile::tempdir().unwrap();
        // No process has an id this high on macOS or Linux.
        let ended = parent.path().join(format!("{PREFIX}99999999-0"));
        let mine = parent
            .path()
            .join(format!("{PREFIX}{}-3", std::process::id()));
        let other = parent.path().join("dustpanda-notes");
        for dir in [&ended, &mine, &other] {
            std::fs::create_dir_all(dir.join("cwd")).unwrap();
        }
        remove_stale(parent.path());
        assert!(!ended.exists());
        assert!(mine.exists() && other.exists());
    }

    #[test]
    fn the_workspace_is_removed_when_dropped() {
        let parent = tempfile::tempdir().unwrap();
        let dir = parent.path().join("dustpanda-ai");
        let workspace = Workspace::create(dir.clone()).unwrap();
        let config = workspace
            .mcp_config(Path::new("/Applications/Dustpanda"), &["--dustpanda-mcp"])
            .unwrap();
        let text = std::fs::read_to_string(config).unwrap();
        assert!(text.contains("--dustpanda-mcp"));
        assert!(text.contains("snapshot.json"));
        assert!(workspace.cwd().is_dir());
        drop(workspace);
        assert!(!dir.exists());
    }
}
