//! Finding apps and what they leave behind. No UI, and nothing here removes anything.
//!
//! An app keeps files outside its bundle, named after its bundle id
//! (`com.docker.docker`, `com.docker.docker.plist`) or its name (`Docker`), in a known set
//! of places in your Library and in /Library. `leftovers_of` finds those for one app;
//! `orphans` finds the same kind of files whose app is no longer on the computer.
//!
//! Matching is strict on purpose: a file that only looks related is left out, since
//! removing the wrong app's settings is worse than leaving a small file behind.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

/// The kinds of places apps keep files in, each with its folder inside a Library.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    App,
    Containers,
    GroupContainers,
    AppSupport,
    Caches,
    Preferences,
    Logs,
    SavedState,
    HttpStorages,
    WebKit,
    Cookies,
    AppScripts,
    LaunchAgents,
    LaunchDaemons,
    HelperTools,
}

impl Kind {
    /// What the place holds, as people say it ("Containers", "Settings").
    pub fn label(self) -> &'static str {
        match self {
            Kind::App => "The app",
            Kind::Containers => "Container",
            Kind::GroupContainers => "Shared container",
            Kind::AppSupport => "App data",
            Kind::Caches => "Caches",
            Kind::Preferences => "Settings",
            Kind::Logs => "Logs",
            Kind::SavedState => "Saved windows",
            Kind::HttpStorages => "Web storage",
            Kind::WebKit => "Web data",
            Kind::Cookies => "Cookies",
            Kind::AppScripts => "Scripts",
            Kind::LaunchAgents => "Starts at login",
            Kind::LaunchDaemons => "Runs in the background",
            Kind::HelperTools => "Helper tool",
        }
    }
}

/// Whose Library a place is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Domain {
    /// ~/Library: yours, removed without asking for a password.
    User,
    /// /Library: shared by everyone on the computer, removing asks for a password.
    System,
}

/// A place apps keep files in.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub kind: Kind,
    pub domain: Domain,
    /// The folder, inside the Library.
    pub folder: &'static str,
}

/// Every place `leftovers_of` looks in.
pub const SPOTS: &[Spot] = &[
    Spot {
        kind: Kind::Containers,
        domain: Domain::User,
        folder: "Containers",
    },
    Spot {
        kind: Kind::GroupContainers,
        domain: Domain::User,
        folder: "Group Containers",
    },
    Spot {
        kind: Kind::AppSupport,
        domain: Domain::User,
        folder: "Application Support",
    },
    Spot {
        kind: Kind::Caches,
        domain: Domain::User,
        folder: "Caches",
    },
    Spot {
        kind: Kind::Preferences,
        domain: Domain::User,
        folder: "Preferences",
    },
    Spot {
        kind: Kind::Logs,
        domain: Domain::User,
        folder: "Logs",
    },
    Spot {
        kind: Kind::SavedState,
        domain: Domain::User,
        folder: "Saved Application State",
    },
    Spot {
        kind: Kind::HttpStorages,
        domain: Domain::User,
        folder: "HTTPStorages",
    },
    Spot {
        kind: Kind::WebKit,
        domain: Domain::User,
        folder: "WebKit",
    },
    Spot {
        kind: Kind::Cookies,
        domain: Domain::User,
        folder: "Cookies",
    },
    Spot {
        kind: Kind::AppScripts,
        domain: Domain::User,
        folder: "Application Scripts",
    },
    Spot {
        kind: Kind::LaunchAgents,
        domain: Domain::User,
        folder: "LaunchAgents",
    },
    Spot {
        kind: Kind::AppSupport,
        domain: Domain::System,
        folder: "Application Support",
    },
    Spot {
        kind: Kind::Caches,
        domain: Domain::System,
        folder: "Caches",
    },
    Spot {
        kind: Kind::Preferences,
        domain: Domain::System,
        folder: "Preferences",
    },
    Spot {
        kind: Kind::Logs,
        domain: Domain::System,
        folder: "Logs",
    },
    Spot {
        kind: Kind::LaunchAgents,
        domain: Domain::System,
        folder: "LaunchAgents",
    },
    Spot {
        kind: Kind::LaunchDaemons,
        domain: Domain::System,
        folder: "LaunchDaemons",
    },
    Spot {
        kind: Kind::HelperTools,
        domain: Domain::System,
        folder: "PrivilegedHelperTools",
    },
];

