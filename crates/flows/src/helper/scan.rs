//! The snapshot of what the screen shows, for the helper's tools (`ai::snapshot`).

use ai::snapshot::{Item, MAX_ITEMS, Snapshot, TYPES, TypeTotal};
use std::collections::{BinaryHeap, HashSet};
use std::path::{Path, PathBuf};
use sweep::scan::{NodeId, NodeKind, Tree};
use sweep::system::protection::{self, Protection};
use sweep::system::volumes;

use crate::Picks;

/// What changes when the scan does, cheap to take every frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Fingerprint {
    scan: u64,
    root: PathBuf,
    nodes: usize,
    size: u64,
    in_cleanup: Vec<NodeId>,
}

impl Fingerprint {
    pub fn of(picks: &Picks<'_>) -> Fingerprint {
        Fingerprint {
            scan: picks.tree.scan(),
            root: picks.tree.root_path.clone(),
            nodes: picks.tree.nodes.len(),
            size: picks.tree.node(Tree::ROOT).size,
            in_cleanup: picks.collector.items().to_vec(),
        }
    }
}

/// What is read once per scan, as it takes a walk through all of it or a look at the disks.
#[derive(Default)]
pub(crate) struct Known {
    scan: u64,
    size: u64,
    /// Which places are protected here.
    context: protection::Context,
    /// The scanned folder, and where it really is when that is elsewhere.
    real_root: Option<(PathBuf, PathBuf)>,
    free: Option<(u64, u64)>,
    unreadable: u64,
    types: Vec<TypeTotal>,
}

impl Known {
    pub fn of(tree: &Tree) -> Known {
        let root = &tree.root_path;
        let mut unreadable = 0;
        let mut types: Vec<TypeTotal> = TYPES
            .map(|file_type| TypeTotal {
                file_type: file_type.into(),
                ..Default::default()
            })
            .into();
        for top in tops(tree) {
            tree.walk(top, |_, node| {
                unreadable += u64::from(node.flags.unreadable);
                if node.kind != NodeKind::Dir && !node.flags.hidden_space {
                    let total = &mut types[node.file_type.index()];
                    total.size += node.size;
                    total.files += 1;
                }
            });
        }
        types.retain(|total| total.files > 0);
        types.sort_by_key(|total| std::cmp::Reverse(total.size));
        Known {
            scan: tree.scan(),
            size: size(tree),
            context: protection::Context::here(),
            real_root: std::fs::canonicalize(root)
                .ok()
                .filter(|real| real != root)
                .map(|real| (root.clone(), real)),
            free: volumes::list()
                .into_iter()
                .filter(|volume| root.starts_with(&volume.mount_point))
                .max_by_key(|volume| volume.mount_point.len())
                .map(|volume| (volume.available_bytes, volume.total_bytes)),
            unreadable,
            types,
        }
    }

    /// The scan it is of (`Tree::scan`).
    pub fn scan(&self) -> u64 {
        self.scan
    }

    /// Whether it still holds for `tree`.
    pub fn is_of(&self, tree: &Tree) -> bool {
        (self.scan, self.size) == (tree.scan(), size(tree))
    }

    /// Whether `path` may go: as written, and as it really is when the scanned folder was
    /// reached through a link (nothing in a scan is, below that).
    fn protection(&self, path: &Path) -> Protection {
        let check = |path: &Path| {
            protection::check(path, self.context.home.as_deref(), &self.context.mounts)
        };
        let written = check(path);
        let real = self
            .real_root
            .as_ref()
            .and_then(|(root, real)| Some(check(&real.join(path.strip_prefix(root).ok()?))));
        match (written, real) {
            (written @ Protection::Blocked(_), _) | (written, None) => written,
            (written, Some(Protection::Allowed)) => written,
            (_, Some(real)) => real,
        }
    }
}

/// The scanned folder and those scanned apart from it (Dustpanda Dev's tool caches;
/// Dustpanda Apps' apps, which are all it scans).
fn tops(tree: &Tree) -> impl Iterator<Item = NodeId> + '_ {
    std::iter::once(Tree::ROOT).chain(tree.attached())
}

fn size(tree: &Tree) -> u64 {
    tops(tree).map(|id| tree.node(id).size).sum()
}

