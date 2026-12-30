//! What the person points the helper at: items of the scan, and files and folders
//! anywhere else, which Dustpanda measures apart (names, sizes and dates only, like the scan).

use ai::snapshot::Item;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use sweep::scan::scanner::{self, Progress, ScanError, ScanOptions, ScannedEntry};
use sweep::scan::{NodeId, NodeKind, Tree};

use super::scan::Fingerprint;
use crate::Picks;

/// How many items inside a pointed-at folder the helper is told about.
const INSIDE: usize = 20;

/// How long something outside the scan is measured before Dustpanda settles for what it has
/// counted (a whole disk would take minutes).
pub(crate) const MEASURE_LIMIT: Duration = Duration::from_secs(20);

/// Held while something is measured: one at a time, since a measuring uses every core.
static MEASURING: Mutex<()> = Mutex::new(());

/// A file or folder the person pointed at.
pub(crate) struct Reference {
    pub path: PathBuf,
    pub name: String,
    pub folder: bool,
    pub measure: Measure,
}

/// What Dustpanda knows of its size.
pub(crate) enum Measure {
    /// It is in the scan, this big.
    Scan(u64),
    /// Outside the scan, still being measured.
    Measuring(Measuring),
    /// Outside the scan: it and the biggest items directly inside it. Partial (true)
    /// when time ran out: then only it, at least this big.
    Measured(Vec<Item>, bool),
    /// Outside the scan, and it couldn't be read.
    Failed(String),
}

/// A measuring under way on its own thread; stopped when dropped.
pub(crate) struct Measuring {
    result: Receiver<Result<(Vec<Item>, bool), String>>,
    cancel: Arc<AtomicBool>,
    progress: Arc<Progress>,
}

impl Drop for Measuring {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

impl Reference {
    /// `path`, an item of `tree` when it is in it; otherwise measured apart, starting now.
    pub fn new(path: PathBuf, tree: &Tree) -> Reference {
        if let Some(id) = tree.find(&path) {
            let node = tree.node(id);
            return Reference {
                name: tree.name(id),
                folder: node.kind == NodeKind::Dir,
                measure: Measure::Scan(node.size),
                path,
            };
        }
        let name = name_of(&path);
        let cancel = Arc::new(AtomicBool::new(false));
        let progress = Arc::new(Progress::default());
        let (send, result) = mpsc::channel();
        let (at, stop, counted) = (path.clone(), cancel.clone(), progress.clone());
        std::thread::spawn(move || {
            let _turn = MEASURING.lock().unwrap_or_else(PoisonError::into_inner);
            if stop.load(Ordering::Relaxed) {
                return;
            }
            let deadline = Instant::now() + MEASURE_LIMIT;
            let _ = send.send(measure(&at, &stop, &counted, deadline));
        });
        Reference {
            path,
            name,
            // Known once measured (asking the disk here could stall the window).
            folder: false,
            measure: Measure::Measuring(Measuring {
                result,
                cancel,
                progress,
            }),
        }
    }

    /// What the person has open in the app, as the app names and sizes it. None while that
    /// is all of the scan.
    pub fn open(picks: &Picks<'_>) -> Option<Reference> {
        let Picks { tree, marks, .. } = *picks;
        let id = picks
            .open
            .filter(|&id| id != Tree::ROOT && tree.contains(id))?;
        let node = tree.node(id);
        (!node.flags.hidden_space).then(|| Reference {
            path: tree.path(id),
            name: crate::name_of(marks, tree, id),
            folder: node.kind == NodeKind::Dir,
            measure: Measure::Scan(crate::size_of(marks, tree, id)),
        })
    }

    /// The same reference again, for another question, when nothing is left to measure.
    pub fn again(&self) -> Option<Reference> {
        let measure = match &self.measure {
            Measure::Scan(size) => Measure::Scan(*size),
            Measure::Measured(items, partial) => Measure::Measured(items.clone(), *partial),
            _ => return None,
        };
        Some(Reference {
            path: self.path.clone(),
            name: self.name.clone(),
            folder: self.folder,
            measure,
        })
    }