/// Where to look. The real computer's are `Places::here()`; tests use a made-up one.
#[derive(Clone, Debug)]
pub struct Places {
    /// Your home folder (its Library is the user Library).
    pub home: PathBuf,
    /// The computer's root, "/" (its Library is /Library, and /Applications is in it).
    pub root: PathBuf,
}

/// An installed app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct App {
    /// The name people know it by ("Docker").
    pub name: String,
    /// Its bundle id ("com.docker.docker"), when its Info.plist has one.
    pub bundle_id: Option<String>,
    /// Other names its files may use: its display and bundle names ("Docker Desktop").
    /// Never its executable's name, which is often a shared one ("Electron", "Python")
    /// that would claim folders other apps use too.
    pub aliases: Vec<String>,
    /// The `.app` bundle.
    pub path: PathBuf,
}

/// How a file was matched to an app, from least to most sure.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Claim {
    /// Named after another name the app goes by ("Docker Desktop").
    Alias,
    /// Named after the app ("Docker").
    Name,
    /// Named after the app's vendor, which has no other app installed ("com.docker.vmnetd").
    Vendor,
    /// Named after the app's bundle id ("com.docker.docker.plist").
    Id,
}

/// One file or folder an app keeps outside its bundle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Leftover {
    pub path: PathBuf,
    pub kind: Kind,
    pub domain: Domain,
    /// How sure the match is.
    pub claim: Claim,
}

/// What a removed app left behind: the bundle id its files are named after, a name made
/// from it, and the files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Orphan {
    pub bundle_id: String,
    pub name: String,
    pub leftovers: Vec<Leftover>,
}

impl Places {
    /// This computer's home folder and root.
    pub fn here() -> Option<Places> {
        let home = std::env::var_os("HOME").map(PathBuf::from)?;
        Some(Places {
            home,
            root: PathBuf::from("/"),
        })
    }

    /// The Library a place is in.
    pub fn library(&self, domain: Domain) -> PathBuf {
        match domain {
            Domain::User => self.home.join("Library"),
            Domain::System => self.root.join("Library"),
        }
    }

    /// Whether `path` is something Dustpanda Apps may remove: an item directly inside one of
    /// the Library folders it looks in, or an app bundle in an app folder (or one folder
    /// down). Never a Library folder itself, the disk, or anything reached through "..".
    pub fn may_remove(&self, path: &Path) -> bool {
        use std::path::Component;
        let plain = path.is_absolute()
            && path
                .components()
                .all(|c| matches!(c, Component::RootDir | Component::Normal(_)));
        let Some(parent) = path.parent().filter(|_| plain) else {
            return false;
        };
        let in_spot = SPOTS
            .iter()
            .any(|spot| parent == self.library(spot.domain).join(spot.folder));
        let is_bundle = path.extension().is_some_and(|e| e == "app")
            && self
                .app_folders()
                .iter()
                .any(|folder| parent == folder || parent.parent() == Some(folder.as_path()));
        in_spot || is_bundle
    }

    /// The folders apps are installed in: /Applications (and its folders, one level
    /// down, like /Applications/Utilities) and ~/Applications.
    pub fn app_folders(&self) -> Vec<PathBuf> {
        vec![
            self.root.join("Applications"),
            self.home.join("Applications"),
        ]
    }
}

/// Names too short or too common to say a folder is an app's.
const COMMON_NAMES: &[&str] = &[
    "helper",
    "update",
    "updater",
    "support",
    "data",
    "cache",
    "caches",
    "logs",
    "plugins",
    "agent",
    "daemon",
    "launcher",
    "service",
    "client",
    "desktop",
    "app",
    "application",
    "temp",
    "tmp",
    "backup",
    "settings",
    "config",
    "default",
    "shared",
    "common",
    "storage",
];

/// Last parts of a bundle id that say less than the part before them.
const GENERIC_PARTS: &[&str] = &[
    "client",
    "mac",
    "macos",
    "osx",
    "app",
    "desktop",
    "helper",
    "agent",
    "launcher",
    "main",
    "application",
    "ui",
    "shipit",
];

/// Bundle ids that are not removable apps: Apple's (the system's own) and frameworks
/// many apps ship inside them.
const NOT_APPS: &[&str] = &["com.apple", "org.sparkle-project"];

/// What file names add to the bundle id they are named after.
const ID_SUFFIXES: &[&str] = &[".plist", ".savedState", ".binarycookies"];

