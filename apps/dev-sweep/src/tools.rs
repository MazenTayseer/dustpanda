//! What tools report about the space they keep, where their files alone don't say it:
//!
//! - Docker: everything is inside one disk image, so Docker itself says what its
//!   images, build cache, stopped containers and volumes take (`docker system df`).
//! - Xcode's simulators: their systems ("runtimes") live outside the home folder, and
//!   which simulators can still run only `xcrun simctl` knows.
//! - Ollama: a model is a manifest naming blobs that models share, so its size and
//!   what clearing it frees come from the manifests.
//!
//! Each finding is a `ToolItem`, cleared one of three ways (`How`): by moving files to
//! the Trash, by the tool's own command, or not at all (kept: volumes, simulators in
//! use), because it holds your data. A tool that isn't installed, isn't running or
//! doesn't answer in time adds nothing.

use crate::rules::{Cache, DOWNLOAD_AGAIN, Rows, Section};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, UNIX_EPOCH};
use sweep::scan::NodeKind;
use sweep::scan::scanner::ScannedEntry;

/// How a tool item is cleared.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum How {
    /// Its files go to the Trash (an Ollama model: its manifest and the blobs no other
    /// model uses).
    Trash(Vec<PathBuf>),
    /// The tool's own command, program first; nothing goes to the Trash.
    Command(Vec<String>),
    /// Tidybara Dev doesn't clear it: it holds your data.
    Kept,
}

/// One thing a tool reported: a row of the Tool caches tab.
#[derive(Clone, Debug)]
pub struct ToolItem {
    /// Where it is attached in the scan: a made-up path that is not absolute.
    pub key: PathBuf,
    /// Which tool and what kind of thing, and how it comes back.
    pub kind: &'static Cache,
    /// Its name in the list ("llama3.1:70b", "iOS 16.4 runtime").
    pub name: String,
    pub size: u64,
    /// When it was last used or changed, in seconds since 1970 (0 when unknown).
    pub modified: u64,
    pub how: How,
}

impl ToolItem {
    pub fn kept(&self) -> bool {
        self.how == How::Kept
    }

    /// The entry that stands for it in the scan.
    pub fn entry(&self) -> ScannedEntry {
        ScannedEntry {
            name: self.name.clone().into(),
            kind: NodeKind::Other,
            size: self.size,
            file_count: 0,
            modified: self.modified,
            flags: Default::default(),
            children: Vec::new(),
        }
    }
}

const fn kind(
    tool: &'static str,
    name: &'static str,
    regenerate: &'static str,
    section: Section,
    download: bool,
) -> Cache {
    Cache {
        tool,
        name,
        path: "",
        regenerate,
        section,
        rows: Rows::Whole,
        download,
    }
}

pub static DOCKER_IMAGES: Cache = kind(
    "Docker",
    "Images not in use",
    "Every image no container uses, tagged or not, goes. Downloaded again by the next docker pull or build",
    Section::Containers,
    false,
);
pub static DOCKER_BUILD_CACHE: Cache = kind(
    "Docker",
    "Build cache",
    "Rebuilt by the next docker build, which is slower the first time",
    Section::Containers,
    false,
);
pub static DOCKER_CONTAINERS: Cache = kind(
    "Docker",
    "Stopped containers",
    "Every stopped container goes, and it is not coming back: what changed inside them is lost; their images stay",
    Section::Containers,
    false,
);
pub static DOCKER_VOLUMES: Cache = kind(
    "Docker",
    "Volumes",
    "Volumes hold your data: databases, uploads, anything a container saved. Docker doesn't rebuild them, so Tidybara Dev doesn't clear them. To remove one yourself: docker volume rm <name>",
    Section::Containers,
    false,
);
pub static DOCKER_DISK: Cache = kind(
    "Docker",
    "Disk image",
    "Everything Docker keeps is inside this one file. Start Docker to see what is in it and clear the parts that come back.",
    Section::Containers,
    false,
);
pub static SIM_RUNTIME: Cache = kind(
    "Simulators",
    "Runtime",
    "Comes back by downloading it again in Xcode › Settings › Components",
    Section::Containers,
    true,
);
pub static SIM_UNAVAILABLE: Cache = kind(
    "Simulators",
    "Unavailable simulators",
    "Not coming back: they can't run any more, because their system is no longer installed",
    Section::Containers,
    false,
);
pub static SIM_IN_USE: Cache = kind(
    "Simulators",
    "Simulators in use",
    "These hold the apps and data you installed on your simulators, and the systems they run. Tidybara Dev doesn't clear them; Xcode's Devices window does, one by one.",
    Section::Containers,
    false,
);
pub static OLLAMA_MODEL: Cache = kind("Ollama", "Model", DOWNLOAD_AGAIN, Section::Models, true);
pub static OLLAMA_SHARED: Cache = kind(
    "Ollama",
    "Shared by several models",
    "Parts used by more than one model. They are freed when the last model that uses them is cleared.",
    Section::Models,
    false,
);

