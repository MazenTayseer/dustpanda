//! What a finished scan says, in two sides: the build folders in projects, grouped by
//! project, and the tool caches, grouped by tool; each with how much space it takes and
//! when it was last used.
//!
//! A project is the nearest enclosing git repository; outside any repository, the nearest
//! folder with a project file (package.json, Cargo.toml, …); failing that, the folder the
//! junk sits in.

use crate::rules::{
    Ecosystem, Finding, Kind, Marker, RULES, Section, cache_row_name, find_caches, find_junk,
};
use crate::tools::ToolItem;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use sweep::scan::{NodeId, NodeKind, Tree};

/// Which side of the report: build folders in projects, or tool caches.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tab {
    #[default]
    Projects,
    Caches,
}

/// A project and its build folders, or a tool and its caches.
pub struct Group {
    /// The project's folder; for a tool, its largest cache.
    pub id: NodeId,
    /// The tool's name ("Gradle"); none for a project.
    pub tool: Option<&'static str>,
    /// Where a tool shows in the Tool caches tab; none for a project.
    pub section: Option<Section>,
    /// Its junk folders, as indexes into the side's `findings`, largest first.
    pub findings: Vec<usize>,
    /// The junk's total size, leaving out what is kept.
    pub size: u64,
    /// What it holds that Dustpanda Dev doesn't clear (Docker's volumes).
    pub kept: u64,
    /// When it was last used, in seconds since 1970 (0 when unknown): for a project, the
    /// newest change to a file outside its junk (and outside `.git`); for a tool, the
    /// newest change inside its caches.
    pub last_touched: u64,
    /// Its kinds of junk, largest first (none for a tool).
    pub ecosystems: Vec<Ecosystem>,
}

/// One side of the report: its junk folders and their groups.
pub struct Side {
    pub findings: Vec<Finding>,
    /// Largest first; a group's position here is its rank.
    pub groups: Vec<Group>,
    /// What can be cleared: everything but what is kept.
    pub total: u64,
    /// What is kept.
    pub kept: u64,
    /// Junk folder id -> index into `findings`.
    finding_of: HashMap<NodeId, usize>,
    /// Junk folder id -> index into `groups`.
    group_of: HashMap<NodeId, usize>,
}

impl Side {
    fn new(findings: Vec<Finding>, mut groups: Vec<Group>) -> Side {
        groups.sort_by(|a, b| b.size.cmp(&a.size).then(a.id.cmp(&b.id)));
        let finding_of = findings
            .iter()
            .enumerate()
            .map(|(i, f)| (f.id, i))
            .collect();
        let group_of = groups
            .iter()
            .enumerate()
            .flat_map(|(g, group)| group.findings.iter().map(move |&i| (i, g)))
            .map(|(i, g)| (findings[i].id, g))
            .collect();
        let total = findings.iter().filter(|f| !f.kept).map(|f| f.size).sum();
        let kept = findings.iter().filter(|f| f.kept).map(|f| f.size).sum();
        Side {
            findings,
            groups,
            total,
            kept,
            finding_of,
            group_of,
        }
    }

    /// The finding for junk folder `id`.
    pub fn finding(&self, id: NodeId) -> Option<&Finding> {
        self.finding_of.get(&id).map(|&i| &self.findings[i])
    }

    /// The rank (index into `groups`) of the group junk folder `id` belongs to.
    pub fn group_rank_of(&self, id: NodeId) -> Option<usize> {
        self.group_of.get(&id).copied()
    }

    /// The rank of the group whose id is `id`.
    pub fn group_rank(&self, id: NodeId) -> Option<usize> {
        self.groups.iter().position(|g| g.id == id)
    }

    /// The junk folders of group `rank` that can be cleared.
    pub fn ids_of(&self, rank: usize) -> Vec<NodeId> {
        self.groups[rank]
            .findings
            .iter()
            .map(|&i| &self.findings[i])
            .filter(|f| !f.kept)
            .map(|f| f.id)
            .collect()
    }

    /// Whether `id` is kept: shown, but never cleared.
    pub fn is_kept(&self, id: NodeId) -> bool {
        self.finding(id).is_some_and(|f| f.kept)
    }

    /// Junk folders in groups unused for at least `seconds` before `now`.
    pub fn untouched_for(&self, seconds: u64, now: u64) -> Vec<NodeId> {
        self.groups
            .iter()
            .filter(|g| g.last_touched > 0 && now.saturating_sub(g.last_touched) >= seconds)
            .flat_map(|g| g.findings.iter().map(|&i| &self.findings[i]))
            .filter(|f| !f.kept)
            .map(|f| f.id)
            .collect()
    }

