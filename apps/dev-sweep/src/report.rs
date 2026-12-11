//! What a finished scan says: the junk folders, grouped into projects, with how much
//! space each takes and when each project was last touched.
//!
//! A project is the nearest enclosing git repository; outside any repository, the nearest
//! folder with a project file (package.json, Cargo.toml, …); failing that, the folder the
//! junk sits in. Xcode's DerivedData is one group of its own.

use crate::rules::{Ecosystem, Finding, Marker, RULES, find_junk};
use std::collections::{HashMap, HashSet};
use sweep::scan::{NodeId, NodeKind, Tree};

/// One project and its junk.
pub struct Project {
    /// The project's folder.
    pub id: NodeId,
    /// Its junk folders, as indexes into `Report::findings`, largest first.
    pub findings: Vec<usize>,
    /// The junk's total size.
    pub size: u64,
    /// The newest change to a file in the project outside its junk (and outside `.git`),
    /// in seconds since 1970; 0 when unknown.
    pub last_touched: u64,
    /// Its kinds of junk, largest first.
    pub ecosystems: Vec<Ecosystem>,
}

/// The junk of one scan, by project and by ecosystem.
pub struct Report {
    pub findings: Vec<Finding>,
    /// Largest first; a project's position here is its rank (bin, colored by project).
    pub projects: Vec<Project>,
    /// Each ecosystem found: its total size and how many folders, in bin order.
    pub ecosystems: Vec<(Ecosystem, u64, usize)>,
    pub total: u64,
    /// Junk folder id -> index into `findings`.
    finding_of: HashMap<NodeId, usize>,
    /// Junk folder id -> index into `projects`.
    project_of: HashMap<NodeId, usize>,
}

impl Report {
    pub fn new(tree: &Tree) -> Report {
        let findings = find_junk(tree);
        let junk: HashSet<NodeId> = findings.iter().map(|f| f.id).collect();

        // Group each finding under its project folder.
        let mut group_of_folder: HashMap<NodeId, NodeId> = HashMap::new();
        let mut groups: HashMap<NodeId, Vec<usize>> = HashMap::new();
        for (i, f) in findings.iter().enumerate() {
            let group = if matches!(f.rule.marker, Marker::Inside(_)) {
                f.project
            } else {
                *group_of_folder
                    .entry(f.project)
                    .or_insert_with(|| project_folder(tree, f.project))
            };
            groups.entry(group).or_default().push(i);
        }

        let mut projects: Vec<Project> = groups
            .into_iter()
            .map(|(id, mut members)| {
                members.sort_by(|&a, &b| findings[b].size.cmp(&findings[a].size));
                let size = members.iter().map(|&i| findings[i].size).sum();
                let mut by_kind: Vec<(Ecosystem, u64)> = Vec::new();
                for &i in &members {
                    let kind = findings[i].rule.ecosystem;
                    match by_kind.iter_mut().find(|(k, _)| *k == kind) {
                        Some((_, total)) => *total += findings[i].size,
                        None => by_kind.push((kind, findings[i].size)),
                    }
                }
                by_kind.sort_by_key(|k| std::cmp::Reverse(k.1));
                Project {
                    id,
                    findings: members,
                    size,
                    last_touched: last_touched(tree, id, &junk),
                    ecosystems: by_kind.into_iter().map(|(k, _)| k).collect(),
                }
            })
            .collect();
        projects.sort_by(|a, b| b.size.cmp(&a.size).then(a.id.cmp(&b.id)));

        let ecosystems = Ecosystem::ALL
            .iter()
            .filter_map(|&kind| {
                let of_kind = findings.iter().filter(|f| f.rule.ecosystem == kind);
                let (size, count) = of_kind.fold((0, 0), |(s, n), f| (s + f.size, n + 1));
                (count > 0).then_some((kind, size, count))
            })
            .collect();
        let finding_of = findings
            .iter()
            .enumerate()
            .map(|(i, f)| (f.id, i))
            .collect();
        let project_of = projects
            .iter()
            .enumerate()
            .flat_map(|(p, project)| project.findings.iter().map(move |&i| (i, p)))
            .map(|(i, p)| (findings[i].id, p))
            .collect();
        let total = findings.iter().map(|f| f.size).sum();
        Report {
            findings,
            projects,
            ecosystems,
            total,
            finding_of,
            project_of,
        }
    }

    /// The finding for junk folder `id`.
    pub fn finding(&self, id: NodeId) -> Option<&Finding> {
        self.finding_of.get(&id).map(|&i| &self.findings[i])
    }

    /// The rank (index into `projects`) of the project junk folder `id` belongs to.
    pub fn project_rank_of(&self, id: NodeId) -> Option<usize> {
        self.project_of.get(&id).copied()
    }

    /// The rank of the project whose folder is `id`.
    pub fn project_rank(&self, id: NodeId) -> Option<usize> {
        self.projects.iter().position(|p| p.id == id)
    }

    /// Junk folders in projects untouched for at least `seconds` before `now`.
    pub fn untouched_for(&self, seconds: u64, now: u64) -> Vec<NodeId> {
        self.projects
            .iter()
            .filter(|p| p.last_touched > 0 && now.saturating_sub(p.last_touched) >= seconds)
            .flat_map(|p| p.findings.iter().map(|&i| self.findings[i].id))
            .collect()
    }

    /// Every junk folder of one ecosystem.
    pub fn of_ecosystem(&self, kind: Ecosystem) -> Vec<NodeId> {
        self.findings
            .iter()
            .filter(|f| f.rule.ecosystem == kind)
            .map(|f| f.id)
            .collect()
    }

    /// The total size of junk folders `ids`.
    pub fn size_of(&self, ids: &[NodeId]) -> u64 {
        ids.iter()
            .filter_map(|&id| self.finding(id))
            .map(|f| f.size)
            .sum()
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