/// Everything the tools report, for the home folder `home`. Runs the tools, so it takes
/// a moment; stops early when `cancel` is set.
pub fn probe(home: &Path, cancel: &AtomicBool) -> Vec<ToolItem> {
    let mut items = Vec::new();
    items.extend(docker(home));
    if !cancel.load(Ordering::Relaxed) {
        items.extend(simulators(home));
    }
    if !cancel.load(Ordering::Relaxed) {
        items.extend(ollama(&home.join(".ollama/models")));
    }
    items
}

/// Whose command clears a kind of item: the simulators' is Xcode's.
pub fn owner(kind: &Cache) -> &'static str {
    if kind.tool == "Simulators" {
        "Xcode"
    } else {
        kind.tool
    }
}

// ---------------------------------------------------------------------------- running

/// How long a tool may take to answer.
const TIMEOUT: Duration = Duration::from_secs(10);

/// The first of `places` that is a program.
pub fn find_program(places: &[PathBuf]) -> Option<PathBuf> {
    places.iter().find(|p| p.is_file()).cloned()
}

/// Runs `program` with `args` (no shell) and returns what it printed, if it finished in
/// time and said it succeeded.
pub fn run(program: &Path, args: &[&str]) -> Option<String> {
    execute(program, args, TIMEOUT).ok()
}

/// How long a tool may take to clear what it keeps (pruning images can take a while).
const CLEAR_TIMEOUT: Duration = Duration::from_secs(600);

/// Clears an item with its tool's own command. Only `How::Command` is run; the error
/// is what the tool said went wrong.
pub fn clear(how: &How) -> Result<(), String> {
    let How::Command(args) = how else {
        return Err("This item isn't cleared with a command.".into());
    };
    let (program, args) = args.split_first().ok_or("There is no command.")?;
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    execute(Path::new(program), &args, CLEAR_TIMEOUT).map(|_| ())
}

/// Docker's own socket on this Mac.
const DOCKER_SOCKET: &str = ".docker/run/docker.sock";

/// Keeps Docker's commands on this Mac's Docker Desktop. Left alone they go wherever
/// Docker's settings point, which may be a server: clearing would then remove its
/// containers and images. `DOCKER_HOST` wins over the context chosen in its settings.
fn this_mac_only(command: &mut Command) {
    let socket = std::env::var_os("HOME")
        .map(|home| Path::new(&home).join(DOCKER_SOCKET))
        .filter(|socket| socket.exists())
        .unwrap_or_else(|| PathBuf::from("/var/run/docker.sock"));
    command
        .env("DOCKER_HOST", format!("unix://{}", socket.display()))
        .env_remove("DOCKER_CONTEXT");
}

/// Runs `program` with `args`, no shell, for at most `timeout`: what it printed, or
/// what it said went wrong.
fn execute(program: &Path, args: &[&str], timeout: Duration) -> Result<String, String> {
    let name = program
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let mut command = Command::new(program);
    this_mac_only(&mut command);
    let mut child = command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Couldn't run {name}: {e}"))?;
    // Read on other threads, so a lot of output can't fill a pipe and stall it.
    let read = |pipe: Option<Box<dyn std::io::Read + Send>>| {
        std::thread::spawn(move || {
            let mut out = String::new();
            if let Some(mut pipe) = pipe {
                let _ = pipe.read_to_string(&mut out);
            }
            out
        })
    };
    let stdout = read(child.stdout.take().map(|p| Box::new(p) as _));
    let stderr = read(child.stderr.take().map(|p| Box::new(p) as _));
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => {
                return Ok(stdout.join().unwrap_or_default());
            }
            Ok(Some(_)) => {
                let said = stderr.join().unwrap_or_default();
                let said = said.trim();
                return Err(if said.is_empty() {
                    format!("{name} couldn't finish.")
                } else {
                    said.to_string()
                });
            }
            Ok(None) if started.elapsed() > timeout => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("{name} took too long, so it was stopped."));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(e) => return Err(format!("Couldn't run {name}: {e}")),
        }
    }
}