    /// Every junk folder of one ecosystem.
    pub fn of_ecosystem(&self, kind: Ecosystem) -> Vec<NodeId> {
        self.findings
            .iter()
            .filter(|f| f.ecosystem() == Some(kind))
            .map(|f| f.id)
            .collect()
    }

    /// Every junk folder that comes back without downloading anything big again: all
    /// but the AI models. "Every tool cache" in Add in Bulk adds these.
    pub fn rebuildable(&self) -> Vec<NodeId> {
        self.findings
            .iter()
            .filter(|f| !f.download() && !f.kept)
            .map(|f| f.id)
            .collect()
    }

    /// The groups of one section of the Tool caches tab, by rank.
    pub fn in_section(&self, section: Section) -> impl Iterator<Item = usize> + '_ {
        (0..self.groups.len()).filter(move |&r| self.groups[r].section == Some(section))
    }

    /// What can be cleared in one section of the Tool caches tab.
    pub fn section_size(&self, section: Section) -> u64 {
        self.in_section(section).map(|r| self.groups[r].size).sum()
    }

    /// What is kept in one section of the Tool caches tab.
    pub fn section_kept(&self, section: Section) -> u64 {
        self.in_section(section).map(|r| self.groups[r].kept).sum()
    }

    /// The total size of junk folders `ids`.
    pub fn size_of(&self, ids: &[NodeId]) -> u64 {
        ids.iter()
            .filter_map(|&id| self.finding(id))
            .map(|f| f.size)
            .sum()
    }
}

/// The junk of one scan: build folders in projects, and tool caches.
pub struct Report {
    pub projects: Side,
    pub caches: Side,
    /// Each ecosystem among the build folders: its total size and how many folders, in
    /// bin order.
    pub ecosystems: Vec<(Ecosystem, u64, usize)>,
    /// What the tools reported (`Kind::Tool` findings index into it).
    pub tools: Vec<ToolItem>,
}

impl Report {
    /// The report of `tree`. Tool caches are looked for under `home`, when there is one;
    /// `tools` is what the tools reported, attached to the tree under each item's key.
    pub fn new(tree: &Tree, home: Option<&Path>, tools: &[ToolItem]) -> Report {
        let mut cache_findings = home.map(|h| find_caches(tree, h)).unwrap_or_default();
        // Ollama's models one by one replace its folder as a whole.
        if tools.iter().any(|t| t.kind.tool == "Ollama") {
            cache_findings.retain(|f| f.cache().is_none_or(|c| c.tool != "Ollama"));
        }
        for (i, item) in tools.iter().enumerate() {
            let Some(id) = tree.find(&item.key) else {
                continue;
            };
            cache_findings.push(Finding {
                id,
                project: id,
                kind: Kind::Tool(item.kind, i as u32),
                size: tree.node(id).size,
                kept: item.kept(),
            });
        }
        cache_findings.sort_by_key(|f| std::cmp::Reverse(f.size));
        let cache_ids: Vec<NodeId> = cache_findings.iter().map(|f| f.id).collect();
        let findings = find_junk(tree, &cache_ids);
        let junk: HashSet<NodeId> = findings.iter().map(|f| f.id).collect();

        // Group each build folder under its project folder.
        let mut group_of_folder: HashMap<NodeId, NodeId> = HashMap::new();
        let mut groups: HashMap<NodeId, Vec<usize>> = HashMap::new();
        for (i, f) in findings.iter().enumerate() {
            let group = *group_of_folder
                .entry(f.project)
                .or_insert_with(|| project_folder(tree, f.project));
            groups.entry(group).or_default().push(i);
        }
        let projects: Vec<Group> = groups
            .into_iter()
            .map(|(id, mut members)| {
                members.sort_by(|&a, &b| findings[b].size.cmp(&findings[a].size));
                let size = members.iter().map(|&i| findings[i].size).sum();
                let mut by_kind: Vec<(Ecosystem, u64)> = Vec::new();
                for &i in &members {
                    let Some(kind) = findings[i].ecosystem() else {
                        continue;
                    };
                    match by_kind.iter_mut().find(|(k, _)| *k == kind) {
                        Some((_, total)) => *total += findings[i].size,
                        None => by_kind.push((kind, findings[i].size)),
                    }
                }
                by_kind.sort_by_key(|k| std::cmp::Reverse(k.1));
                Group {
                    id,
                    tool: None,
                    section: None,
                    findings: members,
                    size,
                    kept: 0,
                    last_touched: last_touched(tree, id, &junk),
                    ecosystems: by_kind.into_iter().map(|(k, _)| k).collect(),
                }
            })
            .collect();
        let ecosystems = Ecosystem::ALL
            .iter()
            .filter_map(|&kind| {
                let of_kind = findings.iter().filter(|f| f.ecosystem() == Some(kind));
                let (size, count) = of_kind.fold((0, 0), |(s, n), f| (s + f.size, n + 1));
                (count > 0).then_some((kind, size, count))
            })
            .collect();

        // Group each cache under its tool.
        let mut tools_found: Vec<Group> = Vec::new();
        for (i, f) in cache_findings.iter().enumerate() {
            let Some(cache) = f.cache() else {
                continue;
            };
            // What is kept doesn't make a tool look used, unless it is all there is.
            let used = if f.kept { 0 } else { newest_inside(tree, f.id) };
            let (size, kept) = if f.kept { (0, f.size) } else { (f.size, 0) };
            match tools_found.iter_mut().find(|t| t.tool == Some(cache.tool)) {
                Some(tool) => {
                    tool.findings.push(i);
                    tool.size += size;
                    tool.kept += kept;
                    tool.last_touched = tool.last_touched.max(used);
                }
                None => tools_found.push(Group {
                    id: f.id,
                    tool: Some(cache.tool),
                    section: Some(cache.section),
                    findings: vec![i],
                    size,
                    kept,
                    last_touched: used,
                    ecosystems: Vec::new(),
                }),
            }
        }
        for tool in &mut tools_found {
            if tool.last_touched == 0 {
                tool.last_touched = tool
                    .findings
                    .iter()
                    .map(|&i| tree.node(cache_findings[i].id).modified)
                    .max()
                    .unwrap_or(0);
            }
        }

        Report {
            projects: Side::new(findings, projects),
            caches: Side::new(cache_findings, tools_found),
            ecosystems,
            tools: tools.to_vec(),
        }
    }