    /// Picks up a finished measuring; true when it changed.
    pub fn poll(&mut self) -> bool {
        let Measure::Measuring(measuring) = &self.measure else {
            return false;
        };
        self.measure = match measuring.result.try_recv() {
            Ok(Ok((items, partial))) => {
                self.folder = items.first().is_some_and(|item| item.folder);
                Measure::Measured(items, partial)
            }
            Ok(Err(why)) => Measure::Failed(why),
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => Measure::Failed("it stopped".into()),
        };
        true
    }

    pub fn is_measuring(&self) -> bool {
        matches!(self.measure, Measure::Measuring(_))
    }

    /// How much has been counted while it is measured (0 while it waits its turn).
    pub fn so_far(&self) -> Option<u64> {
        match &self.measure {
            Measure::Measuring(measuring) => Some(measuring.progress.bytes.load(Ordering::Relaxed)),
            _ => None,
        }
    }

    /// Whether time ran out measuring it, so its size is only a floor.
    #[cfg(test)]
    pub fn partial(&self) -> bool {
        matches!(self.measure, Measure::Measured(_, true))
    }

    #[cfg(test)]
    pub fn outside(&self) -> bool {
        !matches!(self.measure, Measure::Scan(_))
    }

    /// Its size, once known.
    pub fn size(&self) -> Option<u64> {
        match &self.measure {
            Measure::Scan(size) => Some(*size),
            Measure::Measured(items, _) => items.first().map(|item| item.size),
            _ => None,
        }
    }

    /// The line Claude Code reads for it at the top of the question.
    pub fn line(&self) -> String {
        let kind = if self.folder { "folder" } else { "file" };
        match &self.measure {
            Measure::Scan(_) => format!("- {} ({kind})", self.path.display()),
            Measure::Failed(why) => format!(
                "- {} ({kind}, outside the scan; Dustpanda couldn't read it: {why})",
                self.path.display()
            ),
            Measure::Measured(items, true) => format!(
                "- {} ({kind}, outside the scan; at least {}: Dustpanda stopped measuring \
                 after {} seconds)",
                self.path.display(),
                ai::mcp::size_text(items.first().map_or(0, |item| item.size)),
                MEASURE_LIMIT.as_secs()
            ),
            _ => format!("- {} ({kind}, outside the scan)", self.path.display()),
        }
    }

    /// What the snapshot lists for it: it and the biggest items directly inside.
    pub fn items(&self, tree: &Tree, item: impl Fn(NodeId) -> Item) -> Vec<Item> {
        match &self.measure {
            Measure::Measured(items, _) => items.clone(),
            Measure::Scan(_) => match tree.find(&self.path) {
                Some(id) => std::iter::once(id)
                    .chain(tree.node(id).children.iter().copied().take(INSIDE))
                    .map(item)
                    .collect(),
                None => Vec::new(),
            },
            _ => Vec::new(),
        }
    }
}

/// The paths in Claude's answers that the app's map can open.
#[derive(Default)]
pub(crate) struct Links {
    /// The scan and the answers these were found for.
    found_for: Option<(Fingerprint, usize)>,
    found: HashMap<String, NodeId>,
}

impl Links {
    /// Finds the links in `answers` again when they or the scan changed.
    pub fn update<'a>(
        &mut self,
        picks: &Picks<'_>,
        answers: impl Iterator<Item = &'a str> + Clone,
    ) {
        let written = answers.clone().map(str::len).sum();
        let now = Some((Fingerprint::of(picks), written));
        if self.found_for == now {
            return;
        }
        self.found_for = now;
        let home = std::env::var_os("HOME").map(PathBuf::from);
        self.found = answers
            .flat_map(kit::widgets::code_in)
            .filter_map(|code| Some((code.to_owned(), opens(picks, code, home.as_deref())?)))
            .collect();
    }