/// When `path` last changed, in seconds since 1970 (0 when unknown).
fn modified(path: &Path) -> u64 {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs())
}

/// The space `path` takes on disk (a disk image is mostly empty: not its length).
fn allocated(path: &Path) -> u64 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        std::fs::metadata(path).map_or(0, |m| m.blocks() * 512)
    }
    #[cfg(not(unix))]
    {
        std::fs::metadata(path).map_or(0, |m| m.len())
    }
}

fn key(tool: &str, name: &str) -> PathBuf {
    PathBuf::from(format!("tool/{tool}/{name}"))
}

// ---------------------------------------------------------------------------- Docker

/// Where Docker Desktop keeps everything.
const DOCKER_DISK_PATH: &str = "Library/Containers/com.docker.docker/Data/vms/0/data/Docker.raw";

fn docker(home: &Path) -> Vec<ToolItem> {
    let disk = home.join(DOCKER_DISK_PATH);
    if !disk.exists() {
        return Vec::new();
    }
    let program = find_program(&[
        PathBuf::from("/usr/local/bin/docker"),
        PathBuf::from("/opt/homebrew/bin/docker"),
        home.join(".docker/bin/docker"),
        PathBuf::from("/Applications/Docker.app/Contents/Resources/bin/docker"),
    ]);
    let used = modified(&disk);
    let report = program.as_deref().and_then(|docker| {
        run(docker, &["system", "df", "--format", "{{json .}}"])
            .map(|out| (docker.to_string_lossy().into_owned(), out))
    });
    match report {
        Some((docker, out)) => docker_items(&docker, &parse_docker_df(&out), used),
        // Not installed where we look, or not running: only its disk image is known.
        None => vec![ToolItem {
            key: key("docker", "disk"),
            kind: &DOCKER_DISK,
            name: "Disk image".into(),
            size: allocated(&disk),
            modified: used,
            how: How::Kept,
        }],
    }
}

/// One line of `docker system df`: what kind of thing, its size and what can be freed.
#[derive(Debug, PartialEq)]
pub struct DockerUsage {
    pub kind: String,
    pub size: u64,
    pub reclaimable: u64,
}

/// Reads `docker system df --format '{{json .}}'`: one JSON object a line.
pub fn parse_docker_df(text: &str) -> Vec<DockerUsage> {
    text.lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter_map(|v| {
            Some(DockerUsage {
                kind: v.get("Type")?.as_str()?.to_string(),
                size: human_size(v.get("Size")?.as_str()?)?,
                reclaimable: human_size(v.get("Reclaimable")?.as_str()?)?,
            })
        })
        .collect()
}

/// A size as Docker prints it ("1.234GB", "512.3kB", "0B", "3.2GB (40%)"): powers of
/// 1000.
pub fn human_size(text: &str) -> Option<u64> {
    let text = text.split_whitespace().next()?;
    let split = text.find(|c: char| c.is_ascii_alphabetic())?;
    let (number, unit) = text.split_at(split);
    let number: f64 = number.parse().ok()?;
    let scale = match unit {
        "B" => 1.0,
        "kB" | "KB" => 1e3,
        "MB" => 1e6,
        "GB" => 1e9,
        "TB" => 1e12,
        "PB" => 1e15,
        _ => return None,
    };
    Some((number * scale).round() as u64)
}

/// The rows Docker's usage makes: what can be cleared, with the command that clears
/// it, and the volumes, kept.
pub fn docker_items(docker: &str, usage: &[DockerUsage], used: u64) -> Vec<ToolItem> {
    let command = |args: &[&str]| {
        How::Command(
            std::iter::once(docker)
                .chain(args.iter().copied())
                .map(String::from)
                .collect(),
        )
    };
    let mut items = Vec::new();
    for u in usage {
        let (kind, size, how) = match u.kind.as_str() {
            "Images" => (
                &DOCKER_IMAGES,
                u.reclaimable,
                command(&["image", "prune", "-a", "-f"]),
            ),
            "Build Cache" => (
                &DOCKER_BUILD_CACHE,
                u.reclaimable,
                command(&["builder", "prune", "-a", "-f"]),
            ),
            "Containers" => (
                &DOCKER_CONTAINERS,
                u.reclaimable,
                command(&["container", "prune", "-f"]),
            ),
            "Local Volumes" => (&DOCKER_VOLUMES, u.size, How::Kept),
            _ => continue,
        };
        if size == 0 {
            continue;
        }
        items.push(ToolItem {
            key: key("docker", kind.name),
            kind,
            name: kind.name.into(),
            size,
            modified: used,
            how,
        });
    }
    items
}