/// Item `id` as Claude Code gets it.
pub(crate) fn item(picks: &Picks<'_>, known: &Known, id: NodeId) -> Item {
    let Picks { tree, marks, .. } = picks;
    let node = tree.node(id);
    let path = tree.path(id);
    let mut item = Item {
        size: node.size,
        files: node.file_count,
        modified: node.modified,
        folder: node.kind == NodeKind::Dir,
        note: marks.note(id),
        file_type: (node.kind != NodeKind::Dir && !node.flags.hidden_space)
            .then(|| TYPES[node.file_type.index()].to_owned()),
        size_with_all: marks.size(id).filter(|&size| size != node.size),
        opened: marks.opened(id),
        ..Default::default()
    };
    match marks.suggest_as(id) {
        _ if id == Tree::ROOT => item.blocked = Some("This is the scanned folder itself.".into()),
        None => item.blocked = Some("Dustpanda doesn’t clear this by itself.".into()),
        Some(other) if other != id => {
            item.goes_as = Some(tree.path(other).to_string_lossy().into_owned());
        }
        Some(_) => {
            item.for_good = marks.for_good(id).is_some();
            item.warning = marks.caution(id);
            match known.protection(&path) {
                Protection::Blocked(why) => item.blocked = Some(why),
                // Its first sentence: a whole Library says the same.
                Protection::Caution(why) if item.warning.is_none() => {
                    item.warning = why.split_inclusive('.').next().map(str::to_owned);
                }
                _ => {}
            }
        }
    }
    item.path = path.to_string_lossy().into_owned();
    item
}

/// The biggest items of what `picks` shows, biggest first: each item comes after the
/// folder it is in, so what is listed is always reachable from the top.
pub(crate) fn snapshot(
    app: &str,
    scope: &str,
    picks: &Picks<'_>,
    known: &Known,
    max: usize,
) -> Snapshot {
    let tree = picks.tree;
    let mut heap: BinaryHeap<(u64, std::cmp::Reverse<NodeId>)> = tops(tree)
        .map(|id| (tree.node(id).size, std::cmp::Reverse(id)))
        .collect();
    let mut items = Vec::new();
    while items.len() < max {
        let Some((_, std::cmp::Reverse(id))) = heap.pop() else {
            break;
        };
        let node = tree.node(id);
        items.push(item(picks, known, id));
        for &child in &node.children {
            heap.push((tree.node(child).size, std::cmp::Reverse(child)));
        }
    }
    let mut snapshot = Snapshot {
        app: app.into(),
        scope: scope.into(),
        root: tree.root_path.to_string_lossy().into_owned(),
        total_size: size(tree),
        total_files: tops(tree).map(|id| tree.node(id).file_count).sum(),
        in_cleanup: picks
            .collector
            .items()
            .iter()
            .filter(|&&id| tree.contains(id))
            .map(|&id| tree.path(id).to_string_lossy().into_owned())
            .collect(),
        truncated: !heap.is_empty(),
        items,
        referenced: Vec::new(),
        free: known.free,
        unreadable: known.unreadable,
        types: known.types.clone(),
    };
    list_stand_ins(&mut snapshot, picks, known);
    snapshot
}

/// Adds what the person pointed at to `snapshot`, each item once.
pub(crate) fn point_at(
    snapshot: &mut Snapshot,
    mut items: Vec<Item>,
    picks: &Picks<'_>,
    known: &Known,
) {
    // A question may point again at what an earlier one did.
    let mut seen = HashSet::new();
    items.retain(|item| seen.insert(item.path.clone()));
    snapshot.referenced = items;
    list_stand_ins(snapshot, picks, known);
}

/// Lists what goes in a listed item's place too, however small.
fn list_stand_ins(snapshot: &mut Snapshot, picks: &Picks<'_>, known: &Known) {
    let listed: HashSet<&str> = snapshot.items.iter().map(|item| &item.path[..]).collect();
    let missing: HashSet<NodeId> = snapshot
        .items
        .iter()
        .chain(&snapshot.referenced)
        .filter_map(|item| item.goes_as.as_deref())
        .filter(|path| !listed.contains(path))
        .filter_map(|path| picks.tree.find(Path::new(path)))
        .collect();
    let items = missing.into_iter().map(|id| item(picks, known, id));
    snapshot.items.extend(items);
}