    /// The item `code` opens, when it is a link.
    pub fn get(&self, code: &str) -> Option<NodeId> {
        self.found.get(code).copied()
    }
}

/// What the app's map opens for `code`, when that is the full path (or one from ~) of
/// something in the scan.
fn opens(picks: &Picks<'_>, code: &str, home: Option<&Path>) -> Option<NodeId> {
    let path = match code.strip_prefix('~') {
        Some(rest) => home?.join(rest.strip_prefix('/')?),
        None => PathBuf::from(code),
    };
    if !path.is_absolute() {
        return None;
    }
    let id = picks.tree.find(&path)?;
    let hidden = picks.tree.node(id).flags.hidden_space;
    (!hidden).then(|| picks.marks.opens(id)).flatten()
}

/// The question as Claude Code gets it: what the person has open and points at, then what
/// they asked.
pub(crate) fn question(text: &str, open: Option<&Reference>, refs: &[Reference]) -> String {
    let asked = pointing(text, refs);
    match open {
        Some(open) => format!("The person has this open:\n{}\n\n{asked}", open.line()),
        None => asked,
    }
}

fn pointing(text: &str, refs: &[Reference]) -> String {
    if refs.is_empty() {
        return text.to_owned();
    }
    let lines: Vec<String> = refs.iter().map(Reference::line).collect();
    let asked = if text.is_empty() {
        "What are these, and are they safe to clear?"
    } else {
        text
    };
    format!("The person points at:\n{}\n\n{asked}", lines.join("\n"))
}

fn name_of(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string_lossy().into_owned())
}

/// Measures `path` as a scan would: it and the biggest items directly inside it, counting
/// into `progress`. Past `deadline` it stops and settles for what it counted (true: a
/// partial measure, without what is inside).
fn measure(
    path: &Path,
    cancel: &AtomicBool,
    progress: &Progress,
    deadline: Instant,
) -> Result<(Vec<Item>, bool), String> {
    let shown = path.to_string_lossy().into_owned();
    if !path.is_dir() {
        let (size, modified) = scanner::measure_file(path).map_err(|err| err.to_string())?;
        let item = Item {
            path: shown,
            size,
            files: 1,
            modified,
            outside: true,
            ..Default::default()
        };
        return Ok((vec![item], false));
    }
    // The scan stops when the person takes the chip off, or when time runs out.
    let stop = AtomicBool::new(false);
    let timed_out = AtomicBool::new(Instant::now() >= deadline);
    let done = AtomicBool::new(false);
    let scanned = if timed_out.load(Ordering::Relaxed) {
        Err(ScanError::Cancelled)
    } else {
        std::thread::scope(|scope| {
            scope.spawn(|| {
                while !done.load(Ordering::Relaxed) {
                    if cancel.load(Ordering::Relaxed) {
                        stop.store(true, Ordering::Relaxed);
                        return;
                    }
                    if Instant::now() >= deadline {
                        timed_out.store(true, Ordering::Relaxed);
                        stop.store(true, Ordering::Relaxed);
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(25));
                }
            });
            let scanned = scanner::scan(path, &ScanOptions::default(), progress, &stop);
            done.store(true, Ordering::Relaxed);
            scanned
        })
    };
    let entry = match scanned {
        Ok(entry) => entry,
        Err(ScanError::Cancelled) if timed_out.load(Ordering::Relaxed) => {
            let item = Item {
                path: shown,
                size: progress.bytes.load(Ordering::Relaxed),
                files: progress.files.load(Ordering::Relaxed),
                folder: true,
                outside: true,
                note: Some(format!(
                    "Dustpanda stopped measuring after {} seconds: it holds at least this \
                     much, and what is inside wasn't listed.",
                    MEASURE_LIMIT.as_secs()
                )),
                ..Default::default()
            };
            return Ok((vec![item], true));
        }
        Err(err) => return Err(err.to_string()),
    };
    let item = |path: String, entry: &ScannedEntry| Item {
        path,
        size: entry.size,
        files: entry.file_count,
        modified: entry.modified,
        folder: entry.kind == NodeKind::Dir,
        outside: true,
        ..Default::default()
    };
    let mut children: Vec<&ScannedEntry> = entry.children.iter().collect();
    children.sort_by_key(|child| Reverse(child.size));
    let mut items = vec![item(shown, &entry)];
    items.extend(
        children
            .into_iter()
            .take(INSIDE)
            .map(|child| item(path.join(&child.name).to_string_lossy().into_owned(), child)),
    );
    Ok((items, false))
}