// ---------------------------------------------------------------------------- Simulators

fn simulators(home: &Path) -> Vec<ToolItem> {
    // Only with Xcode itself: without it, xcrun may offer to install the command line
    // tools in a window of its own.
    if !home.join("Library/Developer/CoreSimulator").is_dir() {
        return Vec::new();
    }
    let xcode_select = Path::new("/usr/bin/xcode-select");
    let Some(developer) = run(xcode_select, &["-p"]) else {
        return Vec::new();
    };
    if !developer.trim().ends_with(".app/Contents/Developer") {
        return Vec::new();
    }
    let xcrun = Path::new("/usr/bin/xcrun");
    let runtimes = run(xcrun, &["simctl", "runtime", "list", "-j"]).unwrap_or_default();
    let Some(devices) = run(xcrun, &["simctl", "list", "devices", "-j"]) else {
        return Vec::new();
    };
    simulator_items(&runtimes, &devices)
}

/// The rows Xcode's simulators make, from `xcrun simctl runtime list -j` and
/// `xcrun simctl list devices -j`: each runtime no simulator uses (cleared by
/// `simctl runtime delete`), the simulators that can't run any more (`simctl delete
/// unavailable`), and what is in use, kept.
pub fn simulator_items(runtimes: &str, devices: &str) -> Vec<ToolItem> {
    let runtimes: Value = serde_json::from_str(runtimes).unwrap_or(Value::Null);
    let devices: Value = serde_json::from_str(devices).unwrap_or(Value::Null);
    let by_runtime = devices
        .get("devices")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();

    let (mut unavailable, mut unavailable_count) = (0u64, 0usize);
    let mut in_use: u64 = 0;
    let mut used_runtimes: HashMap<String, usize> = HashMap::new();
    for (runtime, list) in &by_runtime {
        for device in list.as_array().into_iter().flatten() {
            let size = device
                .get("dataPathSize")
                .and_then(Value::as_u64)
                .unwrap_or(0);
            if device.get("isAvailable").and_then(Value::as_bool) == Some(false) {
                unavailable += size;
                unavailable_count += 1;
            } else {
                in_use += size;
                *used_runtimes.entry(runtime.clone()).or_default() += 1;
            }
        }
    }

    let mut items = Vec::new();
    for runtime in runtimes.as_object().into_iter().flat_map(|m| m.values()) {
        let text = |field: &str| runtime.get(field).and_then(Value::as_str).unwrap_or("");
        let size = runtime
            .get("sizeBytes")
            .and_then(Value::as_u64)
            .unwrap_or(0);
        // One that came with Xcode can't be deleted on its own.
        if runtime.get("deletable").and_then(Value::as_bool) != Some(true) || size == 0 {
            continue;
        }
        if used_runtimes.contains_key(text("runtimeIdentifier")) {
            in_use += size;
            continue;
        }
        let name = format!(
            "{} {} runtime",
            platform_name(text("platformIdentifier")),
            text("version")
        );
        let id = text("identifier");
        if id.is_empty() {
            continue;
        }
        items.push(ToolItem {
            key: key("simulators", &format!("runtime-{id}")),
            kind: &SIM_RUNTIME,
            name,
            size,
            modified: iso_seconds(text("lastUsedAt")),
            how: How::Command(
                ["/usr/bin/xcrun", "simctl", "runtime", "delete", id]
                    .map(String::from)
                    .to_vec(),
            ),
        });
    }
    if unavailable_count > 0 {
        items.push(ToolItem {
            key: key("simulators", "unavailable"),
            kind: &SIM_UNAVAILABLE,
            name: SIM_UNAVAILABLE.name.into(),
            size: unavailable,
            modified: 0,
            how: How::Command(
                ["/usr/bin/xcrun", "simctl", "delete", "unavailable"]
                    .map(String::from)
                    .to_vec(),
            ),
        });
    }
    if in_use > 0 {
        items.push(ToolItem {
            key: key("simulators", "in-use"),
            kind: &SIM_IN_USE,
            name: SIM_IN_USE.name.into(),
            size: in_use,
            modified: 0,
            how: How::Kept,
        });
    }
    items
}

