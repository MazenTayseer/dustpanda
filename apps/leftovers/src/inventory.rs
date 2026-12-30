//! What was found, measured: each app with its bundle and its leftovers, held in a
//! `sweep` tree so the shared cleanup bar, review and removal work on them.
//!
//! The tree's root is an empty stand-in; every bundle and leftover is attached to it at
//! its own path. An app is gathered and reviewed as one item, its "anchor": its bundle,
//! or for a removed app its largest leftover. Removing it removes every piece.

use crate::find::{App, Domain, Kind, Leftover, Orphan};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use sweep::scan::scanner::ScannedEntry;
use sweep::scan::tree::{Flags, NodeKind};
use sweep::scan::{NodeId, Tree};

/// The two lists: apps that are installed, and what removed apps left behind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Tab {
    #[default]
    Installed,
    Removed,
}

/// One piece of an app: its bundle or one of its leftovers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Piece {
    pub id: NodeId,
    pub kind: Kind,
    pub domain: Domain,
}

/// An app and everything it keeps.
#[derive(Clone, Debug)]
pub struct Entry {
    pub name: String,
    pub bundle_id: Option<String>,
    /// The bundle first (when installed), then the leftovers, largest first.
    pub pieces: Vec<Piece>,
    /// When it was last opened (a removed app: when its files last changed), in seconds
    /// since 1970; 0 when unknown.
    pub last_used: u64,
    /// Whether macOS keeps the app from being removed (Safari).
    pub protected: bool,
}

impl Entry {
    /// The item that stands for the whole app in Cleanup and the review.
    pub fn anchor(&self) -> Option<NodeId> {
        self.pieces.first().map(|p| p.id)
    }

    /// The bundle, while the app is installed.
    pub fn bundle(&self) -> Option<NodeId> {
        self.pieces
            .first()
            .filter(|p| p.kind == Kind::App)
            .map(|p| p.id)
    }

    /// The leftovers (everything but the bundle).
    pub fn leftovers(&self) -> &[Piece] {
        match self.bundle() {
            Some(_) => &self.pieces[1..],
            None => &self.pieces,
        }
    }

    pub fn size(&self, tree: &Tree) -> u64 {
        self.pieces.iter().map(|p| tree.node(p.id).size).sum()
    }

    /// How much it keeps outside its bundle.
    pub fn library_size(&self, tree: &Tree) -> u64 {
        self.leftovers().iter().map(|p| tree.node(p.id).size).sum()
    }

    /// The pieces removing it takes: all but those left out. The bundle is never left out.
    pub fn to_remove(&self, left_out: &HashSet<NodeId>) -> Vec<Piece> {
        let bundle = self.bundle();
        self.pieces
            .iter()
            .filter(|p| Some(p.id) == bundle || !left_out.contains(&p.id))
            .copied()
            .collect()
    }
}

/// Everything found, measured.
pub struct Inventory {
    pub tree: Tree,
    pub installed: Vec<Entry>,
    pub removed: Vec<Entry>,
}

/// An installed app as found: the app, when it was last opened, and its leftovers.
pub type FoundApp = (App, Option<u64>, Vec<Leftover>);