/// An item of the scan the picker offers.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Found {
    pub path: PathBuf,
    pub name: String,
    /// The folder it is in, home written as ~.
    pub place: String,
    pub size: u64,
    pub folder: bool,
}

/// The `limit` biggest items of `tree` whose name holds `query` (any case); the biggest
/// items when it is empty (each after the folder it is in).
pub(crate) fn search(tree: &Tree, query: &str, limit: usize) -> Vec<Found> {
    let tops = || std::iter::once(Tree::ROOT).chain(tree.attached());
    let query = query.trim().to_lowercase();
    let ids: Vec<NodeId> = if query.is_empty() {
        let mut heap: BinaryHeap<(u64, Reverse<NodeId>)> = tops()
            .flat_map(|top| tree.node(top).children.iter().copied())
            .filter(|&id| !tree.node(id).flags.hidden_space)
            .map(|id| (tree.node(id).size, Reverse(id)))
            .collect();
        let mut ids = Vec::new();
        while ids.len() < limit {
            let Some((_, Reverse(id))) = heap.pop() else {
                break;
            };
            ids.push(id);
            for &child in &tree.node(id).children {
                heap.push((tree.node(child).size, Reverse(child)));
            }
        }
        ids
    } else {
        let needle = query.as_bytes();
        let ascii = needle.is_ascii();
        let mut best: BinaryHeap<Reverse<(u64, NodeId)>> = BinaryHeap::new();
        for top in tops() {
            tree.walk(top, |id, node| {
                let real = id != top && !node.flags.hidden_space;
                if real && holds(node.name.as_encoded_bytes(), needle, ascii) {
                    best.push(Reverse((node.size, id)));
                    if best.len() > limit {
                        best.pop();
                    }
                }
            });
        }
        let mut found = best.into_vec();
        found.sort();
        found.into_iter().map(|Reverse((_, id))| id).collect()
    };
    let home = std::env::var_os("HOME").map(PathBuf::from);
    ids.into_iter()
        .map(|id| {
            let path = tree.path(id);
            let node = tree.node(id);
            Found {
                name: tree.name(id),
                place: place(path.parent().unwrap_or(&path), home.as_deref()),
                size: node.size,
                folder: node.kind == NodeKind::Dir,
                path,
            }
        })
        .collect()
}

/// Whether `name` holds `needle` (lowercase), ignoring the case of ASCII letters.
fn holds(name: &[u8], needle: &[u8], ascii: bool) -> bool {
    if !ascii {
        return String::from_utf8_lossy(name)
            .to_lowercase()
            .contains(std::str::from_utf8(needle).unwrap_or_default());
    }
    needle.len() <= name.len()
        && name
            .windows(needle.len())
            .any(|window| window.eq_ignore_ascii_case(needle))
}

