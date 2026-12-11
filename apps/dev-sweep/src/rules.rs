//! What counts as junk: folders that developer tools rebuild on their own.
//!
//! A folder only counts when the project file that makes it is right beside it:
//! `target` only next to `Cargo.toml`, `node_modules` only next to `package.json`.
//! A folder that is merely named `build` is never junk. Once a folder counts, nothing
//! inside it is looked at again, so nested `node_modules` are counted once, as part of
//! the outermost. Symlinks are never folders here (the scanner does not follow them).

use sweep::scan::{NodeId, NodeKind, Tree};

/// The kind of tool a junk folder belongs to. Its position is its bin: 01 Node, 02 Rust…
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Ecosystem {
    Node,
    Rust,
    Python,
    Gradle,
    Apple,
    WebBuild,
    PythonCache,
}

impl Ecosystem {
    pub const ALL: [Ecosystem; 7] = [
        Ecosystem::Node,
        Ecosystem::Rust,
        Ecosystem::Python,
        Ecosystem::Gradle,
        Ecosystem::Apple,
        Ecosystem::WebBuild,
        Ecosystem::PythonCache,
    ];

    /// The bin (0 to 6) whose color and plate number this ecosystem uses.
    pub fn bin(self) -> usize {
        self as usize
    }

    pub fn label(self) -> &'static str {
        match self {
            Ecosystem::Node => "Node",
            Ecosystem::Rust => "Rust",
            Ecosystem::Python => "Python",
            Ecosystem::Gradle => "Java/Gradle",
            Ecosystem::Apple => "Apple",
            Ecosystem::WebBuild => "Web build",
            Ecosystem::PythonCache => "Python caches",
        }
    }
}

/// What must be true around a folder for it to count.
#[derive(Debug)]
pub enum Marker {
    /// One of these files sits in the same folder (`package.json` beside `node_modules`).
    Beside(&'static [&'static str]),
    /// Nothing: the folder's name alone is enough (`__pycache__`).
    None,
    /// The folder is directly inside a folder with this path ending (Xcode's
    /// `Developer/Xcode/DerivedData`); then every folder in it counts, whatever its name.
    Inside(&'static [&'static str]),
}

#[derive(Debug)]
pub struct Rule {
    /// The folder names this rule matches (ignored for `Marker::Inside`).
    pub folders: &'static [&'static str],
    pub marker: Marker,
    pub ecosystem: Ecosystem,
    /// How the folder comes back, shown in the review.
    pub regenerate: &'static str,
}

pub static RULES: &[Rule] = &[
    Rule {
        folders: &["node_modules"],
        marker: Marker::Beside(&["package.json"]),
        ecosystem: Ecosystem::Node,
        regenerate: "npm install (or pnpm install, yarn)",
    },
    Rule {
        folders: &["target"],
        marker: Marker::Beside(&["Cargo.toml"]),
        ecosystem: Ecosystem::Rust,
        regenerate: "cargo build",
    },
    Rule {
        folders: &[".venv", "venv"],
        marker: Marker::Beside(&["pyproject.toml", "requirements.txt", "setup.py"]),
        ecosystem: Ecosystem::Python,
        regenerate: "create the virtual environment again",
    },
    Rule {
        folders: &[".gradle", "build"],
        marker: Marker::Beside(&["build.gradle", "build.gradle.kts"]),
        ecosystem: Ecosystem::Gradle,
        regenerate: "gradle build",
    },
    Rule {
        folders: &["Pods"],
        marker: Marker::Beside(&["Podfile"]),
        ecosystem: Ecosystem::Apple,
        regenerate: "pod install",
    },
    Rule {
        folders: &[],
        marker: Marker::Inside(&["Developer", "Xcode", "DerivedData"]),
        ecosystem: Ecosystem::Apple,
        regenerate: "the next Xcode build",
    },
    Rule {
        folders: &[".next", ".nuxt", ".turbo", ".parcel-cache"],
        marker: Marker::Beside(&["package.json"]),
        ecosystem: Ecosystem::WebBuild,
        regenerate: "the next build",
    },
    Rule {
        folders: &["__pycache__", ".pytest_cache", ".mypy_cache"],
        marker: Marker::None,
        ecosystem: Ecosystem::PythonCache,
        regenerate: "made again automatically",
    },
];

/// One junk folder found in a scan.
#[derive(Debug, Clone, Copy)]
pub struct Finding {
    /// The junk folder.
    pub id: NodeId,
    /// The folder it belongs to: where its project file is (for DerivedData, the
    /// DerivedData folder itself).
    pub project: NodeId,
    pub rule: &'static Rule,
    pub size: u64,
}

/// Every junk folder in `tree`, largest first. Nothing inside a junk folder is reported.
pub fn find_junk(tree: &Tree) -> Vec<Finding> {
    let mut found = Vec::new();
    // A to-do list instead of recursion, because folders can be nested very deeply.
    let mut todo = vec![Tree::ROOT];
    while let Some(id) = todo.pop() {
        let node = tree.node(id);
        if id != Tree::ROOT
            && let Some(rule) = matching_rule(tree, id)
        {
            let project = node.parent.expect("only the root has no parent");
            found.push(Finding {
                id,
                project,
                rule,
                size: node.size,
            });
            continue;
        }
        todo.extend(
            node.children
                .iter()
                .copied()
                .filter(|&c| tree.node(c).kind == NodeKind::Dir),
        );
    }
    found.sort_by_key(|f| std::cmp::Reverse(f.size));
    found
}

/// The rule folder `id` matches, if any. `id` is a folder with a parent.
fn matching_rule(tree: &Tree, id: NodeId) -> Option<&'static Rule> {
    let node = tree.node(id);
    let parent = node.parent?;
    RULES.iter().find(|rule| match rule.marker {
        Marker::Inside(path) => ends_with(tree, parent, path),
        _ if !rule.folders.iter().any(|f| *node.name == **f) => false,
        Marker::None => true,
        Marker::Beside(markers) => tree.node(parent).children.iter().any(|&c| {
            let child = tree.node(c);
            matches!(child.kind, NodeKind::File | NodeKind::Symlink)
                && markers.iter().any(|m| *child.name == **m)
        }),
    })
}

/// Whether the path of folder `id` ends with the names in `path` (the last one is `id`'s
/// own name). Checks the cheap last name first; most folders stop there.
fn ends_with(tree: &Tree, id: NodeId, path: &[&str]) -> bool {
    let Some(last) = path.last() else {
        return false;
    };
    if id != Tree::ROOT && *tree.node(id).name != **last {
        return false;
    }
    let full = tree.path(id);
    let names: Vec<_> = full.iter().collect();
    names.len() >= path.len()
        && names[names.len() - path.len()..]
            .iter()
            .zip(path)
            .all(|(a, b)| **a == **b)
}