/// "com.apple.platform.iphonesimulator" is "iOS".
fn platform_name(id: &str) -> &'static str {
    match id.rsplit('.').next().unwrap_or("") {
        "iphonesimulator" => "iOS",
        "watchsimulator" => "watchOS",
        "appletvsimulator" => "tvOS",
        "xrsimulator" => "visionOS",
        _ => "Simulator",
    }
}

/// "2024-06-20T10:00:00Z" (or with a fraction of a second) in seconds since 1970; 0 when
/// it doesn't read.
pub fn iso_seconds(text: &str) -> u64 {
    let num = |range: std::ops::Range<usize>| text.get(range).and_then(|s| s.parse::<i64>().ok());
    let (Some(y), Some(m), Some(d), Some(hh), Some(mm), Some(ss)) = (
        num(0..4),
        num(5..7),
        num(8..10),
        num(11..13),
        num(14..16),
        num(17..19),
    ) else {
        return 0;
    };
    // Days since 1970 by the civil-from-days formula (Howard Hinnant's).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    u64::try_from(days * 86_400 + hh * 3600 + mm * 60 + ss).unwrap_or(0)
}

// ---------------------------------------------------------------------------- Ollama

/// Ollama's models in `models` (`~/.ollama/models`): a row per model, sized by the
/// blobs only it uses, which go to the Trash with its manifest; and the blobs shared
/// by several models, kept until the last of them goes.
pub fn ollama(models: &Path) -> Vec<ToolItem> {
    let manifests = models.join("manifests");
    // manifests/<host>/<namespace>/<model>/<tag>
    let mut found: Vec<(String, PathBuf, Vec<String>)> = Vec::new();
    for host in dirs(&manifests) {
        for namespace in dirs(&host) {
            for model in dirs(&namespace) {
                for tag in files(&model) {
                    // Which blobs a manifest we can't read uses is unknown, so no model
                    // could say which blobs are its own: leave it to the folder as a whole.
                    let Some(manifest) = std::fs::read_to_string(&tag)
                        .ok()
                        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
                    else {
                        return Vec::new();
                    };
                    let digests: Vec<String> = manifest
                        .get("layers")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .chain(manifest.get("config"))
                        .filter_map(|l| l.get("digest")?.as_str().map(String::from))
                        .collect();
                    let name = ollama_name(&host, &namespace, &model, &tag);
                    found.push((name, tag, digests));
                }
            }
        }
    }
    let mut uses: HashMap<&str, usize> = HashMap::new();
    for (_, _, digests) in &found {
        for d in digests {
            *uses.entry(d).or_default() += 1;
        }
    }
    let blob = |digest: &str| models.join("blobs").join(digest.replace(':', "-"));

    let mut items = Vec::new();
    for (name, manifest, digests) in &found {
        // A digest names a blob in the blobs folder and nothing else; a model with one
        // that doesn't read as such is left alone.
        if !digests.iter().all(|d| is_digest(d)) {
            continue;
        }
        let own: Vec<PathBuf> = digests
            .iter()
            .filter(|d| uses[d.as_str()] == 1)
            .map(|d| blob(d))
            .filter(|p| p.exists())
            .collect();
        let size = own.iter().map(|p| allocated(p)).sum::<u64>() + allocated(manifest);
        let mut paths = vec![manifest.clone()];
        paths.extend(own);
        items.push(ToolItem {
            key: key("ollama", name),
            kind: &OLLAMA_MODEL,
            name: name.clone(),
            size,
            modified: modified(manifest),
            how: How::Trash(paths),
        });
    }
    let shared: u64 = uses
        .iter()
        .filter(|&(d, &n)| n > 1 && is_digest(d))
        .map(|(d, _)| allocated(&blob(d)))
        .sum();
    if shared > 0 {
        items.push(ToolItem {
            key: key("ollama", "shared"),
            kind: &OLLAMA_SHARED,
            name: OLLAMA_SHARED.name.into(),
            size: shared,
            modified: 0,
            how: How::Kept,
        });
    }
    items
}