/// A folder's path for a second line, with home written as ~.
pub(crate) fn place(path: &Path, home: Option<&Path>) -> String {
    match home.and_then(|home| path.strip_prefix(home).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(tree: &Tree, id: NodeId) -> Item {
        let node = tree.node(id);
        Item {
            path: tree.path(id).to_string_lossy().into_owned(),
            size: node.size,
            folder: node.kind == NodeKind::Dir,
            ..Default::default()
        }
    }

    /// x/ downloads/ (old.zip 600, Setup.dmg 300), movie.mov 1000
    fn sample() -> Tree {
        Tree::from_scan(
            PathBuf::from("/x"),
            ScannedEntry::dir(
                "root",
                vec![
                    ScannedEntry::dir(
                        "downloads",
                        vec![
                            ScannedEntry::file("old.zip", 600),
                            ScannedEntry::file("Setup.dmg", 300),
                        ],
                    ),
                    ScannedEntry::file("movie.mov", 1000),
                ],
            ),
        )
    }

    fn names(found: &[Found]) -> Vec<&str> {
        found.iter().map(|f| f.name.as_str()).collect()
    }

    #[test]
    fn search_finds_names_in_any_case_biggest_first() {
        let tree = sample();
        assert_eq!(names(&search(&tree, "SETUP", 8)), ["Setup.dmg"]);
        assert_eq!(names(&search(&tree, "o", 2)), ["movie.mov", "downloads"]);
        assert_eq!(
            names(&search(&tree, "", 3)),
            ["movie.mov", "downloads", "old.zip"]
        );
        let found = &search(&tree, "old", 8)[0];
        assert_eq!(found.path, PathBuf::from("/x/downloads/old.zip"));
        assert_eq!(found.place, "/x/downloads");
        assert!(search(&tree, "nothing", 8).is_empty());
        assert!(holds("Café".as_bytes(), "café".as_bytes(), false));
    }

    #[test]
    fn places_are_written_from_home() {
        let home = Path::new("/Users/a");
        assert_eq!(place(Path::new("/Users/a/Movies"), Some(home)), "~/Movies");
        assert_eq!(place(home, Some(home)), "~");
        assert_eq!(place(Path::new("/tmp"), Some(home)), "/tmp");
    }

    #[test]
    fn items_of_the_scan_are_known_at_once_with_what_is_inside() {
        let tree = sample();
        let downloads = Reference::new(PathBuf::from("/x/downloads"), &tree);
        assert!(!downloads.outside() && downloads.folder);
        assert_eq!(downloads.size(), Some(900));
        let items = downloads.items(&tree, |id| item(&tree, id));
        let paths: Vec<_> = items.iter().map(|i| i.path.as_str()).collect();
        assert_eq!(
            paths,
            [
                "/x/downloads",
                "/x/downloads/old.zip",
                "/x/downloads/Setup.dmg"
            ]
        );
        assert_eq!(downloads.line(), "- /x/downloads (folder)");
    }

    #[test]
    fn things_outside_the_scan_are_measured_apart() {
        let tree = sample();
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("Archive");
        std::fs::create_dir(&folder).unwrap();
        std::fs::write(folder.join("big.bin"), vec![1u8; 200_000]).unwrap();
        std::fs::write(folder.join("small.txt"), b"hi").unwrap();
        let mut archive = Reference::new(folder.clone(), &tree);
        assert!(archive.outside());
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while archive.is_measuring() {
            archive.poll();
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(archive.folder, "known once measured");
        let again = archive.again().unwrap();
        assert_eq!(again.size(), archive.size());
        let items = archive.items(&tree, |id| item(&tree, id));
        assert!(items.iter().all(|item| item.outside));
        assert_eq!(items[1].path, folder.join("big.bin").to_string_lossy());
        assert!(archive.size().unwrap() >= 200_000);
        assert!(archive.line().ends_with("(folder, outside the scan)"));

        let mut missing = Reference::new(dir.path().join("gone"), &tree);
        while missing.is_measuring() {
            missing.poll();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(matches!(missing.measure, Measure::Failed(_)));
    }

    fn wait(reference: &mut Reference) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while reference.is_measuring() {
            reference.poll();
            assert!(std::time::Instant::now() < deadline, "never measured");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    #[test]
    fn measuring_that_runs_out_of_time_settles_for_what_it_counted() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.bin"), vec![1u8; 50_000]).unwrap();
        let progress = Progress::default();
        progress.bytes.store(7_000, Ordering::Relaxed);
        progress.files.store(3, Ordering::Relaxed);
        let past = std::time::Instant::now();
        let (items, partial) =
            measure(dir.path(), &AtomicBool::new(false), &progress, past).unwrap();
        assert!(partial);
        assert_eq!(items.len(), 1, "what is inside wasn't listed");
        assert_eq!((items[0].size, items[0].files), (7_000, 3));
        assert!(items[0].folder && items[0].outside);
        assert!(items[0].note.as_deref().unwrap().contains("at least"));

        let later = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let (items, partial) = measure(
            dir.path(),
            &AtomicBool::new(false),
            &Progress::default(),
            later,
        )
        .unwrap();
        assert!(!partial && items.len() == 2);
    }

    #[test]
    fn a_partial_measure_says_so() {
        let tree = sample();
        let mut reference = Reference::new(PathBuf::from("/elsewhere"), &tree);
        reference.measure = Measure::Measured(
            vec![Item {
                path: "/elsewhere".into(),
                size: 2_000_000_000,
                folder: true,
                outside: true,
                ..Default::default()
            }],
            true,
        );
        assert!(reference.partial());
        assert!(
            reference.line().contains("at least 2.0 GB"),
            "{}",
            reference.line()
        );
    }

    #[test]
    fn one_thing_is_measured_at_a_time() {
        let tree = sample();
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.bin"), vec![1u8; 50_000]).unwrap();
        let turn = MEASURING.lock().unwrap();
        let mut waiting = Reference::new(dir.path().to_path_buf(), &tree);
        std::thread::sleep(std::time::Duration::from_millis(100));
        waiting.poll();
        assert!(waiting.is_measuring(), "waits for its turn");
        assert_eq!(waiting.so_far(), Some(0));
        drop(turn);
        wait(&mut waiting);
        assert!(waiting.size().unwrap() >= 50_000);
        assert_eq!(waiting.so_far(), None);
    }

    /// Only full paths of what is in the scan: no names, commands or places elsewhere.
    #[test]
    fn a_path_of_the_scan_opens_in_the_map() {
        struct Plain;
        impl crate::Marks for Plain {
            fn color(&self, _: NodeId) -> Option<egui::Color32> {
                None
            }
            fn opens(&self, id: NodeId) -> Option<NodeId> {
                (id != 1).then_some(id)
            }
        }
        let tree = sample();
        let picks = Picks {
            tree: &tree,
            marks: &Plain,
            collector: &Default::default(),
            open: None,
        };
        let opens = |code: &str| opens(&picks, code, Some(Path::new("/x")));
        let zip = tree.find(Path::new("/x/downloads/old.zip"));
        assert!(zip.is_some());
        assert_eq!(opens("/x/downloads/old.zip"), zip);
        assert_eq!(opens("~/downloads/old.zip"), zip);
        assert_eq!(opens("~/downloads/"), tree.find(Path::new("/x/downloads")));
        for code in [
            "old.zip",
            "downloads/old.zip",
            "rm /x/downloads",
            "/y",
            "~",
            "~sam/downloads",
        ] {
            assert_eq!(opens(code), None, "{code}");
        }
        // The app has no place for it in its map.
        assert_eq!(opens(&tree.path(1).to_string_lossy()), None);
    }

    #[test]
    fn the_question_names_what_is_pointed_at() {
        let tree = sample();
        let refs = [Reference::new(PathBuf::from("/x/movie.mov"), &tree)];
        assert_eq!(
            question("Is it old?", None, &refs),
            "The person points at:\n- /x/movie.mov (file)\n\nIs it old?"
        );
        assert!(question("", None, &refs).ends_with("are they safe to clear?"));
        assert_eq!(question("Hi", None, &[]), "Hi");
        let open = Reference::new(PathBuf::from("/x/downloads"), &tree);
        assert_eq!(
            question("Is it old?", Some(&open), &refs),
            "The person has this open:\n- /x/downloads (folder)\n\n\
             The person points at:\n- /x/movie.mov (file)\n\nIs it old?"
        );
    }
}