/// Reads an app bundle's name and bundle id from its Info.plist.
pub fn read_app(path: &Path) -> Option<App> {
    let info = plist::Value::from_file(path.join("Contents/Info.plist")).ok()?;
    let info = info.as_dictionary()?;
    let text = |key: &str| {
        info.get(key)
            .and_then(|v| v.as_string())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    };
    let name = path.file_stem()?.to_string_lossy().into_owned();
    let mut aliases: Vec<String> = Vec::new();
    for alias in [text("CFBundleDisplayName"), text("CFBundleName")]
        .into_iter()
        .flatten()
    {
        let new = !alias.eq_ignore_ascii_case(&name)
            && !aliases.iter().any(|a| a.eq_ignore_ascii_case(&alias));
        if new {
            aliases.push(alias);
        }
    }
    Some(App {
        name,
        bundle_id: text("CFBundleIdentifier"),
        aliases,
        path: path.to_path_buf(),
    })
}

/// Every app in the app folders, by name.
pub fn installed(places: &Places) -> Vec<App> {
    let is_app = |p: &Path| p.extension().is_some_and(|e| e == "app");
    let mut found = Vec::new();
    for folder in places.app_folders() {
        for entry in entries(&folder) {
            if is_app(&entry) {
                found.extend(read_app(&entry));
            } else if entry.is_dir() && !is_hidden(&entry) {
                // One folder down, like /Applications/Utilities.
                found.extend(
                    entries(&entry)
                        .into_iter()
                        .filter(|p| is_app(p))
                        .filter_map(|p| read_app(&p)),
                );
            }
        }
    }
    found.sort_by_cached_key(|app| (app.name.to_lowercase(), app.path.clone()));
    found.dedup_by(|a, b| a.path == b.path);
    found
}

/// The entries of a folder (none when it can't be read).
fn entries(folder: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(folder)
        .map(|dir| dir.flatten().map(|e| e.path()).collect())
        .unwrap_or_default()
}

fn is_hidden(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|n| n.to_string_lossy().starts_with('.'))
}

/// True when `name` is `id` or starts with it and a dot ("com.docker.docker.plist").
fn named_after(name: &str, id: &str) -> bool {
    name == id
        || name
            .strip_prefix(id)
            .is_some_and(|rest| rest.starts_with('.'))
}

/// A group container's name without its "group." or team prefix ("9BNSXJN65R.").
fn without_group_prefix(name: &str) -> &str {
    let name = match name.split_once('.') {
        Some((team, rest))
            if team.len() == 10
                && team
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()) =>
        {
            rest
        }
        _ => name,
    };
    name.strip_prefix("groups.")
        .or_else(|| name.strip_prefix("group."))
        .unwrap_or(name)
}

/// The first two parts of a bundle id ("com.docker"), when it has three or more and the
/// vendor is not Apple, whose ids are shared by the whole system.
fn vendor(id: &str) -> Option<String> {
    let parts: Vec<&str> = id.split('.').collect();
    let vendor = format!("{}.{}", parts.first()?, parts.get(1)?);
    (parts.len() >= 3 && vendor != "com.apple").then_some(vendor)
}

/// Whether one of `ids` (lowercase) other than `own` is from `vendor`.
fn vendor_has_others(vendor: &str, own: &str, ids: &HashSet<String>) -> bool {
    ids.iter().any(|other| {
        let other = other.to_lowercase();
        other != own && named_after(&other, vendor)
    })
}

/// Whether a file or folder named `name` in a place of kind `kind` belongs to `app`.
/// `others` are the bundle ids of every other installed app, so files a vendor's apps
/// share (`group.com.microsoft`) are only matched when no other app of theirs is installed.
pub fn belongs(name: &str, kind: Kind, app: &App, others: &HashSet<String>) -> bool {
    claim(name, kind, app, others).is_some()
}

