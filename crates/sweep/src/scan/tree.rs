//! The scan result: every file and folder, kept in one compact list in memory.
//!
//! Each entry ("node") is stored in `Tree::nodes` and is referred to by its
//! position in that list (its `NodeId`). The UI only ever holds these numbers
//! and asks for details when it needs them, so it never has to load millions
//! of entries at once.
//!
//! Besides the scanned folder, a tree can hold a few folders from elsewhere on the disk,
//! scanned along with it ("attached" folders, such as a tool's cache in the home folder).
//! Each is a top of its own: it has no parent, its full path is kept here, and it does not
//! count toward the scanned folder's size. Everything else treats it like any other folder.

use crate::scan::file_types::FileType;
use crate::scan::scanner::ScannedEntry;
use crate::system::locks::Lock;
use crate::system::volumes::DiskUse;
use std::cmp::Reverse;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

pub type NodeId = u32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeKind {
    File,
    Dir,
    Symlink,
    /// Sockets, device files, pipes and similar special entries.
    Other,
}

/// Special situations worth showing in the UI.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Flags {
    /// The folder could not be read, so its contents are missing.
    pub unreadable: bool,
    /// ...and what keeps it closed, when that is known.
    pub lock: Option<Lock>,
    /// Not on disk: stands for the space in use that is in none of the folders (see
    /// `Tree::set_hidden_space`).
    pub hidden_space: bool,
    /// The folder is a different volume, so it was not scanned.
    pub other_volume: bool,
    /// A hard link to a file that is already counted elsewhere, so its size is 0 here.
    pub hard_link_duplicate: bool,
}

pub struct Node {
    pub name: Box<OsStr>,
    pub parent: Option<NodeId>,
    /// Always kept sorted from largest to smallest.
    pub children: Vec<NodeId>,
    /// Bytes on disk, including everything inside (for folders).
    pub size: u64,
    /// Number of files inside (1 for a file, 0 for an empty folder).
    pub file_count: u64,
    /// When it was last changed (its own date, not its contents'), in seconds since
    /// 1970; 0 when unknown.
    pub modified: u64,
    pub kind: NodeKind,
    pub file_type: FileType,
    pub flags: Flags,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortBy {
    Size,
    Name,
    FileCount,
}

/// Totals for one file type, used by the legend.
#[derive(Clone, Copy, Debug)]
pub struct TypeTotal {
    pub file_type: FileType,
    pub size: u64,
    pub file_count: u64,
}

/// What a disk uses beyond the folders that could be measured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HiddenSpace {
    /// All that is in use on the disk.
    pub used: u64,
    /// The part of it in no folder of the scan.
    pub hidden: u64,
    /// The part of `hidden` that macOS keeps in volumes of its own.
    pub own_volumes: u64,
}

impl HiddenSpace {
    /// Less than this is only the counters of a disk in use drifting apart.
    const WORTH_SHOWING: u64 = 100_000_000;

    /// What is left of `disk` beside `found` bytes in folders. `None` when that is next to
    /// nothing, or less: files that share their contents count in full in each folder, so
    /// folders can add up to more than the disk uses.
    pub fn beside(found: u64, disk: DiskUse) -> Option<HiddenSpace> {
        let hidden = disk.used.saturating_sub(found);
        (hidden >= Self::WORTH_SHOWING).then(|| HiddenSpace {
            used: disk.used,
            hidden,
            own_volumes: disk.own_volumes.min(hidden),
        })
    }

    /// The bytes that are in folders.
    pub fn in_folders(&self) -> u64 {
        self.used - self.hidden
    }

    /// What is neither in folders nor in macOS's own volumes: locked folders, snapshots
    /// and the file system's own notes. macOS doesn't say how much each of them takes.
    pub fn rest(&self) -> u64 {
        self.hidden - self.own_volumes
    }
}

pub struct Tree {
    pub nodes: Vec<Node>,
    /// Full path of the scanned folder (the root node).
    pub root_path: PathBuf,
    /// The attached folders: their ids and full paths.
    attached: Vec<(NodeId, PathBuf)>,
    /// The space in use that is in no folder, for a scan of the whole disk.
    hidden: Option<(NodeId, HiddenSpace)>,
    /// Tells this scan from every other one (see `Tree::scan`).
    scan: u64,
}

/// The name of the item that stands for the hidden space.
pub const HIDDEN_SPACE: &str = "Hidden space";

/// How many trees were made.
static SCANS: AtomicU64 = AtomicU64::new(0);

impl Tree {
    /// The scanned folder itself is always the first node.
    pub const ROOT: NodeId = 0;