impl Inventory {
    /// Measures every bundle and leftover. Installed apps keep their order; removed apps
    /// are listed largest first.
    pub fn new(apps: Vec<FoundApp>, orphans: Vec<Orphan>) -> Inventory {
        use rayon::prelude::*;
        let empty = ScannedEntry {
            name: Default::default(),
            kind: NodeKind::Dir,
            size: 0,
            file_count: 0,
            modified: 0,
            flags: Flags::default(),
            children: Vec::new(),
        };
        let mut tree = Tree::from_scan(PathBuf::from("/"), empty);

        // (name, bundle id, last used, pieces as found) for both lists.
        type Found = (
            String,
            Option<String>,
            Option<u64>,
            Vec<(PathBuf, Kind, Domain)>,
        );
        let mut found: Vec<Found> = Vec::new();
        for (app, last_used, leftovers) in apps {
            let mut pieces = vec![(app.path, Kind::App, Domain::User)];
            pieces.extend(leftovers.into_iter().map(|l| (l.path, l.kind, l.domain)));
            found.push((app.name, app.bundle_id, last_used, pieces));
        }
        let installed_count = found.len();
        for orphan in orphans {
            let pieces = orphan
                .leftovers
                .into_iter()
                .map(|l| (l.path, l.kind, l.domain))
                .collect();
            found.push((orphan.name, Some(orphan.bundle_id), None, pieces));
        }

        // Measuring is most of the work: every piece at once.
        let paths: Vec<&PathBuf> = found
            .iter()
            .flat_map(|f| f.3.iter().map(|p| &p.0))
            .collect();
        let mut measured = paths
            .par_iter()
            .map(|p| measure(p))
            .collect::<Vec<_>>()
            .into_iter();

        let mut entries = Vec::with_capacity(found.len());
        for (name, bundle_id, last_used, found_pieces) in found {
            let pieces = found_pieces
                .into_iter()
                .map(|(path, kind, domain)| {
                    let measured = measured.next().expect("one measurement per piece");
                    (path, kind, domain, measured)
                })
                .collect();
            entries.push(entry(&mut tree, name, bundle_id, last_used, pieces));
        }
        let removed: Vec<Entry> = entries.split_off(installed_count);
        let mut inventory = Inventory {
            tree,
            installed: entries,
            removed,
        };
        inventory.sort_removed();
        inventory
    }

    fn sort_removed(&mut self) {
        let tree = &self.tree;
        self.removed
            .sort_by_cached_key(|e| std::cmp::Reverse(e.size(tree)));
    }

    /// Adds an app chosen from anywhere (one already listed stays as it is), and returns
    /// its anchor.
    pub fn add(&mut self, found: FoundApp) -> NodeId {
        let (app, last_used, leftovers) = found;
        let listed = self
            .installed
            .iter()
            .find_map(|e| e.bundle().filter(|&b| self.tree.path(b) == app.path));
        if let Some(anchor) = listed {
            return anchor;
        }
        let pieces = std::iter::once((app.path, Kind::App, Domain::User))
            .chain(leftovers.into_iter().map(|l| (l.path, l.kind, l.domain)))
            .map(|(path, kind, domain)| {
                let measured = measure(&path);
                (path, kind, domain, measured)
            })
            .collect();
        let entry = entry(&mut self.tree, app.name, app.bundle_id, last_used, pieces);
        let anchor = entry.pieces[0].id;
        self.installed.push(entry);
        anchor
    }

    pub fn list(&self, tab: Tab) -> &[Entry] {
        match tab {
            Tab::Installed => &self.installed,
            Tab::Removed => &self.removed,
        }
    }

    /// The list and position of the app `anchor` stands for.
    pub fn find(&self, anchor: NodeId) -> Option<(Tab, usize)> {
        self.position(|e| e.anchor() == Some(anchor))
    }

    /// The app a piece belongs to.
    pub fn owner(&self, piece: NodeId) -> Option<(Tab, usize)> {
        self.position(|e| e.pieces.iter().any(|p| p.id == piece))
    }

    fn position(&self, test: impl Fn(&Entry) -> bool) -> Option<(Tab, usize)> {
        [Tab::Installed, Tab::Removed]
            .into_iter()
            .find_map(|tab| self.list(tab).iter().position(&test).map(|i| (tab, i)))
    }

    pub fn entry(&self, (tab, index): (Tab, usize)) -> &Entry {
        &self.list(tab)[index]
    }

    /// Forgets pieces that were removed. An app with nothing left goes; an installed app
    /// whose bundle went but some leftovers stayed moves to the removed apps.
    pub fn prune(&mut self) {
        let tree = &self.tree;
        for entry in self.installed.iter_mut().chain(self.removed.iter_mut()) {
            entry.pieces.retain(|p| tree.contains(p.id));
        }
        let (still, gone): (Vec<Entry>, Vec<Entry>) = std::mem::take(&mut self.installed)
            .into_iter()
            .partition(|e| e.bundle().is_some());
        self.installed = still;
        self.removed.extend(gone.into_iter().map(|mut e| {
            e.pieces
                .sort_by_key(|p| std::cmp::Reverse(tree.node(p.id).size));
            e
        }));
        self.removed.retain(|e| !e.pieces.is_empty());
        self.sort_removed();
    }
}