/// How `name` matches `app`, when it does (see `belongs`).
pub fn claim(name: &str, kind: Kind, app: &App, others: &HashSet<String>) -> Option<Claim> {
    let lower = name.to_lowercase();
    if let Some(id) = app.bundle_id.as_deref().map(str::to_lowercase) {
        let bare = match kind {
            Kind::GroupContainers => without_group_prefix(name).to_lowercase(),
            _ => lower.clone(),
        };
        if named_after(&bare, &id) {
            return Some(Claim::Id);
        }
        // Launch items, helper tools and group containers are often named for the vendor.
        let by_vendor = matches!(
            kind,
            Kind::GroupContainers | Kind::LaunchAgents | Kind::LaunchDaemons | Kind::HelperTools
        );
        if by_vendor
            && let Some(vendor) = vendor(&id)
            && named_after(&bare, &vendor)
            && !vendor_has_others(&vendor, &id, others)
        {
            return Some(Claim::Vendor);
        }
    }
    // Only these places name folders after the app itself.
    if !matches!(kind, Kind::AppSupport | Kind::Caches | Kind::Logs) {
        return None;
    }
    let usable =
        |n: &String| n.chars().count() >= 4 && !COMMON_NAMES.contains(&n.to_lowercase().as_str());
    if usable(&app.name) && app.name.to_lowercase() == lower {
        return Some(Claim::Name);
    }
    app.aliases
        .iter()
        .any(|n| usable(n) && n.to_lowercase() == lower)
        .then_some(Claim::Alias)
}

/// What `app` keeps outside its bundle.
pub fn leftovers_of(places: &Places, app: &App, others: &HashSet<String>) -> Vec<Leftover> {
    let mut found: Vec<Leftover> = Vec::new();
    for spot in SPOTS {
        for path in entries(&places.library(spot.domain).join(spot.folder)) {
            let Some(name) = path.file_name().map(|n| n.to_string_lossy().into_owned()) else {
                continue;
            };
            if let Some(claim) = claim(&name, spot.kind, app, others)
                && !found.iter().any(|l| l.path == path)
            {
                found.push(Leftover {
                    path,
                    kind: spot.kind,
                    domain: spot.domain,
                    claim,
                });
            }
        }
    }
    found
}

/// Files in your Library named after an app that is no longer on the computer. `known`
/// is every bundle id of an app that is (installed or anywhere else on the disk).
pub fn orphans(places: &Places, known: &HashSet<String>) -> Vec<Orphan> {
    let known: HashSet<String> = known.iter().map(|id| id.to_lowercase()).collect();
    let still_used = |id: &str| {
        known
            .iter()
            .any(|k| named_after(id, k) || named_after(k, id))
            || vendor(id).is_some_and(|v| vendor_has_others(&v, id, &known))
    };
    let mut groups: BTreeMap<String, Orphan> = BTreeMap::new();
    for spot in SPOTS.iter().filter(|s| s.domain == Domain::User) {
        for path in entries(&places.library(spot.domain).join(spot.folder)) {
            let Some(name) = path.file_name().map(|n| n.to_string_lossy().into_owned()) else {
                continue;
            };
            let name = match spot.kind {
                Kind::GroupContainers => without_group_prefix(&name),
                _ => &name,
            };
            let Some(id) = bundle_id_in(name) else {
                continue;
            };
            let key = id.to_lowercase();
            let not_an_app = NOT_APPS.iter().any(|prefix| named_after(&key, prefix));
            if not_an_app || still_used(&key) {
                continue;
            }
            let orphan = groups.entry(key).or_insert_with(|| Orphan {
                name: name_from_id(&id),
                bundle_id: id,
                leftovers: Vec::new(),
            });
            orphan.leftovers.push(Leftover {
                path,
                kind: spot.kind,
                domain: spot.domain,
                claim: Claim::Id,
            });
        }
    }
    groups.into_values().collect()
}

/// The bundle id a file is named after, when its name is one ("com.docker.docker.plist"
/// is "com.docker.docker").
pub fn bundle_id_in(name: &str) -> Option<String> {
    let id = ID_SUFFIXES
        .iter()
        .find_map(|suffix| name.strip_suffix(suffix))
        .unwrap_or(name);
    let parts: Vec<&str> = id.split('.').collect();
    let good_part = |p: &&str| {
        !p.is_empty()
            && p.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    };
    let starts_with_letter = id.chars().next().is_some_and(|c| c.is_ascii_alphabetic());
    (parts.len() >= 3 && parts.iter().all(good_part) && starts_with_letter).then(|| id.to_string())
}