    /// Turns a finished scan into a `Tree`.
    pub fn from_scan(root_path: PathBuf, scanned: ScannedEntry) -> Tree {
        let mut tree = Tree {
            nodes: Vec::new(),
            root_path,
            attached: Vec::new(),
            hidden: None,
            scan: SCANS.fetch_add(1, Ordering::Relaxed),
        };
        tree.add_entry(scanned, None);
        tree
    }

    /// A number no other tree has: ids kept from another scan mean something else here.
    pub fn scan(&self) -> u64 {
        self.scan
    }

    /// Adds a scanned entry (and everything inside it) and returns its id.
    fn add_entry(&mut self, entry: ScannedEntry, parent: Option<NodeId>) -> NodeId {
        let id = self.nodes.len() as NodeId;
        let ScannedEntry {
            name,
            kind,
            size,
            file_count,
            modified,
            flags,
            mut children,
        } = entry;
        let file_type = match kind {
            NodeKind::File => FileType::from_name(&name),
            _ => FileType::Other,
        };
        self.nodes.push(Node {
            name: name.into_boxed_os_str(),
            parent,
            children: Vec::new(),
            size,
            file_count,
            modified,
            kind,
            file_type,
            flags,
        });

        // Sorting here means children get ids in largest-first order
        // (`Reverse` turns the usual smallest-first order around).
        children.sort_by_key(|c| Reverse(c.size));
        let child_ids = children
            .into_iter()
            .map(|child| self.add_entry(child, Some(id)))
            .collect();
        self.nodes[id as usize].children = child_ids;
        id
    }

    /// Adds a folder scanned apart from the rest, at `path`, as a top of its own.
    /// Its name is the last part of `path`.
    pub fn attach(&mut self, path: PathBuf, mut scanned: ScannedEntry) -> NodeId {
        if let Some(name) = path.file_name() {
            scanned.name = name.to_owned();
        }
        let id = self.add_entry(scanned, None);
        self.attached.push((id, path));
        id
    }

    /// Adds an item to the scanned folder that stands for space in use in none of its
    /// folders, so the total is what the disk really uses. Replaces the one there was.
    pub fn set_hidden_space(&mut self, space: Option<HiddenSpace>) {
        if let Some((old, _)) = self.hidden.take()
            && self.contains(old)
        {
            self.remove(old);
        }
        let Some(space) = space else { return };
        let mut entry = ScannedEntry::file(HIDDEN_SPACE, space.hidden);
        entry.kind = NodeKind::Other;
        entry.file_count = 0;
        entry.flags.hidden_space = true;
        let id = self.add_entry(entry, Some(Tree::ROOT));
        self.nodes[Tree::ROOT as usize].children.push(id);
        self.add_to_ancestors(Tree::ROOT, space.hidden as i128, 0);
        self.hidden = Some((id, space));
    }

    /// The item that stands for the hidden space, and what is in it.
    pub fn hidden_space(&self) -> Option<(NodeId, HiddenSpace)> {
        self.hidden.filter(|(id, _)| self.contains(*id))
    }