/// Attaches measured pieces to the tree as one app: the bundle stays first, the
/// leftovers go largest first. Without a date it was opened, its files' newest stands in.
fn entry(
    tree: &mut Tree,
    name: String,
    bundle_id: Option<String>,
    last_used: Option<u64>,
    measured: Vec<(PathBuf, Kind, Domain, ScannedEntry)>,
) -> Entry {
    let newest = measured.iter().map(|m| m.3.modified).max().unwrap_or(0);
    let protected = measured
        .iter()
        .any(|(path, kind, ..)| *kind == Kind::App && is_protected(path));
    let mut pieces: Vec<Piece> = measured
        .into_iter()
        .map(|(path, kind, domain, scanned)| Piece {
            id: tree.attach(path, scanned),
            kind,
            domain,
        })
        .collect();
    let start = usize::from(pieces.first().is_some_and(|p| p.kind == Kind::App));
    pieces[start..].sort_by_key(|p| std::cmp::Reverse(tree.node(p.id).size));
    Entry {
        name,
        bundle_id,
        pieces,
        last_used: last_used.unwrap_or(newest),
        protected,
    }
}

/// Whether macOS lets no one remove what is at `path`, not even with a password. For a link,
/// as Safari is in Applications, this is about the link itself.
#[cfg(target_os = "macos")]
fn is_protected(path: &Path) -> bool {
    use std::os::macos::fs::MetadataExt;
    /// `SF_RESTRICTED` in macOS's `sys/stat.h`.
    const RESTRICTED: u32 = 0x0008_0000;
    path.symlink_metadata()
        .is_ok_and(|meta| meta.st_flags() & RESTRICTED != 0)
}

#[cfg(not(target_os = "macos"))]
fn is_protected(_path: &Path) -> bool {
    false
}