/// A name for a removed app, made from its bundle id ("com.hnc.Discord" is "Discord").
pub fn name_from_id(bundle_id: &str) -> String {
    let parts: Vec<&str> = bundle_id.split('.').filter(|p| !p.is_empty()).collect();
    // The last part that says something, but never the vendor's domain ("com").
    let name = parts
        .iter()
        .skip(1)
        .rev()
        .find(|p| !GENERIC_PARTS.contains(&p.to_lowercase().as_str()))
        .or(parts.last())
        .copied()
        .unwrap_or(bundle_id);
    let mut chars = name.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// The date `mdls -raw` prints ("2025-03-01 10:22:11 +0000"), in seconds since 1970.
pub fn parse_mdls_date(text: &str) -> Option<u64> {
    let mut words = text.split_whitespace();
    let (date, time, zone) = (words.next()?, words.next()?, words.next()?);
    let numbers =
        |s: &str, sep: char| -> Option<Vec<i64>> { s.split(sep).map(|n| n.parse().ok()).collect() };
    let (d, t) = (numbers(date, '-')?, numbers(time, ':')?);
    let [year, month, day] = <[i64; 3]>::try_from(d).ok()?;
    let [hour, minute, second] = <[i64; 3]>::try_from(t).ok()?;
    let sign = match zone.chars().next()? {
        '+' => 1,
        '-' => -1,
        _ => return None,
    };
    let zone: i64 = zone.get(1..)?.parse().ok()?;
    let offset = sign * ((zone / 100) * 3600 + (zone % 100) * 60);
    let secs =
        days_from_civil(year, month, day) * 86_400 + hour * 3600 + minute * 60 + second - offset;
    u64::try_from(secs).ok()
}

/// Days since 1970-01-01 for a date (Howard Hinnant's algorithm).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let month_index = (month + 9) % 12;
    let day_of_year = (153 * month_index + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn only_leftovers_and_app_bundles_may_be_removed() {
        let places = Places {
            home: "/Users/sam".into(),
            root: "/".into(),
        };
        for allowed in [
            "/Library/LaunchDaemons/com.docker.vmnetd.plist",
            "/Library/Application Support/Docker",
            "/Users/sam/Library/Containers/com.docker.docker",
            "/Applications/Docker.app",
            "/Applications/Utilities/Tool.app",
            "/Users/sam/Applications/Tool.app",
        ] {
            assert!(places.may_remove(Path::new(allowed)), "{allowed}");
        }
        for refused in [
            "/",
            "/Library",
            "/Library/LaunchDaemons",
            "/Users/sam/Library",
            "/Users/sam",
            "/Applications",
            "/Applications/Utilities",
            "/Applications/Docker.app/Contents",
            "/Applications/notes.txt",
            "/Library/Caches/../../etc",
            "/System/Library/Caches/thing",
            "Library/Caches/thing",
        ] {
            assert!(!places.may_remove(Path::new(refused)), "{refused}");
        }
    }

    /// A made-up computer: a home folder and a root, both empty.
    fn computer() -> (tempfile::TempDir, Places) {
        let dir = tempfile::tempdir().unwrap();
        let places = Places {
            home: dir.path().join("home"),
            root: dir.path().join("root"),
        };
        fs::create_dir_all(&places.home).unwrap();
        fs::create_dir_all(&places.root).unwrap();
        (dir, places)
    }

    /// Puts an app at `folder/name.app` with this bundle id and executable.
    fn install(folder: &Path, name: &str, id: &str, executable: &str) -> PathBuf {
        let app = folder.join(format!("{name}.app"));
        fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        let plist = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>{id}</string>
<key>CFBundleName</key><string>{name}</string>
<key>CFBundleExecutable</key><string>{executable}</string>
</dict></plist>"#
        );
        fs::write(app.join("Contents/Info.plist"), plist).unwrap();
        fs::write(
            app.join(format!("Contents/MacOS/{executable}")),
            vec![0u8; 5000],
        )
        .unwrap();
        app
    }

    /// Makes a file (when `name` has an extension) or folder in a Library.
    fn put(places: &Places, domain: Domain, folder: &str, name: &str) -> PathBuf {
        let path = places.library(domain).join(folder).join(name);
        if Path::new(name).extension().is_some() {
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, b"x").unwrap();
        } else {
            fs::create_dir_all(&path).unwrap();
            fs::write(path.join("data"), b"x").unwrap();
        }
        path
    }

    fn docker() -> App {
        App {
            name: "Docker".into(),
            bundle_id: Some("com.docker.docker".into()),
            aliases: vec!["Docker Desktop".into()],
            path: PathBuf::from("/Applications/Docker.app"),
        }
    }

    fn none() -> HashSet<String> {
        HashSet::new()
    }

    #[test]
    fn an_app_bundle_gives_its_name_and_bundle_id() {
        let (_dir, places) = computer();
        let path = install(
            &places.root.join("Applications"),
            "Docker",
            "com.docker.docker",
            "com.docker.backend",
        );
        let app = read_app(&path).unwrap();
        assert_eq!(app.name, "Docker");
        assert_eq!(app.bundle_id.as_deref(), Some("com.docker.docker"));
        // The executable's name is not one of its names.
        assert!(app.aliases.is_empty(), "{:?}", app.aliases);
        assert_eq!(app.path, path);
    }

    /// An app built on a shared runtime is not given the runtime's folders.
    #[test]
    fn an_executable_named_after_a_runtime_claims_nothing() {
        let (_dir, places) = computer();
        let path = install(
            &places.root.join("Applications"),
            "Notely",
            "com.example.notely",
            "Electron",
        );
        let app = read_app(&path).unwrap();
        put(&places, Domain::User, "Application Support", "Electron");
        put(&places, Domain::User, "Caches", "Electron");
        let found = leftovers_of(&places, &app, &none());
        assert!(
            found
                .iter()
                .all(|l| l.path.file_name().unwrap() != "Electron"),
            "{found:?}"
        );
        assert_eq!(claim("Electron", Kind::AppSupport, &app, &none()), None);
    }

    #[test]
    fn a_folder_without_an_info_plist_is_not_an_app() {
        let (_dir, places) = computer();
        let fake = places.root.join("Applications/Broken.app");
        fs::create_dir_all(&fake).unwrap();
        assert_eq!(read_app(&fake), None);
    }

    #[test]
    fn apps_are_found_in_both_app_folders_and_one_folder_down() {
        let (_dir, places) = computer();
        let apps = places.root.join("Applications");
        install(&apps, "Zoom", "us.zoom.xos", "zoom.us");
        install(
            &apps.join("Utilities"),
            "Tuner",
            "com.example.tuner",
            "Tuner",
        );
        install(
            &places.home.join("Applications"),
            "Notes Plus",
            "com.example.notesplus",
            "NotesPlus",
        );
        // Inside another app's bundle is not installed on its own.
        install(
            &apps.join("Zoom.app/Contents/Frameworks"),
            "Helper",
            "us.zoom.helper",
            "Helper",
        );
        let names: Vec<String> = installed(&places).into_iter().map(|a| a.name).collect();
        assert_eq!(names, ["Notes Plus", "Tuner", "Zoom"]);
    }

    #[test]
    fn files_named_after_the_bundle_id_belong_to_the_app() {
        let app = docker();
        assert!(belongs(
            "com.docker.docker",
            Kind::Containers,
            &app,
            &none()
        ));
        assert!(belongs(
            "com.docker.docker.plist",
            Kind::Preferences,
            &app,
            &none()
        ));
        assert!(belongs(
            "com.docker.docker.savedState",
            Kind::SavedState,
            &app,
            &none()
        ));
        assert!(belongs("COM.DOCKER.DOCKER", Kind::Caches, &app, &none()));
    }

    #[test]
    fn a_longer_bundle_id_that_only_starts_the_same_is_another_app() {
        let app = docker();
        assert!(!belongs(
            "com.docker.dockerless",
            Kind::Caches,
            &app,
            &none()
        ));
        assert!(!belongs("com.docker", Kind::Caches, &app, &none()));
    }

    #[test]
    fn folders_named_after_the_app_belong_to_it_where_apps_use_names() {
        let app = docker();
        assert!(belongs("Docker", Kind::AppSupport, &app, &none()));
        assert!(belongs("Docker Desktop", Kind::Logs, &app, &none()));
        assert!(belongs("docker", Kind::Caches, &app, &none()));
        // Preferences and launch items always use bundle ids; a bare name there is something else.
        assert!(!belongs("Docker", Kind::Preferences, &app, &none()));
        assert!(!belongs("Dockerfile", Kind::AppSupport, &app, &none()));
    }

    #[test]
    fn very_short_or_common_names_never_match_by_name() {
        let mut app = docker();
        app.name = "Go".into();
        app.aliases = vec!["Helper".into()];
        assert!(!belongs("Go", Kind::AppSupport, &app, &none()));
        assert!(!belongs("Helper", Kind::Caches, &app, &none()));
    }

    #[test]
    fn group_containers_match_with_a_team_or_group_prefix() {
        let app = docker();
        assert!(belongs(
            "9BNSXJN65R.com.docker.docker",
            Kind::GroupContainers,
            &app,
            &none()
        ));
        assert!(belongs(
            "group.com.docker.docker",
            Kind::GroupContainers,
            &app,
            &none()
        ));
    }

    #[test]
    fn what_a_vendor_shares_belongs_to_its_only_installed_app() {
        let app = docker();
        assert!(belongs(
            "group.com.docker",
            Kind::GroupContainers,
            &app,
            &none()
        ));
        assert!(belongs(
            "com.docker.vmnetd.plist",
            Kind::LaunchDaemons,
            &app,
            &none()
        ));
        assert!(belongs(
            "com.docker.vmnetd",
            Kind::HelperTools,
            &app,
            &none()
        ));
        // Another Docker app is installed: the shared files are left alone.
        let others: HashSet<String> = ["com.docker.compose-ui".to_string()].into();
        assert!(!belongs(
            "group.com.docker",
            Kind::GroupContainers,
            &app,
            &others
        ));
        assert!(!belongs(
            "com.docker.vmnetd.plist",
            Kind::LaunchDaemons,
            &app,
            &others
        ));
    }

    #[test]
    fn apple_is_never_treated_as_one_vendor() {
        let mut app = docker();
        app.bundle_id = Some("com.apple.iWork.Pages".into());
        app.name = "Pages".into();
        assert!(belongs(
            "com.apple.iWork.Pages.plist",
            Kind::Preferences,
            &app,
            &none()
        ));
        assert!(!belongs(
            "com.apple.Safari.plist",
            Kind::Preferences,
            &app,
            &none()
        ));
        assert!(!belongs(
            "com.apple.something.plist",
            Kind::LaunchAgents,
            &app,
            &none()
        ));
    }

    #[test]
    fn leftovers_are_found_in_both_libraries() {
        let (_dir, places) = computer();
        let containers = put(&places, Domain::User, "Containers", "com.docker.docker");
        let support = put(
            &places,
            Domain::User,
            "Application Support",
            "Docker Desktop",
        );
        let prefs = put(
            &places,
            Domain::User,
            "Preferences",
            "com.docker.docker.plist",
        );
        let daemon = put(
            &places,
            Domain::System,
            "LaunchDaemons",
            "com.docker.vmnetd.plist",
        );
        put(&places, Domain::User, "Caches", "com.spotify.client");
        put(
            &places,
            Domain::User,
            "Preferences",
            "com.docker.dockerless.plist",
        );

        let mut found = leftovers_of(&places, &docker(), &none());
        found.sort_by(|a, b| a.path.cmp(&b.path));
        let mut expected = vec![
            Leftover {
                path: containers,
                kind: Kind::Containers,
                domain: Domain::User,
                claim: Claim::Id,
            },
            Leftover {
                path: support,
                kind: Kind::AppSupport,
                domain: Domain::User,
                claim: Claim::Alias,
            },
            Leftover {
                path: prefs,
                kind: Kind::Preferences,
                domain: Domain::User,
                claim: Claim::Id,
            },
            Leftover {
                path: daemon,
                kind: Kind::LaunchDaemons,
                domain: Domain::System,
                claim: Claim::Vendor,
            },
        ];
        expected.sort_by(|a, b| a.path.cmp(&b.path));
        assert_eq!(found, expected);
    }

    #[test]
    fn an_app_without_a_library_leaves_nothing() {
        let (_dir, places) = computer();
        assert!(leftovers_of(&places, &docker(), &none()).is_empty());
    }

    #[test]
    fn bundle_ids_are_read_from_file_names() {
        assert_eq!(
            bundle_id_in("com.hnc.Discord").as_deref(),
            Some("com.hnc.Discord")
        );
        assert_eq!(
            bundle_id_in("com.hnc.Discord.plist").as_deref(),
            Some("com.hnc.Discord")
        );
        assert_eq!(
            bundle_id_in("com.hnc.Discord.savedState").as_deref(),
            Some("com.hnc.Discord")
        );
        assert_eq!(
            bundle_id_in("com.hnc.Discord.binarycookies").as_deref(),
            Some("com.hnc.Discord")
        );
        assert_eq!(bundle_id_in("Discord"), None);
        assert_eq!(bundle_id_in("notes.txt"), None);
        assert_eq!(bundle_id_in("a..b.c"), None);
    }

    #[test]
    fn a_removed_app_is_named_from_its_bundle_id() {
        assert_eq!(name_from_id("com.hnc.Discord"), "Discord");
        assert_eq!(name_from_id("com.getdropbox.dropbox"), "Dropbox");
        assert_eq!(name_from_id("com.skype.skype"), "Skype");
        // A generic last part says less than the one before it.
        assert_eq!(name_from_id("com.postmanlabs.mac"), "Postmanlabs");
        assert_eq!(name_from_id("com.spotify.client"), "Spotify");
    }

    #[test]
    fn files_of_removed_apps_are_grouped_by_app() {
        let (_dir, places) = computer();
        let container = put(&places, Domain::User, "Containers", "com.hnc.Discord");
        let prefs = put(
            &places,
            Domain::User,
            "Preferences",
            "com.hnc.Discord.plist",
        );
        let skype = put(&places, Domain::User, "Caches", "com.skype.skype");
        // Still installed, part of the system, or not named after an app: not orphans.
        put(&places, Domain::User, "Caches", "com.docker.docker");
        put(&places, Domain::User, "Caches", "com.docker.docker.helper");
        put(
            &places,
            Domain::User,
            "Preferences",
            "com.apple.finder.plist",
        );
        put(&places, Domain::User, "Application Support", "Discord");
        let known: HashSet<String> = ["com.docker.docker".to_string()].into();

        let found = orphans(&places, &known);
        let ids: Vec<&str> = found.iter().map(|o| o.bundle_id.as_str()).collect();
        assert_eq!(ids, ["com.hnc.Discord", "com.skype.skype"]);
        assert_eq!(found[0].name, "Discord");
        let mut paths: Vec<&PathBuf> = found[0].leftovers.iter().map(|l| &l.path).collect();
        paths.sort();
        assert_eq!(paths, [&container, &prefs]);
        assert_eq!(found[1].leftovers[0].path, skype);
    }

    #[test]
    fn a_vendor_with_an_installed_app_has_no_orphans() {
        // Office's updater is still used by Word.
        let (_dir, places) = computer();
        put(&places, Domain::User, "Caches", "com.microsoft.autoupdate2");
        let known: HashSet<String> = ["com.microsoft.Word".to_string()].into();
        assert!(orphans(&places, &known).is_empty());
    }

    #[test]
    fn spotlight_dates_are_read() {
        assert_eq!(parse_mdls_date("1970-01-02 00:00:00 +0000"), Some(86_400));
        assert_eq!(
            parse_mdls_date("2025-03-01 10:22:11 +0000"),
            Some(1_740_824_531)
        );
        assert_eq!(
            parse_mdls_date("2025-03-01 12:22:11 +0200"),
            Some(1_740_824_531)
        );
        assert_eq!(parse_mdls_date("(null)"), None);
    }

    #[test]
    fn a_match_says_how_sure_it_is() {
        let app = docker();
        assert_eq!(
            claim("com.docker.docker.plist", Kind::Preferences, &app, &none()),
            Some(Claim::Id)
        );
        assert_eq!(
            claim("com.docker.vmnetd", Kind::HelperTools, &app, &none()),
            Some(Claim::Vendor)
        );
        assert_eq!(
            claim("Docker", Kind::AppSupport, &app, &none()),
            Some(Claim::Name)
        );
        assert_eq!(
            claim("Docker Desktop", Kind::AppSupport, &app, &none()),
            Some(Claim::Alias)
        );
        assert_eq!(claim("Spotify", Kind::AppSupport, &app, &none()), None);
        assert!(
            Claim::Id > Claim::Vendor && Claim::Vendor > Claim::Name && Claim::Name > Claim::Alias
        );
    }

    #[test]
    fn apple_group_containers_and_shared_frameworks_are_not_removed_apps() {
        let (_dir, places) = computer();
        put(
            &places,
            Domain::User,
            "Group Containers",
            "243LU875E5.groups.com.apple.podcasts",
        );
        put(
            &places,
            Domain::User,
            "Group Containers",
            "group.com.apple.notes",
        );
        put(
            &places,
            Domain::User,
            "HTTPStorages",
            "org.sparkle-project.DownloaderService",
        );
        assert!(orphans(&places, &none()).is_empty());
    }

    #[test]
    fn an_updater_is_named_after_its_app() {
        assert_eq!(name_from_id("com.postmanlabs.mac.ShipIt"), "Postmanlabs");
        assert_eq!(name_from_id("com.example.Notes.ShipIt"), "Notes");
    }
}