/// "sha256:" and hex digits: a blob's name, which can't lead out of the blobs folder.
fn is_digest(digest: &str) -> bool {
    digest
        .strip_prefix("sha256:")
        .is_some_and(|hex| !hex.is_empty() && hex.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// A model's name as `ollama list` shows it: "llama3.1:70b" from the default library,
/// "someone/model:tag" from another namespace, with the host when it isn't Ollama's.
fn ollama_name(host: &Path, namespace: &Path, model: &Path, tag: &Path) -> String {
    let part = |p: &Path| {
        p.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    let (host, namespace, model, tag) = (part(host), part(namespace), part(model), part(tag));
    match (host.as_str(), namespace.as_str()) {
        ("registry.ollama.ai", "library") => format!("{model}:{tag}"),
        ("registry.ollama.ai", _) => format!("{namespace}/{model}:{tag}"),
        _ => format!("{host}/{namespace}/{model}:{tag}"),
    }
}

fn entries(dir: &Path, want_dir: bool) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            e.file_type()
                .is_ok_and(|t| t.is_dir() == want_dir && !t.is_symlink())
        })
        .map(|e| e.path())
        .filter(|p| {
            !p.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with('.'))
        })
        .collect();
    found.sort();
    found
}

fn dirs(dir: &Path) -> Vec<PathBuf> {
    entries(dir, true)
}