/// The default cap, for the app.
pub(crate) const MAX: usize = MAX_ITEMS;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Collector, Marks};
    use egui::Color32;
    use sweep::scan::scanner::ScannedEntry;

    struct Notes;
    impl Marks for Notes {
        fn color(&self, _: NodeId) -> Option<Color32> {
            None
        }
        fn note(&self, id: NodeId) -> Option<String> {
            (id == 1).then(|| "comes back".into())
        }
    }

    /// x/ downloads/ (old.zip 600, setup.dmg 300), movie.mov 1000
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
                            ScannedEntry::file("setup.dmg", 300),
                        ],
                    ),
                    ScannedEntry::file("movie.mov", 1000),
                ],
            ),
        )
    }

    #[test]
    fn biggest_first_folders_before_what_is_in_them_and_capped() {
        let tree = sample();
        let mut collector = Collector::default();
        let movie = tree.find(std::path::Path::new("/x/movie.mov")).unwrap();
        collector.add(&tree, movie);
        let picks = Picks {
            tree: &tree,
            marks: &Notes,
            collector: &collector,
            open: None,
        };
        let snapshot = snapshot(
            "Dustpanda Disk",
            "the scanned folder",
            &picks,
            &Known::default(),
            10,
        );
        let paths: Vec<_> = snapshot.items.iter().map(|i| i.path.as_str()).collect();
        assert_eq!(
            paths,
            [
                "/x",
                "/x/movie.mov",
                "/x/downloads",
                "/x/downloads/old.zip",
                "/x/downloads/setup.dmg"
            ]
        );
        assert!(!snapshot.truncated);
        assert_eq!(snapshot.total_size, 1900);
        assert_eq!(snapshot.in_cleanup, ["/x/movie.mov"]);
        assert_eq!(snapshot.items[1].note.as_deref(), Some("comes back"));
        assert!(snapshot.items[2].folder);

        let small = super::snapshot("Dustpanda Disk", "", &picks, &Known::default(), 3);
        assert_eq!(small.items.len(), 3);
        assert!(small.truncated);

        let before = Fingerprint::of(&picks);
        collector.clear();
        let picks = Picks {
            tree: &tree,
            marks: &Notes,
            collector: &collector,
            open: None,
        };
        let cleared = Fingerprint::of(&picks);
        assert_ne!(cleared, before);

        // Another scan with as many items of the same size: its ids may differ.
        let again = sample();
        let picks = Picks {
            tree: &again,
            marks: &Notes,
            collector: &collector,
            open: None,
        };
        assert_ne!(Fingerprint::of(&picks), cleared);
    }

    #[test]
    fn says_what_cant_go_and_what_to_know_first() {
        struct Apps;
        impl Marks for Apps {
            fn color(&self, _: NodeId) -> Option<Color32> {
                None
            }
            // The zip belongs to the film; the image isn't offered at all.
            fn suggest_as(&self, id: NodeId) -> Option<NodeId> {
                match id {
                    3 => Some(1),
                    4 => None,
                    _ => Some(id),
                }
            }
            fn size(&self, id: NodeId) -> Option<u64> {
                (id == 1).then_some(1600)
            }
            fn opened(&self, id: NodeId) -> Option<u64> {
                (id == 1).then_some(77)
            }
            fn caution(&self, id: NodeId) -> Option<String> {
                (id == 1).then(|| "asks for your password".into())
            }
            fn for_good(&self, id: NodeId) -> Option<String> {
                (id == 1).then(|| "This can’t be undone.".into())
            }
        }
        let tree = sample();
        let names = ["movie.mov", "downloads", "old.zip", "setup.dmg"];
        for (id, name) in (1..).zip(names) {
            assert_eq!(tree.name(id), name, "the ids the marks below go by");
        }
        let picks = Picks {
            tree: &tree,
            marks: &Apps,
            collector: &Collector::default(),
            open: None,
        };
        let known = Known::of(&tree);
        let snapshot = super::snapshot("", "", &picks, &known, 10);
        let of = |path: &str| snapshot.item(path).unwrap();
        assert!(of("/x").blocked.is_some());
        assert_eq!(
            of("/x/downloads/old.zip").goes_as.as_deref(),
            Some("/x/movie.mov")
        );
        assert!(of("/x/downloads/setup.dmg").blocked.is_some());
        let movie = of("/x/movie.mov");
        assert_eq!(movie.blocked, None);
        assert_eq!(movie.warning.as_deref(), Some("asks for your password"));
        assert!(movie.for_good);
        assert_eq!((movie.cleared_size(), movie.opened), (1600, Some(77)));
        assert_eq!(movie.file_type.as_deref(), Some("video"));
        let types: Vec<_> = snapshot
            .types
            .iter()
            .map(|t| (t.file_type.as_str(), t.size, t.files))
            .collect();
        assert_eq!(types[0], ("video", 1000, 1));
        assert_eq!(types.iter().map(|t| t.1).sum::<u64>(), 1900);
        assert_eq!(snapshot.unreadable, 0);
    }

    /// Pointing at a small file an app keeps can still suggest the app.
    #[test]
    fn what_goes_in_place_of_something_pointed_at_is_listed() {
        struct Film;
        impl Marks for Film {
            fn color(&self, _: NodeId) -> Option<Color32> {
                None
            }
            fn suggest_as(&self, _: NodeId) -> Option<NodeId> {
                Some(3)
            }
        }
        let tree = sample();
        let picks = Picks {
            tree: &tree,
            marks: &Film,
            collector: &Collector::default(),
            open: None,
        };
        let known = Known::default();
        let mut snapshot = super::snapshot("", "", &picks, &known, 1);
        point_at(&mut snapshot, vec![item(&picks, &known, 4)], &picks, &known);
        let input = serde_json::json!({"items": [{"path": "/x/downloads/setup.dmg"}]});
        let offered = ai::offer::offered(&snapshot, &input);
        assert_eq!(offered.items[0].item.path, "/x/downloads/old.zip");
    }

    #[test]
    fn a_protected_place_says_why_it_stays_and_what_is_in_it_may_go() {
        let zip = vec![ScannedEntry::file("old.zip", 600)];
        let tree = Tree::from_scan(
            PathBuf::from("/x"),
            ScannedEntry::dir("root", vec![ScannedEntry::dir("Downloads", zip)]),
        );
        let picks = Picks {
            tree: &tree,
            marks: &Notes,
            collector: &Collector::default(),
            open: None,
        };
        let known = Known {
            context: protection::Context {
                home: Some("/x".into()),
                mounts: Vec::new(),
            },
            ..Known::of(&tree)
        };
        let snapshot = super::snapshot("", "", &picks, &known, 10);
        let blocked = |path: &str| snapshot.item(path).unwrap().blocked.as_deref();
        assert!(
            blocked("/x/Downloads")
                .unwrap()
                .contains("standard folders")
        );
        assert_eq!(blocked("/x/Downloads/old.zip"), None);
    }

    #[test]
    fn protected_places_are_blocked_also_through_a_link() {
        let known = Known {
            context: protection::Context {
                home: Some("/real/sam".into()),
                mounts: Vec::new(),
            },
            real_root: Some(("/link".into(), "/real/sam".into())),
            ..Default::default()
        };
        for path in ["/real/sam/Downloads", "/link/Downloads", "/link/.ssh/key"] {
            let protection = known.protection(Path::new(path));
            assert!(matches!(protection, Protection::Blocked(_)), "{path}");
        }
        let cache = known.protection(Path::new("/link/Library/Caches/x"));
        assert!(matches!(cache, Protection::Caution(_)));
        let film = known.protection(Path::new("/link/Downloads/film.mov"));
        assert_eq!(film, Protection::Allowed);
    }

    #[test]
    fn what_is_known_of_a_scan_holds_until_the_scan_changes() {
        let mut tree = sample();
        let known = Known::of(&tree);
        assert!(known.is_of(&tree));
        tree.remove(tree.find(Path::new("/x/movie.mov")).unwrap());
        assert!(!known.is_of(&tree));
        assert!(!known.is_of(&sample()));
    }
}
