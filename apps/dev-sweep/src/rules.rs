//! What counts as junk: folders that developer tools rebuild on their own, in two kinds.
//!
//! - In projects (`RULES`): build and dependency folders that belong to one project.
//! - Tool caches (`CACHES`): folders a tool keeps in your home folder for every project
//!   at once, such as npm's cache or Xcode's DerivedData.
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
}

#[derive(Debug)]
pub struct Rule {
    /// The folder names this rule matches (ignored for `Marker::Inside`).
    pub folders: &'static [&'static str],
    pub marker: Marker,
    pub ecosystem: Ecosystem,
    /// How the folder comes back, as a sentence ("Comes back with cargo build").
    pub regenerate: &'static str,
}

pub static RULES: &[Rule] = &[
    Rule {
        folders: &["node_modules"],
        marker: Marker::Beside(&["package.json"]),
        ecosystem: Ecosystem::Node,
        regenerate: "Comes back with npm install (or pnpm install, yarn)",
    },
    Rule {
        folders: &["target"],
        marker: Marker::Beside(&["Cargo.toml"]),
        ecosystem: Ecosystem::Rust,
        regenerate: "Comes back with cargo build",
    },
    Rule {
        folders: &[".venv", "venv"],
        marker: Marker::Beside(&["pyproject.toml", "requirements.txt", "setup.py"]),
        ecosystem: Ecosystem::Python,
        regenerate: "Comes back when you create the virtual environment again",
    },
    Rule {
        folders: &[".gradle", "build"],
        marker: Marker::Beside(&["build.gradle", "build.gradle.kts"]),
        ecosystem: Ecosystem::Gradle,
        regenerate: "Comes back with gradle build",
    },
    Rule {
        folders: &["Pods"],
        marker: Marker::Beside(&["Podfile"]),
        ecosystem: Ecosystem::Apple,
        regenerate: "Comes back with pod install",
    },
    Rule {
        folders: &[".next", ".nuxt", ".turbo", ".parcel-cache"],
        marker: Marker::Beside(&["package.json"]),
        ecosystem: Ecosystem::WebBuild,
        regenerate: "Comes back with the next build",
    },
    Rule {
        folders: &["__pycache__", ".pytest_cache", ".mypy_cache"],
        marker: Marker::None,
        ecosystem: Ecosystem::PythonCache,
        regenerate: "Comes back on its own",
    },
];

/// Where a tool cache shows in the Tool caches tab, in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Section {
    /// Download and build caches: npm, Gradle, DerivedData…
    Caches,
    /// Containers and simulators: Docker, Xcode's simulators and device support.
    Containers,
    /// Local AI models: Ollama, LM Studio, Hugging Face.
    Models,
}

impl Section {
    pub const ALL: [Section; 3] = [Section::Caches, Section::Containers, Section::Models];

    pub fn label(self) -> &'static str {
        match self {
            Section::Caches => "Download and build caches",
            Section::Containers => "Containers and simulators",
            Section::Models => "AI models",
        }
    }

    /// What one row of a tool in this section is, to count them ("3 models").
    pub fn item(self) -> &'static str {
        match self {
            Section::Caches => "cache",
            Section::Containers => "item",
            Section::Models => "model",
        }
    }
}

/// How a cache folder shows as rows: whole, or one row per folder inside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rows {
    /// The folder is one row, named by the cache's `name`.
    Whole,
    /// One row per folder inside (an OS version's device support files).
    Each,
    /// One row per folder two levels in: `<publisher>/<model>`, named by the model.
    Models,
    /// One row per Hugging Face repository (`models--org--name`), named "org/name".
    HubRepos,
}

/// A cache a developer tool keeps for all projects, at a fixed place in the home folder.
#[derive(Debug)]
pub struct Cache {
    /// The tool, as people know it ("npm", "Gradle").
    pub tool: &'static str,
    /// What it is, in a few words ("Download cache").
    pub name: &'static str,
    /// Where it is, under the home folder.
    pub path: &'static str,
    /// How it comes back, as a sentence.
    pub regenerate: &'static str,
    pub section: Section,
    pub rows: Rows,
    /// It comes back only by downloading it again, often many gigabytes: said plainly.
    pub download: bool,
}