    /// What a tool reported, for a finding that is one.
    pub fn tool_item(&self, finding: &Finding) -> Option<&ToolItem> {
        match finding.kind {
            Kind::Tool(_, i) => self.tools.get(i as usize),
            _ => None,
        }
    }

    /// A tool cache row's name: the item a tool reported ("llama3.1:70b"), or as
    /// `cache_row_name` says.
    pub fn row_name(&self, tree: &Tree, finding: &Finding) -> String {
        match self.tool_item(finding) {
            Some(item) => item.name.clone(),
            None => cache_row_name(tree, finding),
        }
    }

    pub fn side(&self, tab: Tab) -> &Side {
        match tab {
            Tab::Projects => &self.projects,
            Tab::Caches => &self.caches,
        }
    }

    /// The side junk folder `id` is on.
    pub fn tab_of(&self, id: NodeId) -> Option<Tab> {
        if self.projects.finding(id).is_some() {
            Some(Tab::Projects)
        } else if self.caches.finding(id).is_some() {
            Some(Tab::Caches)
        } else {
            None
        }
    }
}

/// The project a junk folder belongs to, from `start`, the folder it sits in: the nearest
/// git repository, else the nearest folder with a project file, else `start` itself.
fn project_folder(tree: &Tree, start: NodeId) -> NodeId {
    let chain = tree.ancestors(start);
    let up = || chain.iter().rev().copied();
    up().find(|&id| {
        has_child(tree, id, |name, kind| {
            name == ".git" && kind != NodeKind::Other
        })
    })
    .or_else(|| {
        up().find(|&id| {
            has_child(tree, id, |name, kind| {
                kind == NodeKind::File && project_files().any(|m| m == name)
            })
        })
    })
    .unwrap_or(start)
}

/// Every project file the rules know (package.json, Cargo.toml, …).
fn project_files() -> impl Iterator<Item = &'static str> {
    RULES.iter().flat_map(|rule| match rule.marker {
        Marker::Beside(markers) => markers.iter().copied(),
        _ => [].iter().copied(),
    })
}

fn has_child(tree: &Tree, id: NodeId, test: impl Fn(&str, NodeKind) -> bool) -> bool {
    tree.node(id).children.iter().any(|&c| {
        let child = tree.node(c);
        child
            .name
            .to_str()
            .is_some_and(|name| test(name, child.kind))
    })
}

/// The newest change to a file in folder `id`, skipping junk folders and `.git`.
fn last_touched(tree: &Tree, id: NodeId, junk: &HashSet<NodeId>) -> u64 {
    let mut newest = 0;
    let mut todo = vec![id];
    while let Some(current) = todo.pop() {
        let node = tree.node(current);
        match node.kind {
            NodeKind::File => newest = newest.max(node.modified),
            NodeKind::Dir
                if current == id || (!junk.contains(&current) && &*node.name != ".git") =>
            {
                todo.extend_from_slice(&node.children)
            }
            _ => {}
        }
    }
    if newest == 0 {
        tree.node(id).modified
    } else {
        newest
    }
}