/// Measures a file or folder: the space it uses, whether all of it could be read, and
/// when anything in it last changed.
pub fn measure(path: &Path) -> ScannedEntry {
    use std::fs;
    use sweep::system::locks::Lock;
    use sweep::system::platform;
    let name = path.file_name().map(|n| n.to_owned()).unwrap_or_default();
    let mut entry = ScannedEntry {
        name,
        kind: NodeKind::Other,
        size: 0,
        file_count: 0,
        modified: 0,
        flags: Flags::default(),
        children: Vec::new(),
    };
    let Ok(meta) = fs::symlink_metadata(path) else {
        entry.flags.unreadable = true;
        return entry;
    };
    entry.kind = if meta.is_dir() {
        NodeKind::Dir
    } else if meta.file_type().is_symlink() {
        NodeKind::Symlink
    } else {
        NodeKind::File
    };
    // A to-do list instead of recursion: folders can be nested very deeply.
    let mut todo = vec![(path.to_path_buf(), meta)];
    let mut seen_links = HashSet::new();
    while let Some((path, meta)) = todo.pop() {
        let info = platform::entry_info(&meta);
        entry.modified = entry.modified.max(info.modified);
        if !meta.is_dir() {
            // A file with several hard links counts once.
            if info.link_count <= 1 || seen_links.insert((info.device, info.inode)) {
                entry.size += info.allocated;
            }
            entry.file_count += 1;
            continue;
        }
        entry.size += info.allocated;
        match fs::read_dir(&path) {
            Ok(dir) => {
                for child in dir.flatten() {
                    if let Ok(meta) = child.metadata() {
                        todo.push((child.path(), meta));
                    }
                }
            }
            Err(err) => {
                entry.flags.unreadable = true;
                if platform::is_privacy_block(&err) {
                    entry.flags.lock = Some(Lock::NeedsAccess);
                }
            }
        }
    }
    entry
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn write(path: &Path, bytes: usize) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, vec![1u8; bytes]).unwrap();
    }

    fn app(dir: &Path, name: &str) -> App {
        let path = dir.join(format!("Applications/{name}.app"));
        write(&path.join("Contents/MacOS/bin"), 40_000);
        App {
            name: name.into(),
            bundle_id: Some(format!("com.example.{name}")),
            aliases: vec![],
            path,
        }
    }

    /// Only reads what kind of folder macOS's own is; a test can't make one like it.
    #[cfg(target_os = "macos")]
    #[test]
    fn what_macos_protects_is_told_from_other_apps() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!is_protected(&app(dir.path(), "One").path));
        assert!(!is_protected(&dir.path().join("Gone.app")));
        assert!(is_protected(Path::new("/System")));
    }

    fn leftover(dir: &Path, folder: &str, name: &str, bytes: usize, domain: Domain) -> Leftover {
        let path = dir.join(folder).join(name);
        write(&path.join("data"), bytes);
        let kind = if folder.contains("Caches") {
            Kind::Caches
        } else {
            Kind::AppSupport
        };
        Leftover {
            path,
            kind,
            domain,
            claim: crate::find::Claim::Id,
        }
    }

    #[test]
    fn an_installed_app_adds_up_its_bundle_and_leftovers() {
        let dir = tempfile::tempdir().unwrap();
        let notes = app(dir.path(), "Notes");
        let small = leftover(
            dir.path(),
            "Library/Caches",
            "com.example.Notes",
            9_000,
            Domain::User,
        );
        let big = leftover(
            dir.path(),
            "Library/Application Support",
            "Notes",
            90_000,
            Domain::User,
        );
        let inventory = Inventory::new(
            vec![(notes.clone(), Some(1_000), vec![small.clone(), big.clone()])],
            vec![],
        );

        let entry = &inventory.installed[0];
        let tree = &inventory.tree;
        assert_eq!(entry.name, "Notes");
        assert_eq!(entry.last_used, 1_000);
        assert_eq!(tree.path(entry.anchor().unwrap()), notes.path);
        assert_eq!(entry.bundle(), entry.anchor());
        // Leftovers largest first.
        let paths: Vec<PathBuf> = entry.leftovers().iter().map(|p| tree.path(p.id)).collect();
        assert_eq!(paths, [big.path, small.path]);
        assert!(entry.library_size(tree) >= 99_000);
        assert_eq!(
            entry.size(tree),
            entry.library_size(tree) + tree.node(entry.bundle().unwrap()).size
        );
    }

    #[test]
    fn a_removed_app_stands_for_itself_with_its_largest_leftover() {
        let dir = tempfile::tempdir().unwrap();
        let small = leftover(
            dir.path(),
            "Library/Caches",
            "com.hnc.Discord",
            5_000,
            Domain::User,
        );
        let big = leftover(
            dir.path(),
            "Library/Application Support",
            "com.hnc.Discord",
            80_000,
            Domain::User,
        );
        let orphan = Orphan {
            bundle_id: "com.hnc.Discord".into(),
            name: "Discord".into(),
            leftovers: vec![small, big.clone()],
        };
        let inventory = Inventory::new(vec![], vec![orphan]);

        let entry = &inventory.removed[0];
        assert_eq!(entry.bundle(), None);
        assert_eq!(inventory.tree.path(entry.anchor().unwrap()), big.path);
        assert_eq!(entry.leftovers().len(), 2);
        // Its files' newest date stands in for when it was last used.
        assert!(entry.last_used > 0);
    }

    #[test]
    fn removed_apps_are_listed_largest_first() {
        let dir = tempfile::tempdir().unwrap();
        let orphan = |id: &str, bytes| Orphan {
            bundle_id: id.into(),
            name: id.into(),
            leftovers: vec![leftover(
                dir.path(),
                "Library/Caches",
                id,
                bytes,
                Domain::User,
            )],
        };
        let inventory = Inventory::new(
            vec![],
            vec![orphan("com.a.small", 4_000), orphan("com.b.big", 60_000)],
        );
        let names: Vec<&str> = inventory.removed.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["com.b.big", "com.a.small"]);
    }

    #[test]
    fn removing_an_app_takes_all_but_what_is_left_out_and_always_the_bundle() {
        let dir = tempfile::tempdir().unwrap();
        let notes = app(dir.path(), "Notes");
        let cache = leftover(
            dir.path(),
            "Library/Caches",
            "com.example.Notes",
            9_000,
            Domain::User,
        );
        let support = leftover(
            dir.path(),
            "Library/Application Support",
            "Notes",
            90_000,
            Domain::User,
        );
        let inventory = Inventory::new(vec![(notes, None, vec![cache, support])], vec![]);
        let entry = &inventory.installed[0];
        let bundle = entry.bundle().unwrap();
        let cache_id = entry.leftovers()[1].id;

        let left_out: HashSet<NodeId> = [cache_id, bundle].into();
        let ids: Vec<NodeId> = entry.to_remove(&left_out).iter().map(|p| p.id).collect();
        assert_eq!(ids, [bundle, entry.leftovers()[0].id]);
    }

    #[test]
    fn pieces_are_traced_back_to_their_app() {
        let dir = tempfile::tempdir().unwrap();
        let notes = app(dir.path(), "Notes");
        let cache = leftover(
            dir.path(),
            "Library/Caches",
            "com.example.Notes",
            9_000,
            Domain::User,
        );
        let inventory = Inventory::new(vec![(notes, None, vec![cache])], vec![]);
        let entry = &inventory.installed[0];
        assert_eq!(
            inventory.find(entry.anchor().unwrap()),
            Some((Tab::Installed, 0))
        );
        assert_eq!(inventory.find(entry.leftovers()[0].id), None);
        assert_eq!(
            inventory.owner(entry.leftovers()[0].id),
            Some((Tab::Installed, 0))
        );
    }

    #[test]
    fn after_removing_an_app_with_everything_it_is_gone() {
        let dir = tempfile::tempdir().unwrap();
        let notes = app(dir.path(), "Notes");
        let cache = leftover(
            dir.path(),
            "Library/Caches",
            "com.example.Notes",
            9_000,
            Domain::User,
        );
        let mut inventory = Inventory::new(vec![(notes, None, vec![cache])], vec![]);
        for piece in inventory.installed[0].pieces.clone() {
            inventory.tree.remove(piece.id);
        }
        inventory.prune();
        assert!(inventory.installed.is_empty());
        assert!(inventory.removed.is_empty());
    }

    #[test]
    fn an_app_whose_bundle_went_but_not_its_leftovers_moves_to_removed_apps() {
        let dir = tempfile::tempdir().unwrap();
        let notes = app(dir.path(), "Notes");
        let cache = leftover(
            dir.path(),
            "Library/Caches",
            "com.example.Notes",
            9_000,
            Domain::User,
        );
        let mut inventory = Inventory::new(vec![(notes, None, vec![cache.clone()])], vec![]);
        let bundle = inventory.installed[0].bundle().unwrap();
        inventory.tree.remove(bundle);
        inventory.prune();
        assert!(inventory.installed.is_empty());
        let entry = &inventory.removed[0];
        assert_eq!(entry.name, "Notes");
        assert_eq!(inventory.tree.path(entry.anchor().unwrap()), cache.path);
    }

    #[test]
    fn a_folder_is_measured_with_everything_inside() {
        let dir = tempfile::tempdir().unwrap();
        write(&dir.path().join("box/a"), 10_000);
        write(&dir.path().join("box/inner/b"), 20_000);
        let entry = measure(&dir.path().join("box"));
        assert_eq!(entry.kind, NodeKind::Dir);
        assert!(entry.size >= 30_000, "{}", entry.size);
        assert_eq!(entry.file_count, 2);
        assert!(entry.modified > 0);
        assert!(!entry.flags.unreadable);
    }

    #[test]
    fn a_single_file_is_measured() {
        let dir = tempfile::tempdir().unwrap();
        write(&dir.path().join("com.example.plist"), 3_000);
        let entry = measure(&dir.path().join("com.example.plist"));
        assert_eq!(entry.kind, NodeKind::File);
        assert_eq!(entry.file_count, 1);
        assert!(entry.size >= 3_000);
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_that_cannot_be_read_is_marked() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let locked = dir.path().join("box/locked");
        write(&locked.join("secret"), 1_000);
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
        let entry = measure(&dir.path().join("box"));
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(entry.flags.unreadable);
    }

    #[test]
    fn an_app_chosen_from_elsewhere_joins_the_installed_apps_once() {
        let dir = tempfile::tempdir().unwrap();
        let notes = app(dir.path(), "Notes");
        let mut inventory = Inventory::new(vec![], vec![]);
        let cache = leftover(
            dir.path(),
            "Library/Caches",
            "com.example.Notes",
            9_000,
            Domain::User,
        );
        let anchor = inventory.add((notes.clone(), None, vec![cache.clone()]));
        assert_eq!(inventory.installed.len(), 1);
        assert_eq!(inventory.tree.path(anchor), notes.path);
        assert_eq!(inventory.installed[0].leftovers().len(), 1);
        // Choosing it again finds the same app.
        assert_eq!(inventory.add((notes, None, vec![cache])), anchor);
        assert_eq!(inventory.installed.len(), 1);
    }
}