    /// The attached folders' ids, in the order they were added.
    pub fn attached(&self) -> impl Iterator<Item = NodeId> + '_ {
        self.attached.iter().map(|(id, _)| *id)
    }

    /// The item at `path`: inside the scanned folder or inside an attached one. An
    /// attached folder may sit under the scanned one's path without being in it (Dustpanda
    /// Apps scans nothing at "/" and attaches each app), so each top is tried in turn.
    pub fn find(&self, path: &Path) -> Option<NodeId> {
        let tops = std::iter::once((Tree::ROOT, self.root_path.as_path()))
            .chain(self.attached.iter().map(|(id, p)| (*id, p.as_path())));
        tops.filter_map(|(top, top_path)| Some((top, path.strip_prefix(top_path).ok()?)))
            .find_map(|(top, rest)| {
                rest.components().try_fold(top, |current, part| {
                    let name = part.as_os_str();
                    self.node(current)
                        .children
                        .iter()
                        .copied()
                        .find(|&c| &*self.node(c).name == name)
                })
            })
    }

    pub fn node(&self, id: NodeId) -> &Node {
        &self.nodes[id as usize]
    }

    /// True if `id` exists and is still part of the tree (not trashed or replaced by a rescan).
    pub fn contains(&self, id: NodeId) -> bool {
        if id as usize >= self.nodes.len() {
            return false;
        }
        let mut current = id;
        while let Some(parent) = self.node(current).parent {
            current = parent;
        }
        current == Tree::ROOT || self.attached.iter().any(|(top, _)| *top == current)
    }

    /// The display name. The root shows its full path.
    pub fn name(&self, id: NodeId) -> String {
        if id == Tree::ROOT {
            self.root_path.to_string_lossy().into_owned()
        } else {
            self.node(id).name.to_string_lossy().into_owned()
        }
    }

    /// The ids from the root down to `id` (both included).
    pub fn ancestors(&self, id: NodeId) -> Vec<NodeId> {
        let mut chain = vec![id];
        let mut current = id;
        while let Some(parent) = self.node(current).parent {
            chain.push(parent);
            current = parent;
        }
        chain.reverse();
        chain
    }

    /// The full path on disk of a node.
    pub fn path(&self, id: NodeId) -> PathBuf {
        let chain = self.ancestors(id);
        let top = chain[0];
        let mut path = self
            .attached
            .iter()
            .find(|(t, _)| *t == top)
            .map_or_else(|| self.root_path.clone(), |(_, p)| p.clone());
        for ancestor in chain.into_iter().skip(1) {
            path.push(&*self.node(ancestor).name);
        }
        path
    }

    /// The children of a folder in the requested order (largest first for size and count).
    /// The hidden space comes last: it is not a folder like the others.
    pub fn sorted_children(&self, id: NodeId, sort: SortBy) -> Vec<NodeId> {
        let mut children = self.node(id).children.clone();
        match sort {
            SortBy::Size => {} // already stored largest-first
            SortBy::Name => children.sort_by_cached_key(|&c| self.name(c).to_lowercase()),
            SortBy::FileCount => children.sort_by_key(|&c| Reverse(self.node(c).file_count)),
        }
        // Keeps the order of the rest.
        children.sort_by_key(|&c| self.node(c).flags.hidden_space);
        children
    }

    /// Calls `visit` for `id` and every node inside it.
    pub fn walk(&self, id: NodeId, mut visit: impl FnMut(NodeId, &Node)) {
        // A to-do list instead of recursion, because folders can be nested very deeply.
        let mut todo = vec![id];
        while let Some(current) = todo.pop() {
            let node = self.node(current);
            visit(current, node);
            todo.extend_from_slice(&node.children);
        }
    }

    /// Every folder that could not be read.
    pub fn unreadable(&self) -> Vec<NodeId> {
        let mut found = Vec::new();
        self.walk(Tree::ROOT, |id, node| {
            if node.flags.unreadable {
                found.push(id);
            }
        });
        found
    }

    /// Size and file count per file type for everything inside `id`.
    pub fn type_totals(&self, id: NodeId) -> Vec<TypeTotal> {
        let mut totals: Vec<TypeTotal> = FileType::ALL
            .iter()
            .map(|&file_type| TypeTotal {
                file_type,
                size: 0,
                file_count: 0,
            })
            .collect();
        self.walk(id, |_, node| {
            if node.kind != NodeKind::Dir {
                let total = &mut totals[node.file_type.index()];
                total.size += node.size;
                total.file_count += 1;
            }
        });
        totals
    }

    /// Takes a node out of the tree (after it was moved to the Trash) and
    /// updates the totals of every folder above it.
    pub fn remove(&mut self, id: NodeId) {
        let Some(parent) = self.node(id).parent else {
            // The root cannot be removed; an attached folder simply leaves the tree.
            self.attached.retain(|(top, _)| *top != id);
            return;
        };
        let (size, file_count) = (self.node(id).size, self.node(id).file_count);
        self.nodes[parent as usize].children.retain(|&c| c != id);
        self.nodes[id as usize].parent = None;
        self.add_to_ancestors(parent, -(size as i128), -(file_count as i128));
    }

    /// Replaces a folder's contents with a fresh scan of that folder.
    /// The folder keeps its id, so the UI's selection stays valid.
    pub fn replace_contents(&mut self, id: NodeId, fresh: ScannedEntry) {
        let old = self.node(id);
        let (old_size, old_count) = (old.size, old.file_count);

        // Cut the old children loose. They stay in the list but are unreachable.
        for child in std::mem::take(&mut self.nodes[id as usize].children) {
            self.nodes[child as usize].parent = None;
        }

        let ScannedEntry {
            size,
            file_count,
            modified,
            flags,
            mut children,
            ..
        } = fresh;
        children.sort_by_key(|c| Reverse(c.size));
        let child_ids = children
            .into_iter()
            .map(|child| self.add_entry(child, Some(id)))
            .collect();
        let node = &mut self.nodes[id as usize];
        node.children = child_ids;
        node.size = size;
        node.file_count = file_count;
        node.modified = modified;
        node.flags = flags;

        if let Some(parent) = self.node(id).parent {
            let size_change = size as i128 - old_size as i128;
            let count_change = file_count as i128 - old_count as i128;
            self.add_to_ancestors(parent, size_change, count_change);
        }
    }

    /// Adds (or subtracts) size and file count to `start` and all folders above it,
    /// and keeps every affected children list sorted largest-first.
    fn add_to_ancestors(&mut self, start: NodeId, size_change: i128, count_change: i128) {
        let mut current = Some(start);
        while let Some(id) = current {
            let node = &mut self.nodes[id as usize];
            node.size = (node.size as i128 + size_change).max(0) as u64;
            node.file_count = (node.file_count as i128 + count_change).max(0) as u64;
            self.sort_children_by_size(id);
            current = self.node(id).parent;
        }
    }

    fn sort_children_by_size(&mut self, id: NodeId) {
        let mut children = std::mem::take(&mut self.nodes[id as usize].children);
        children.sort_by_key(|&c| Reverse(self.node(c).size));
        self.nodes[id as usize].children = children;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Tree {
        // root/
        //   small.txt (10)
        //   sub/ (big.mov 300, b.rs 50)
        let root = ScannedEntry::dir(
            "root",
            vec![
                ScannedEntry::file("small.txt", 10),
                ScannedEntry::dir(
                    "sub",
                    vec![
                        ScannedEntry::file("b.rs", 50),
                        ScannedEntry::file("big.mov", 300),
                    ],
                ),
            ],
        );
        Tree::from_scan(PathBuf::from("/data/root"), root)
    }

    fn find(tree: &Tree, name: &str) -> NodeId {
        (0..tree.nodes.len() as NodeId)
            .find(|&id| tree.name(id) == name)
            .unwrap()
    }

    #[test]
    fn children_are_sorted_largest_first() {
        let tree = sample();
        let names: Vec<String> = tree
            .node(Tree::ROOT)
            .children
            .iter()
            .map(|&c| tree.name(c))
            .collect();
        assert_eq!(names, ["sub", "small.txt"]);
        let by_name: Vec<String> = tree
            .sorted_children(Tree::ROOT, SortBy::Name)
            .iter()
            .map(|&c| tree.name(c))
            .collect();
        assert_eq!(by_name, ["small.txt", "sub"]);
    }

    #[test]
    fn hidden_space_counts_in_the_total_and_is_listed_last() {
        let mut tree = sample();
        let space = |used| HiddenSpace {
            used,
            hidden: used - 360,
            own_volumes: 100,
        };
        tree.set_hidden_space(Some(space(1360)));
        assert_eq!(tree.node(Tree::ROOT).size, 1360);
        assert_eq!(tree.node(Tree::ROOT).file_count, 3);
        let (id, found) = tree.hidden_space().unwrap();
        assert_eq!((found.in_folders(), found.rest()), (360, 900));
        assert_eq!(tree.name(id), HIDDEN_SPACE);
        // First on the maps, which go by size; last in the list, however it is sorted.
        assert_eq!(tree.node(Tree::ROOT).children[0], id);
        for sort in [SortBy::Size, SortBy::Name, SortBy::FileCount] {
            assert_eq!(tree.sorted_children(Tree::ROOT, sort).last(), Some(&id));
        }

        // Measured again: replaced, not added to.
        tree.set_hidden_space(Some(space(460)));
        assert_eq!(tree.node(Tree::ROOT).size, 460);
        tree.set_hidden_space(None);
        assert_eq!(tree.node(Tree::ROOT).size, 360);
        assert_eq!(tree.hidden_space(), None);
    }

    #[test]
    fn scanning_the_whole_disk_again_drops_the_old_hidden_space() {
        let mut tree = sample();
        tree.set_hidden_space(Some(HiddenSpace {
            used: 1360,
            hidden: 1000,
            own_volumes: 0,
        }));
        let fresh = ScannedEntry::dir("root", vec![ScannedEntry::file("only.txt", 500)]);
        tree.replace_contents(Tree::ROOT, fresh);
        assert_eq!(tree.hidden_space(), None);
        assert_eq!(tree.node(Tree::ROOT).size, 500);
    }

    #[test]
    fn hidden_space_is_what_the_folders_do_not_explain() {
        const GB: u64 = 1_000_000_000;
        let disk = DiskUse {
            used: 240 * GB,
            own_volumes: 22 * GB,
        };
        let space = HiddenSpace::beside(200 * GB, disk).unwrap();
        assert_eq!((space.hidden, space.own_volumes), (40 * GB, 22 * GB));
        // The parts never add up to more than the whole.
        let space = HiddenSpace::beside(230 * GB, disk).unwrap();
        assert_eq!((space.own_volumes, space.rest()), (10 * GB, 0));
        // Folders can add up to more than the disk uses, or to nearly all of it.
        assert_eq!(HiddenSpace::beside(250 * GB, disk), None);
        assert_eq!(HiddenSpace::beside(240 * GB - 1000, disk), None);
    }

    #[test]
    fn paths_are_built_from_the_root() {
        let tree = sample();
        assert_eq!(
            tree.path(find(&tree, "big.mov")),
            PathBuf::from("/data/root/sub/big.mov")
        );
        assert_eq!(tree.path(Tree::ROOT), PathBuf::from("/data/root"));
    }

    #[test]
    fn removing_updates_all_ancestors() {
        let mut tree = sample();
        let big = find(&tree, "big.mov");
        tree.remove(big);
        assert!(!tree.contains(big));
        assert_eq!(tree.node(find(&tree, "sub")).size, 50);
        assert_eq!(tree.node(Tree::ROOT).size, 60);
        assert_eq!(tree.node(Tree::ROOT).file_count, 2);
        // "sub" (50) is still bigger than "small.txt" (10)
        assert_eq!(tree.name(tree.node(Tree::ROOT).children[0]), "sub");
    }

    #[test]
    fn replacing_contents_keeps_the_folder_id() {
        let mut tree = sample();
        let sub = find(&tree, "sub");
        let old_child = find(&tree, "b.rs");
        tree.replace_contents(
            sub,
            ScannedEntry::dir("sub", vec![ScannedEntry::file("new.txt", 5)]),
        );
        assert!(!tree.contains(old_child));
        assert_eq!(tree.node(sub).size, 5);
        assert_eq!(tree.node(Tree::ROOT).size, 15);
        // small.txt (10) is now bigger than sub (5)
        assert_eq!(tree.name(tree.node(Tree::ROOT).children[0]), "small.txt");
    }

    #[test]
    fn type_totals_add_up() {
        let tree = sample();
        let totals = tree.type_totals(Tree::ROOT);
        assert_eq!(totals[FileType::Video.index()].size, 300);
        assert_eq!(totals[FileType::Code.index()].size, 50);
        assert_eq!(totals[FileType::Document.index()].size, 10);
        let sum: u64 = totals.iter().map(|t| t.size).sum();
        assert_eq!(sum, 360);
    }

    #[test]
    fn an_attached_folder_has_its_own_path_and_leaves_the_root_alone() {
        let mut tree = sample();
        let cache = tree.attach(
            PathBuf::from("/home/sam/.npm"),
            ScannedEntry::dir(
                "ignored",
                vec![ScannedEntry::dir(
                    "_cacache",
                    vec![ScannedEntry::file("index", 40)],
                )],
            ),
        );
        assert_eq!(tree.name(cache), ".npm");
        assert_eq!(tree.node(Tree::ROOT).size, 360);
        let inner = tree.find(Path::new("/home/sam/.npm/_cacache")).unwrap();
        assert_eq!(tree.path(inner), PathBuf::from("/home/sam/.npm/_cacache"));
        assert!(tree.contains(inner));
        assert_eq!(
            tree.find(Path::new("/data/root/sub")),
            Some(find(&tree, "sub"))
        );
        assert_eq!(tree.find(Path::new("/elsewhere")), None);

        // A folder attached under the scanned folder's path, but not found in it.
        let under = tree.attach(
            PathBuf::from("/data/root/Apps/Tool.app"),
            ScannedEntry::dir("ignored", vec![ScannedEntry::file("bin", 5)]),
        );
        assert_eq!(
            tree.find(Path::new("/data/root/Apps/Tool.app")),
            Some(under)
        );
        assert_eq!(
            tree.path(
                tree.find(Path::new("/data/root/Apps/Tool.app/bin"))
                    .unwrap()
            ),
            PathBuf::from("/data/root/Apps/Tool.app/bin")
        );

        // Removing inside it updates the attached folder, not the scanned one.
        tree.remove(inner);
        assert_eq!(tree.node(cache).size, 0);
        assert_eq!(tree.node(Tree::ROOT).size, 360);
        // Removing the attached folder itself takes it out of the tree.
        tree.remove(cache);
        assert!(!tree.contains(cache));
        assert_eq!(tree.attached().collect::<Vec<_>>(), [under]);
    }
}