/// A download or build cache: one folder, rebuilt or downloaded again by its tool.
const fn cache(
    tool: &'static str,
    name: &'static str,
    path: &'static str,
    regenerate: &'static str,
) -> Cache {
    Cache {
        tool,
        name,
        path,
        regenerate,
        section: Section::Caches,
        rows: Rows::Whole,
        download: false,
    }
}

/// Device support files for one kind of device, one row per OS version.
const fn device_support(path: &'static str) -> Cache {
    Cache {
        tool: "Simulators",
        name: "Device support files",
        path,
        regenerate: "Copied again from your device the next time you connect it",
        section: Section::Containers,
        rows: Rows::Each,
        download: false,
    }
}

/// A folder of local AI models.
const fn models(tool: &'static str, path: &'static str, rows: Rows) -> Cache {
    Cache {
        tool,
        name: "Models",
        path,
        regenerate: DOWNLOAD_AGAIN,
        section: Section::Models,
        rows,
        download: true,
    }
}

/// How an AI model comes back.
pub const DOWNLOAD_AGAIN: &str = "Comes back only by downloading it again";

/// The tool caches Dustpanda Dev knows, each safe to clear: the tool downloads or rebuilds
/// what it needs again. Left out on purpose: Maven's repository (it can hold artifacts
/// only built here), pnpm's store (projects link into it), Xcode's Archives (your own
/// builds), and Go's module cache (its files are read-only).
pub static CACHES: &[Cache] = &[
    cache(
        "Xcode",
        "DerivedData",
        "Library/Developer/Xcode/DerivedData",
        "Rebuilt by the next Xcode build",
    ),
    cache(
        "Gradle",
        "Caches",
        ".gradle/caches",
        "Downloaded again by the next Gradle build",
    ),
    cache(
        "Gradle",
        "Wrapper downloads",
        ".gradle/wrapper/dists",
        "Downloaded again by the next Gradle build",
    ),
    cache(
        "npm",
        "Download cache",
        ".npm/_cacache",
        "Downloaded again by the next npm install",
    ),
    cache(
        "Yarn",
        "Download cache",
        "Library/Caches/Yarn",
        "Downloaded again by the next yarn install",
    ),
    cache(
        "Yarn",
        "Download cache",
        ".cache/yarn",
        "Downloaded again by the next yarn install",
    ),
    cache(
        "Cargo",
        "Registry",
        ".cargo/registry",
        "Downloaded again by the next cargo build",
    ),
    cache(
        "Cargo",
        "Git checkouts",
        ".cargo/git",
        "Downloaded again by the next cargo build",
    ),
    cache(
        "pip",
        "Download cache",
        "Library/Caches/pip",
        "Downloaded again by the next pip install",
    ),
    cache(
        "pip",
        "Download cache",
        ".cache/pip",
        "Downloaded again by the next pip install",
    ),
    cache(
        "Homebrew",
        "Downloads",
        "Library/Caches/Homebrew",
        "Downloaded again when Homebrew next needs it",
    ),
    cache(
        "CocoaPods",
        "Pod cache",
        "Library/Caches/CocoaPods",
        "Downloaded again by the next pod install",
    ),
    cache(
        "Go",
        "Build cache",
        "Library/Caches/go-build",
        "Rebuilt by the next go build",
    ),
    cache(
        "Go",
        "Build cache",
        ".cache/go-build",
        "Rebuilt by the next go build",
    ),
    device_support("Library/Developer/Xcode/iOS DeviceSupport"),
    device_support("Library/Developer/Xcode/watchOS DeviceSupport"),
    device_support("Library/Developer/Xcode/tvOS DeviceSupport"),
    models("Ollama", ".ollama/models", Rows::Whole),
    models("LM Studio", ".lmstudio/models", Rows::Models),
    models("LM Studio", ".cache/lm-studio/models", Rows::Models),
    models("Hugging Face", ".cache/huggingface/hub", Rows::HubRepos),
];