/// The newest change to a file in folder `id` (the folder's own date when it has none).
fn newest_inside(tree: &Tree, id: NodeId) -> u64 {
    last_touched(tree, id, &HashSet::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::tests::scanned_home;

    #[test]
    fn tool_groups_know_their_section_and_sections_add_up() {
        let (home, tree) = scanned_home(&[
            (".npm/_cacache/content-v2/x", 1000),
            (
                "Library/Developer/Xcode/iOS DeviceSupport/iOS 17.5 (21F79)/a",
                3000,
            ),
            (
                "Library/Developer/Xcode/watchOS DeviceSupport/watchOS 10.2 (21S364)/a",
                2000,
            ),
            (
                ".cache/huggingface/hub/models--openai--whisper/blobs/b",
                5000,
            ),
            (".ollama/models/blobs/sha256-abc", 6000),
        ]);
        let report = Report::new(&tree, Some(home.path()), &[]);
        let caches = &report.caches;
        let section_of = |tool: &str| {
            caches
                .groups
                .iter()
                .find(|g| g.tool == Some(tool))
                .and_then(|g| g.section)
        };
        assert_eq!(section_of("npm"), Some(Section::Caches));
        assert_eq!(section_of("Simulators"), Some(Section::Containers));
        assert_eq!(section_of("Hugging Face"), Some(Section::Models));
        assert_eq!(section_of("Ollama"), Some(Section::Models));
        // iOS and watchOS device support are one tool with a row each.
        let sims = caches
            .groups
            .iter()
            .find(|g| g.tool == Some("Simulators"))
            .unwrap();
        assert_eq!(sims.findings.len(), 2);
        let sum: u64 = Section::ALL.iter().map(|&s| caches.section_size(s)).sum();
        assert_eq!(sum, caches.total);
        assert!(caches.section_size(Section::Models) > caches.section_size(Section::Caches));
    }

    #[test]
    fn tool_items_join_their_tool_and_kept_ones_are_counted_apart() {
        use crate::tools::{DOCKER_IMAGES, DOCKER_VOLUMES, How, OLLAMA_MODEL, ToolItem};
        let (home, mut tree) = scanned_home(&[
            (".npm/_cacache/content-v2/x", 1000),
            (".ollama/models/blobs/sha256-abc", 6000),
        ]);
        let item = |key: &str, kind, name: &str, size, how| ToolItem {
            key: key.into(),
            kind,
            name: name.into(),
            size,
            modified: 100,
            how,
        };
        let items = vec![
            item(
                "tool/docker/0",
                &DOCKER_IMAGES,
                "Images not in use",
                5000,
                How::Command(vec!["docker".into()]),
            ),
            item("tool/docker/1", &DOCKER_VOLUMES, "Volumes", 8000, How::Kept),
            item(
                "tool/ollama/0",
                &OLLAMA_MODEL,
                "someone/coder:7b",
                4000,
                How::Trash(Vec::new()),
            ),
        ];
        for i in &items {
            tree.attach(i.key.clone(), i.entry());
        }
        let report = Report::new(&tree, Some(home.path()), &items);
        let caches = &report.caches;
        let docker = caches
            .groups
            .iter()
            .position(|g| g.tool == Some("Docker"))
            .unwrap();
        assert_eq!(caches.groups[docker].size, 5000);
        assert_eq!(caches.groups[docker].kept, 8000);
        assert_eq!(caches.groups[docker].section, Some(Section::Containers));
        // Ticking Docker takes its images, never its volumes.
        let ids = caches.ids_of(docker);
        assert_eq!(ids.len(), 1);
        assert!(!caches.is_kept(ids[0]));
        assert_eq!(caches.kept, 8000);
        let npm = tree.find(&home.path().join(".npm/_cacache")).unwrap();
        assert_eq!(caches.total, tree.node(npm).size + 5000 + 4000);
        assert_eq!(caches.section_kept(Section::Containers), 8000);
        assert!(!caches.rebuildable().iter().any(|&id| caches.is_kept(id)));

        // Ollama's models replace its folder; each is named as Ollama names it.
        let ollama = caches
            .groups
            .iter()
            .find(|g| g.tool == Some("Ollama"))
            .unwrap();
        assert_eq!(ollama.findings.len(), 1);
        let model = &caches.findings[ollama.findings[0]];
        assert_eq!(report.row_name(&tree, model), "someone/coder:7b");
        assert_eq!(report.tool_item(model).unwrap().kind.name, "Model");
    }
}