fn files(dir: &Path) -> Vec<PathBuf> {
    entries(dir, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn docker_sizes_read_as_docker_prints_them() {
        assert_eq!(human_size("0B"), Some(0));
        assert_eq!(human_size("512.3kB"), Some(512_300));
        assert_eq!(human_size("1.234GB"), Some(1_234_000_000));
        assert_eq!(human_size("3.2GB (40%)"), Some(3_200_000_000));
        assert_eq!(human_size("12MB"), Some(12_000_000));
        assert_eq!(human_size("lots"), None);
    }

    /// What `docker system df --format '{{json .}}'` prints.
    const DOCKER_DF: &str = r#"{"Active":"2","Reclaimable":"12.8GB (85%)","Size":"15.06GB","TotalCount":"14","Type":"Images"}
{"Active":"1","Reclaimable":"1.7GB (94%)","Size":"1.81GB","TotalCount":"6","Type":"Containers"}
{"Active":"3","Reclaimable":"120MB (1%)","Size":"8.3GB","TotalCount":"6","Type":"Local Volumes"}
{"Active":"0","Reclaimable":"6.9GB","Size":"6.9GB","TotalCount":"212","Type":"Build Cache"}
"#;

    #[test]
    fn docker_clears_images_build_cache_and_containers_and_keeps_volumes() {
        let items = docker_items("/usr/local/bin/docker", &parse_docker_df(DOCKER_DF), 7);
        let row = |name: &str| items.iter().find(|i| i.name == name).unwrap();
        let images = row("Images not in use");
        assert_eq!(images.size, 12_800_000_000);
        assert_eq!(
            images.how,
            How::Command(
                ["/usr/local/bin/docker", "image", "prune", "-a", "-f"]
                    .map(String::from)
                    .to_vec()
            )
        );
        assert_eq!(row("Build cache").size, 6_900_000_000);
        assert_eq!(row("Stopped containers").size, 1_700_000_000);
        // The prune commands take all of them, not only the oldest: the rows say so.
        assert!(
            images
                .kind
                .regenerate
                .starts_with("Every image no container uses")
        );
        assert!(
            row("Stopped containers")
                .kind
                .regenerate
                .starts_with("Every stopped container goes")
        );
        // Volumes count all their size and are kept: they hold your data.
        let volumes = row("Volumes");
        assert_eq!(volumes.size, 8_300_000_000);
        assert!(volumes.kept());
        assert!(
            items
                .iter()
                .all(|i| !i.key.is_absolute() && i.modified == 7)
        );
    }

    #[test]
    fn nothing_to_free_is_no_row() {
        let usage = parse_docker_df(
            r#"{"Reclaimable":"0B (0%)","Size":"2GB","Type":"Images"}
{"Reclaimable":"0B","Size":"0B","Type":"Local Volumes"}"#,
        );
        assert!(docker_items("docker", &usage, 0).is_empty());
    }

    const RUNTIMES: &str = r#"{
  "AAA": {"build":"20E247","deletable":true,"identifier":"AAA","lastUsedAt":"2024-06-20T10:00:00Z",
          "platformIdentifier":"com.apple.platform.iphonesimulator",
          "runtimeIdentifier":"com.apple.CoreSimulator.SimRuntime.iOS-16-4","sizeBytes":7100000000,
          "state":"Ready","version":"16.4"},
  "BBB": {"build":"21F79","deletable":true,"identifier":"BBB",
          "platformIdentifier":"com.apple.platform.iphonesimulator",
          "runtimeIdentifier":"com.apple.CoreSimulator.SimRuntime.iOS-17-5","sizeBytes":7600000000,
          "state":"Ready","version":"17.5"},
  "CCC": {"build":"21S364","deletable":false,"identifier":"CCC",
          "platformIdentifier":"com.apple.platform.watchsimulator",
          "runtimeIdentifier":"com.apple.CoreSimulator.SimRuntime.watchOS-10-2","sizeBytes":3000000000,
          "state":"Ready","version":"10.2"}
}"#;

    const DEVICES: &str = r#"{"devices": {
  "com.apple.CoreSimulator.SimRuntime.iOS-17-5": [
    {"name":"iPhone 15","udid":"1","isAvailable":true,"dataPathSize":2000000000,"state":"Shutdown"},
    {"name":"iPad Air","udid":"2","isAvailable":true,"dataPathSize":1000000000,"state":"Shutdown"}
  ],
  "com.apple.CoreSimulator.SimRuntime.iOS-15-0": [
    {"name":"iPhone 13","udid":"3","isAvailable":false,"dataPathSize":2300000000,
     "availabilityError":"runtime profile not found"}
  ]
}}"#;

    #[test]
    fn only_unused_runtimes_and_simulators_that_cant_run_are_cleared() {
        let items = simulator_items(RUNTIMES, DEVICES);
        let row = |name: &str| items.iter().find(|i| i.name == name);
        let old = row("iOS 16.4 runtime").expect("an unused runtime");
        assert_eq!(old.size, 7_100_000_000);
        assert_eq!(old.modified, 1_718_877_600);
        assert_eq!(
            old.how,
            How::Command(
                ["/usr/bin/xcrun", "simctl", "runtime", "delete", "AAA"]
                    .map(String::from)
                    .to_vec()
            )
        );
        assert!(old.kind.download);
        // A runtime simulators use is kept with them; one that came with Xcode is left out.
        assert!(row("iOS 17.5 runtime").is_none());
        assert!(row("watchOS 10.2 runtime").is_none());
        let gone = row("Unavailable simulators").unwrap();
        assert_eq!(gone.size, 2_300_000_000);
        let kept = row("Simulators in use").unwrap();
        assert!(kept.kept());
        assert_eq!(kept.size, 7_600_000_000 + 3_000_000_000);
    }

    #[test]
    fn no_xcode_answer_is_no_rows() {
        assert!(simulator_items("", "").is_empty());
        assert!(simulator_items("{}", r#"{"devices":{}}"#).is_empty());
    }

    #[test]
    fn iso_dates() {
        assert_eq!(iso_seconds("1970-01-01T00:00:00Z"), 0);
        assert_eq!(iso_seconds("2024-06-20T10:00:00Z"), 1_718_877_600);
        assert_eq!(iso_seconds("2024-06-20T10:00:00.123Z"), 1_718_877_600);
        assert_eq!(iso_seconds(""), 0);
    }

    fn manifest(dir: &Path, path: &str, digests: &[&str]) {
        let layers: Vec<String> = digests
            .iter()
            .map(|d| format!(r#"{{"digest":"{d}","size":1}}"#))
            .collect();
        let path = dir.join("manifests").join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, format!(r#"{{"layers":[{}]}}"#, layers.join(","))).unwrap();
    }

    #[test]
    fn ollama_models_are_sized_by_what_clearing_them_frees() {
        let dir = tempfile::tempdir().unwrap();
        let models = dir.path();
        std::fs::create_dir_all(models.join("blobs")).unwrap();
        for (blob, size) in [
            ("sha256-b16", 400_000),
            ("sha256-5a11", 100_000),
            ("sha256-5ead", 50_000),
        ] {
            std::fs::write(models.join("blobs").join(blob), vec![1u8; size]).unwrap();
        }
        manifest(
            models,
            "registry.ollama.ai/library/llama3.1/70b",
            &["sha256:b16", "sha256:5ead"],
        );
        manifest(
            models,
            "registry.ollama.ai/someone/coder/7b",
            &["sha256:5a11", "sha256:5ead"],
        );
        let items = ollama(models);
        let row = |name: &str| items.iter().find(|i| i.name == name).unwrap();

        let llama = row("llama3.1:70b");
        assert!(
            llama.size >= 400_000 && llama.size < 450_000,
            "{}",
            llama.size
        );
        let How::Trash(paths) = &llama.how else {
            panic!("goes to the Trash")
        };
        assert!(paths.contains(&models.join("blobs/sha256-b16")));
        assert!(!paths.iter().any(|p| p.ends_with("sha256-5ead")));
        assert!(paths.contains(&models.join("manifests/registry.ollama.ai/library/llama3.1/70b")));

        assert!(row("someone/coder:7b").size >= 100_000);
        let shared = row("Shared by several models");
        assert!(shared.kept() && shared.size >= 50_000);
    }

    #[test]
    fn a_manifest_never_points_outside_the_blobs() {
        let dir = tempfile::tempdir().unwrap();
        let models = dir.path().join("models");
        std::fs::create_dir_all(models.join("blobs")).unwrap();
        std::fs::write(dir.path().join("precious.txt"), b"mine").unwrap();
        std::fs::write(models.join("blobs/sha256-abc123"), b"model").unwrap();
        manifest(
            &models,
            "registry.ollama.ai/library/evil/latest",
            &["sha256:../../precious.txt"],
        );
        manifest(
            &models,
            "registry.ollama.ai/library/fine/latest",
            &["sha256:abc123"],
        );
        let items = ollama(&models);
        for item in &items {
            if let How::Trash(paths) = &item.how {
                for path in paths {
                    assert!(path.starts_with(&models), "{} is outside", path.display());
                    assert!(!path.ends_with("precious.txt"));
                }
            }
        }
        // The model with a strange manifest is left out; the rest are fine.
        assert!(items.iter().any(|i| i.name == "fine:latest"));
        assert!(!items.iter().any(|i| i.name == "evil:latest"));
    }

    #[test]
    fn an_unreadable_manifest_leaves_the_models_to_the_folder_as_a_whole() {
        let dir = tempfile::tempdir().unwrap();
        let models = dir.path();
        std::fs::create_dir_all(models.join("blobs")).unwrap();
        std::fs::write(models.join("blobs/sha256-aa"), b"shared?").unwrap();
        manifest(
            models,
            "registry.ollama.ai/library/one/latest",
            &["sha256:aa"],
        );
        let broken = models.join("manifests/registry.ollama.ai/library/two/latest");
        std::fs::create_dir_all(broken.parent().unwrap()).unwrap();
        std::fs::write(broken, b"{ not json").unwrap();
        // Which blobs "two" uses is unknown, so no model can say what is only its own.
        assert!(ollama(models).is_empty());
    }

    #[test]
    fn clearing_runs_the_command_and_says_why_it_failed() {
        let command = |args: &[&str]| How::Command(args.iter().map(|a| a.to_string()).collect());
        assert_eq!(
            clear(&command(&["/usr/bin/true", "image", "prune"])),
            Ok(())
        );
        let failed = clear(&command(&[
            "/bin/sh",
            "-c",
            "echo Docker is not running >&2; exit 1",
        ]));
        assert_eq!(failed, Err("Docker is not running".to_string()));
        assert!(clear(&command(&["/no/such/program"])).is_err());
        // Only a command is run here: what is kept, or goes to the Trash, is not.
        assert!(clear(&How::Kept).is_err());
        assert!(clear(&How::Trash(vec![])).is_err());
    }

    #[test]
    fn no_ollama_is_no_rows() {
        assert!(ollama(Path::new("/nowhere/at/all")).is_empty());
    }

    /// Whatever server Docker is set to use, reading and clearing stay on this Mac.
    #[test]
    fn docker_is_only_ever_this_macs() {
        let mut command = Command::new("docker");
        command.env("DOCKER_CONTEXT", "production");
        this_mac_only(&mut command);
        let set: std::collections::HashMap<_, _> = command.get_envs().collect();
        let host = set[std::ffi::OsStr::new("DOCKER_HOST")].unwrap();
        assert!(host.to_string_lossy().starts_with("unix:///"));
        assert_eq!(set[std::ffi::OsStr::new("DOCKER_CONTEXT")], None);
        // And every command is run with it.
        let said = run(
            Path::new("/bin/sh"),
            &["-c", "echo $DOCKER_HOST $DOCKER_CONTEXT"],
        );
        assert!(said.unwrap().starts_with("unix:///"));
    }

    #[test]
    fn a_missing_program_answers_nothing() {
        assert_eq!(find_program(&[PathBuf::from("/nowhere/docker")]), None);
        assert_eq!(run(Path::new("/nowhere/docker"), &[]), None);
        assert_eq!(
            run(Path::new("/bin/echo"), &["hi"]).as_deref(),
            Some("hi\n")
        );
        assert_eq!(run(Path::new("/usr/bin/false"), &[]), None);
    }
}