/// What a junk folder is: a project's build folder, or a tool's cache.
#[derive(Debug, Clone, Copy)]
pub enum Kind {
    Project(&'static Rule),
    Cache(&'static Cache),
    /// Something a tool reported (see `tools`): its kind, and its index in the report's
    /// tool items.
    Tool(&'static Cache, u32),
}

/// One junk folder found in a scan.
#[derive(Debug, Clone, Copy)]
pub struct Finding {
    /// The junk folder.
    pub id: NodeId,
    /// The folder it sits in.
    pub project: NodeId,
    pub kind: Kind,
    pub size: u64,
    /// Dustpanda Dev doesn't clear it (Docker's volumes, simulators in use): shown and
    /// counted apart, never ticked.
    pub kept: bool,
}

impl Finding {
    /// How it comes back, as a sentence.
    pub fn regenerate(&self) -> &'static str {
        match self.kind {
            Kind::Project(rule) => rule.regenerate,
            Kind::Cache(cache) | Kind::Tool(cache, _) => cache.regenerate,
        }
    }

    /// The tool cache it belongs to, if it is one.
    pub fn cache(&self) -> Option<&'static Cache> {
        match self.kind {
            Kind::Cache(cache) | Kind::Tool(cache, _) => Some(cache),
            Kind::Project(_) => None,
        }
    }

    /// Whether it comes back only by downloading it again (an AI model).
    pub fn download(&self) -> bool {
        self.cache().is_some_and(|c| c.download)
    }

    /// Its ecosystem, for a project's build folder.
    pub fn ecosystem(&self) -> Option<Ecosystem> {
        match self.kind {
            Kind::Project(rule) => Some(rule.ecosystem),
            Kind::Cache(_) | Kind::Tool(..) => None,
        }
    }
}

/// The tool caches in `tree` (inside the scanned folder or attached to it), largest
/// first: a row per cache folder, or per folder inside it (see `Rows`). `home` is the
/// home folder the cache paths are under.
pub fn find_caches(tree: &Tree, home: &std::path::Path) -> Vec<Finding> {
    let mut found: Vec<Finding> = Vec::new();
    for cache in CACHES {
        let Some(top) = tree.find(&home.join(cache.path)) else {
            continue;
        };
        if top == Tree::ROOT || tree.node(top).kind != NodeKind::Dir {
            continue;
        }
        let ids = match cache.rows {
            Rows::Whole => vec![top],
            Rows::Each | Rows::HubRepos => folders_in(tree, top),
            Rows::Models => folders_in(tree, top)
                .into_iter()
                .flat_map(|publisher| folders_in(tree, publisher))
                .collect(),
        };
        for id in ids {
            if cache.rows == Rows::HubRepos && hub_repo_name(&tree.name(id)).is_none() {
                continue;
            }
            if found.iter().any(|f| f.id == id) {
                continue;
            }
            let node = tree.node(id);
            found.push(Finding {
                id,
                project: node.parent.unwrap_or(id),
                kind: Kind::Cache(cache),
                size: node.size,
                kept: false,
            });
        }
    }
    found.sort_by_key(|f| std::cmp::Reverse(f.size));
    found
}

/// The folders right inside `id`, leaving out hidden ones (".locks").
fn folders_in(tree: &Tree, id: NodeId) -> Vec<NodeId> {
    tree.node(id)
        .children
        .iter()
        .copied()
        .filter(|&c| {
            let child = tree.node(c);
            child.kind == NodeKind::Dir && !child.name.to_string_lossy().starts_with('.')
        })
        .collect()
}

/// A Hugging Face cache folder's repository: "models--openai--whisper" is
/// "openai/whisper"; a dataset or space says so ("squad (dataset)").
pub fn hub_repo_name(folder: &str) -> Option<String> {
    let (kind, rest) = folder.split_once("--")?;
    if rest.is_empty() {
        return None;
    }
    let name = rest.replace("--", "/");
    match kind {
        "models" => Some(name),
        "datasets" => Some(format!("{name} (dataset)")),
        "spaces" => Some(format!("{name} (space)")),
        _ => None,
    }
}

/// How a tool cache row is named: what the cache is ("Download cache"), or, for a row
/// per folder inside it, that folder ("iOS 17.5 (21F79)", "openai/whisper-large-v3").
pub fn cache_row_name(tree: &Tree, finding: &Finding) -> String {
    let Some(cache) = finding.cache() else {
        return tree.name(finding.id);
    };
    match cache.rows {
        Rows::Whole => cache.name.to_string(),
        Rows::HubRepos => {
            let folder = tree.name(finding.id);
            hub_repo_name(&folder).unwrap_or(folder)
        }
        Rows::Each | Rows::Models => tree.name(finding.id),
    }
}

/// Every build folder in `tree`'s scanned folder, largest first. Nothing inside a build
/// folder, or inside one of the folders in `skip` (the tool caches), is reported.
pub fn find_junk(tree: &Tree, skip: &[NodeId]) -> Vec<Finding> {
    let mut found = Vec::new();
    // Looked up for every folder: a set, so many tool caches don't slow the walk down.
    let skip: std::collections::HashSet<NodeId> = skip.iter().copied().collect();
    // A to-do list instead of recursion, because folders can be nested very deeply.
    let mut todo = vec![Tree::ROOT];
    while let Some(id) = todo.pop() {
        let node = tree.node(id);
        if skip.contains(&id) {
            continue;
        }
        if id != Tree::ROOT
            && let Some(rule) = matching_rule(tree, id)
        {
            let project = node.parent.expect("only the root has no parent");
            found.push(Finding {
                id,
                project,
                kind: Kind::Project(rule),
                size: node.size,
                kept: false,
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
        _ if !rule.folders.iter().any(|f| *node.name == **f) => false,
        Marker::None => true,
        Marker::Beside(markers) => tree.node(parent).children.iter().any(|&c| {
            let child = tree.node(c);
            matches!(child.kind, NodeKind::File | NodeKind::Symlink)
                && markers.iter().any(|m| *child.name == **m)
        }),
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;
    use sweep::scan::scanner::{Progress, ScanOptions, scan};

    /// A home folder holding `files` (path, size), scanned.
    pub(crate) fn scanned_home(files: &[(&str, usize)]) -> (tempfile::TempDir, Tree) {
        let home = tempfile::tempdir().unwrap();
        for (path, size) in files {
            let path = home.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, vec![1u8; *size]).unwrap();
        }
        let root = home.path().to_path_buf();
        let entry = scan(
            &root,
            &ScanOptions::default(),
            &Progress::default(),
            &AtomicBool::new(false),
        )
        .unwrap();
        (home, Tree::from_scan(root, entry))
    }

    fn rows(tree: &Tree, home: &std::path::Path) -> Vec<(&'static str, String)> {
        let mut rows: Vec<_> = find_caches(tree, home)
            .iter()
            .map(|f| (f.cache().unwrap().tool, cache_row_name(tree, f)))
            .collect();
        rows.sort();
        rows
    }

    #[test]
    fn device_support_is_a_row_per_os_version_for_every_kind_of_device() {
        let (home, tree) = scanned_home(&[
            (
                "Library/Developer/Xcode/iOS DeviceSupport/iOS 17.5 (21F79)/Symbols/a",
                3000,
            ),
            (
                "Library/Developer/Xcode/iOS DeviceSupport/iOS 16.4 (20E247)/Symbols/a",
                2000,
            ),
            ("Library/Developer/Xcode/iOS DeviceSupport/.DS_Store", 10),
            (
                "Library/Developer/Xcode/watchOS DeviceSupport/watchOS 10.2 (21S364)/a",
                1000,
            ),
            (
                "Library/Developer/Xcode/tvOS DeviceSupport/tvOS 17.0 (21J354)/a",
                1000,
            ),
        ]);
        let found = find_caches(&tree, home.path());
        assert!(
            found
                .iter()
                .all(|f| f.cache().unwrap().section == Section::Containers)
        );
        assert_eq!(
            rows(&tree, home.path()),
            [
                ("Simulators", "iOS 16.4 (20E247)".to_string()),
                ("Simulators", "iOS 17.5 (21F79)".to_string()),
                ("Simulators", "tvOS 17.0 (21J354)".to_string()),
                ("Simulators", "watchOS 10.2 (21S364)".to_string()),
            ]
        );
    }

    #[test]
    fn ai_models_are_a_row_per_model_and_say_they_download_again() {
        let (home, tree) = scanned_home(&[
            (
                ".cache/huggingface/hub/models--openai--whisper-large-v3/blobs/b",
                5000,
            ),
            (
                ".cache/huggingface/hub/datasets--rajpurkar--squad/blobs/b",
                1000,
            ),
            (
                ".cache/huggingface/hub/.locks/models--openai--whisper-large-v3/x.lock",
                1,
            ),
            (".cache/huggingface/hub/version.txt", 1),
            (
                ".lmstudio/models/lmstudio-community/Mistral-7B-GGUF/m.gguf",
                4000,
            ),
            (".lmstudio/models/bartowski/Qwen2.5-7B-GGUF/q.gguf", 3000),
            (
                ".cache/lm-studio/models/TheBloke/Llama-2-7B-GGUF/l.gguf",
                2000,
            ),
            (".ollama/models/blobs/sha256-abc", 6000),
        ]);
        assert_eq!(
            rows(&tree, home.path()),
            [
                ("Hugging Face", "openai/whisper-large-v3".to_string()),
                ("Hugging Face", "rajpurkar/squad (dataset)".to_string()),
                ("LM Studio", "Llama-2-7B-GGUF".to_string()),
                ("LM Studio", "Mistral-7B-GGUF".to_string()),
                ("LM Studio", "Qwen2.5-7B-GGUF".to_string()),
                ("Ollama", "Models".to_string()),
            ]
        );
        let found = find_caches(&tree, home.path());
        for f in &found {
            assert!(f.download(), "{:?} should download again", tree.name(f.id));
            assert_eq!(f.cache().unwrap().section, Section::Models);
            assert_eq!(f.regenerate(), DOWNLOAD_AGAIN);
        }
    }

    #[test]
    fn download_and_build_caches_stay_one_row_each_in_their_own_section() {
        let (home, tree) = scanned_home(&[
            (".npm/_cacache/content-v2/x", 1000),
            ("Library/Developer/Xcode/DerivedData/App-abc/Build/x", 2000),
        ]);
        let found = find_caches(&tree, home.path());
        assert_eq!(found.len(), 2);
        for f in &found {
            assert_eq!(f.cache().unwrap().section, Section::Caches);
            assert!(!f.download());
        }
    }

    #[test]
    fn hub_repo_names() {
        assert_eq!(
            hub_repo_name("models--org--name").as_deref(),
            Some("org/name")
        );
        assert_eq!(hub_repo_name("models--gpt2").as_deref(), Some("gpt2"));
        assert_eq!(
            hub_repo_name("spaces--a--b").as_deref(),
            Some("a/b (space)")
        );
        assert_eq!(hub_repo_name("version.txt"), None);
        assert_eq!(hub_repo_name("other--a--b"), None);
        assert_eq!(hub_repo_name("models--"), None);
    }

    /// Build-folder names on their own are not junk: the project's own file must sit
    /// beside them, and nothing inside a match is reported again.
    #[test]
    fn folders_without_their_project_file_are_not_junk() {
        let (_home, tree) = scanned_home(&[
            ("mine/target/notes.txt", 10),
            ("mine/build/report.pdf", 10),
            ("mine/.venv/data", 10),
            ("mine/node_modules/a.js", 10),
            ("dirmarker/Cargo.toml/inside", 10),
            ("dirmarker/target/x", 10),
            ("app/package.json", 10),
            ("app/node_modules/dep/package.json", 10),
            ("app/node_modules/dep/node_modules/x.js", 10),
        ]);
        let found: Vec<String> = find_junk(&tree, &[])
            .iter()
            .map(|f| {
                tree.path(f.id)
                    .strip_prefix(tree.path(Tree::ROOT))
                    .unwrap()
                    .display()
                    .to_string()
            })
            .collect();
        assert_eq!(found, ["app/node_modules"]);
    }

    /// What is skipped (looked up in a set) is not searched; the rest still is.
    #[test]
    fn skipped_folders_are_not_searched() {
        let (_home, tree) = scanned_home(&[
            ("app/package.json", 10),
            ("app/node_modules/a.js", 10),
            ("tool/cache/package.json", 10),
            ("tool/cache/node_modules/b.js", 10),
        ]);
        let cache = tree
            .find(&tree.path(Tree::ROOT).join("tool/cache"))
            .unwrap();
        let found: Vec<NodeId> = find_junk(&tree, &[cache]).iter().map(|f| f.id).collect();
        let app = tree
            .find(&tree.path(Tree::ROOT).join("app/node_modules"))
            .unwrap();
        assert_eq!(found, [app]);
        assert_eq!(find_junk(&tree, &[]).len(), 2);
    }
}
