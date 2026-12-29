//! Tests that run the real app headless (egui_kittest).
//!
//! Set `DEVSWEEP_SCREENSHOTS=<folder>` to also save a picture of each screen there.

use super::app::App;
use super::screen::now_secs;
use super::screen::{Action, Places, RecentScan, Selected, SortBy};
use super::welcome::{self, Welcome};
use crate::report::Tab;
use crate::rules::Section;
use crate::tools::{self, ToolItem};
use eframe::egui::{self, Theme};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use flows::first_page::{Click, Start};
use kit::theme;
use std::fs;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant, SystemTime};
use sweep::scan::NodeId;
use sweep::scan::session::ScanStatus;
use sweep::system::removal::Removal;
use testkit::MemoryStorage;

fn harness(theme_kind: Theme) -> Harness<'static, App> {
    Harness::builder()
        .with_size(egui::vec2(1200.0, 780.0))
        .with_theme(theme_kind)
        .wgpu()
        .build_eframe(move |cc| {
            theme::install(&cc.egui_ctx);
            let id = match theme_kind {
                Theme::Light => theme::ThemeId::Daylight,
                Theme::Dark => theme::ThemeId::Ember,
            };
            theme::apply(&cc.egui_ctx, id);
            App::default()
        })
}

/// Saves a picture of the window when screenshots were asked for (`DEVSWEEP_SCREENSHOTS`).
fn screenshot(harness: &mut Harness<'_, App>, name: &str) {
    testkit::screenshot(harness, "DEVSWEEP_SCREENSHOTS", name);
}

const DAY: u64 = 86_400;

/// A sample project: its name, its project file, its build folders' files and their
/// sizes, and how many days ago it was last touched.
type Project = (
    &'static str,
    &'static str,
    &'static [(&'static str, usize)],
    u64,
);

/// A projects folder: projects of different ages, each with build folders.
fn sample_folder() -> tempfile::TempDir {
    let dir = temp_dir();
    // (project, its project file, its build folders and their sizes, days untouched)
    let projects: &[Project] = &[
        (
            "atlas",
            "package.json",
            &[
                ("node_modules/react.js", 900_000),
                (".next/page.js", 200_000),
            ],
            0,
        ),
        (
            "raycaster",
            "Cargo.toml",
            &[("target/debug/raycaster", 700_000)],
            330,
        ),
        (
            "ml-notebooks",
            "requirements.txt",
            &[(".venv/lib/numpy.so", 600_000)],
            150,
        ),
        (
            "old-portfolio",
            "package.json",
            &[("node_modules/jquery.js", 150_000)],
            1100,
        ),
        (
            "android-demo",
            "build.gradle",
            &[("build/app.apk", 400_000), (".gradle/cache.bin", 120_000)],
            800,
        ),
        (
            "storefront",
            "package.json",
            &[("node_modules/vue.js", 380_000)],
            21,
        ),
        (
            "pixel-tools",
            "Cargo.toml",
            &[("target/release/pixel", 260_000)],
            240,
        ),
        (
            "api-gateway",
            "Cargo.toml",
            &[("target/debug/gateway", 220_000)],
            2,
        ),
    ];
    let now = SystemTime::now();
    for (name, marker, folders, days) in projects {
        let project = dir.path().join(name);
        let when = now - Duration::from_secs(days * DAY);
        let write = |path: std::path::PathBuf, size: usize| {
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, vec![1u8; size]).unwrap();
            fs::File::options()
                .write(true)
                .open(&path)
                .unwrap()
                .set_modified(when)
                .unwrap();
        };
        write(project.join(marker), 2_000);
        write(project.join("src/main.code"), 8_000);
        for (path, size) in *folders {
            write(project.join(path), *size);
        }
    }
    dir
}

/// Writes a file of `size` bytes at `path`, last changed `days` ago.
fn write_aged(path: std::path::PathBuf, size: usize, days: u64) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, vec![1u8; size]).unwrap();
    fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_secs(days * DAY))
        .unwrap();
}

/// A home folder with tool caches of different ages.
fn sample_home() -> tempfile::TempDir {
    let home = temp_dir();
    // (a file in a cache, its size, days since it was last changed)
    let caches: &[(&str, usize, u64)] = &[
        (".gradle/caches/modules-2/files.bin", 900_000, 800),
        (".gradle/wrapper/dists/gradle-8.2/gradle.zip", 300_000, 800),
        ("Library/Caches/Yarn/v6/npm-left-pad.tgz", 150_000, 400),
        (".cargo/registry/cache/serde.crate", 500_000, 330),
        (".cargo/git/checkouts/egui/lib.rs", 100_000, 330),
        ("Library/Caches/pip/http/wheel.whl", 320_000, 150),
        ("Library/Caches/Homebrew/node.bottle.tar.gz", 450_000, 21),
        (".npm/_cacache/content-v2/sha512/react", 850_000, 2),
        (
            "Library/Developer/Xcode/DerivedData/Atlas-abc/Build/app",
            1_200_000,
            0,
        ),
        (
            "Library/Developer/Xcode/iOS DeviceSupport/iOS 16.4 (20E247)/Symbols/dyld",
            600_000,
            400,
        ),
        (
            ".cache/huggingface/hub/models--openai--whisper-large-v3/blobs/abc",
            1_500_000,
            150,
        ),
        (
            ".lmstudio/models/lmstudio-community/Mistral-7B-GGUF/m.gguf",
            1_300_000,
            400,
        ),
        (".ollama/models/blobs/sha256-11a3a", 2_000_000, 200),
        (".ollama/models/blobs/sha256-c0de", 900_000, 10),
        // Not a cache: stays out of the report.
        ("Library/Caches/Safari/cache.db", 700_000, 0),
    ];
    for (path, size, days) in caches {
        write_aged(home.path().join(path), *size, *days);
    }
    for (path, digest) in [
        ("registry.ollama.ai/library/llama3.1/70b", "sha256:11a3a"),
        ("registry.ollama.ai/library/qwen2.5-coder/7b", "sha256:c0de"),
    ] {
        let manifest = home.path().join(".ollama/models/manifests").join(path);
        fs::create_dir_all(manifest.parent().unwrap()).unwrap();
        let text = format!(r#"{{"layers":[{{"digest":"{digest}","size":1}}]}}"#);
        fs::write(manifest, text).unwrap();
    }
    home
}

/// What Docker and Xcode would say on a Mac with both: read from their saved output.
fn fake_probe(home: &std::path::Path, _cancel: &AtomicBool) -> Vec<ToolItem> {
    const DOCKER_DF: &str = r#"{"Reclaimable":"12.8MB (85%)","Size":"15MB","Type":"Images"}
{"Reclaimable":"1.7MB (94%)","Size":"1.8MB","Type":"Containers"}
{"Reclaimable":"0B","Size":"8.3MB","Type":"Local Volumes"}
{"Reclaimable":"6.9MB","Size":"6.9MB","Type":"Build Cache"}"#;
    const RUNTIMES: &str = r#"{"AAA": {"deletable":true,"identifier":"AAA","version":"16.4",
        "platformIdentifier":"com.apple.platform.iphonesimulator","sizeBytes":7100000,
        "runtimeIdentifier":"com.apple.CoreSimulator.SimRuntime.iOS-16-4","lastUsedAt":"2024-06-20T10:00:00Z"}}"#;
    const DEVICES: &str = r#"{"devices": {"com.apple.CoreSimulator.SimRuntime.iOS-17-5": [
        {"name":"iPhone 15","isAvailable":true,"dataPathSize":2000000}]}}"#;
    let used = now_secs() - 21 * DAY;
    let mut items = tools::docker_items(HARMLESS, &tools::parse_docker_df(DOCKER_DF), used);
    items.extend(tools::simulator_items(RUNTIMES, DEVICES));
    items.extend(tools::ollama(&home.join(".ollama/models")));
    // Never the real Docker or Xcode: every command runs `true`, which does nothing.
    for item in &mut items {
        if let tools::How::Command(args) = &mut item.how {
            args[0] = HARMLESS.into();
        }
    }
    items
}

/// What the test tools' commands run instead of the real ones.
const HARMLESS: &str = "/usr/bin/true";

/// The sample folder scanned, with the sample home's tool caches.
struct Scanned {
    _folder: tempfile::TempDir,
    _home: tempfile::TempDir,
}

fn scanned(theme_kind: Theme) -> (Scanned, Harness<'static, App>) {
    let folder = sample_folder();
    let home = sample_home();
    let mut harness = harness(theme_kind);
    harness.state_mut().screen.caches_home = Some(home.path().to_path_buf());
    harness.state_mut().screen.probe = Some(fake_probe);
    harness
        .state_mut()
        .screen
        .start_scan(folder.path().to_path_buf());
    harness.step();
    finish_scan(&mut harness);
    (
        Scanned {
            _folder: folder,
            _home: home,
        },
        harness,
    )
}

fn id_of(harness: &Harness<'_, App>, name: &str) -> NodeId {
    let tree = harness.state().screen.session.tree().unwrap();
    (0..tree.nodes.len() as NodeId)
        .find(|&id| tree.contains(id) && tree.name(id) == name)
        .unwrap()
}

fn act(harness: &mut Harness<'_, App>, action: Action) {
    let ctx = harness.ctx.clone();
    harness.state_mut().screen.apply(&ctx, action);
    harness.run_steps(3);
}

/// Steps the app until the running scan has finished.
fn finish_scan(harness: &mut Harness<'_, App>) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while harness.state().screen.session.is_scanning() {
        harness.step();
        assert!(Instant::now() < deadline, "scan did not finish");
        std::thread::sleep(Duration::from_millis(5));
    }
    harness.run_steps(3);
}

const GB: u64 = 1_000_000_000;
const THEMES: [(Theme, &str); 2] = [(Theme::Light, "daylight"), (Theme::Dark, "ember")];

/// What the first page shows in a window of its own, so a scan can stand still.
struct Shown {
    size: egui::Vec2,
    offer: flows::helper::Offer,
    developer: bool,
    recent: Vec<RecentScan>,
    /// The path of the scan that runs, 184 GB in.
    scan: Option<&'static str>,
    start: Start,
    clicks: Vec<Click>,
}

impl Default for Shown {
    fn default() -> Self {
        let scan = |path: &str, junk, days: u64| RecentScan {
            path: path.into(),
            junk,
            scanned_at: (100 - days) * DAY,
        };
        Shown {
            size: egui::vec2(1200.0, 724.0),
            offer: flows::helper::Offer {
                installed: Some(true),
                turned_on: true,
                ..Default::default()
            },
            developer: true,
            recent: vec![
                scan("/Users/sam", 69_700_000_000, 0),
                scan("/Users/sam/Developer", 37_600_000_000, 0),
                scan("/Volumes/Backup/Projects", 12_400_000_000, 3),
                scan("/Users/sam/Documents/client-work", 0, 7),
            ],
            scan: None,
            start: Start::default(),
            clicks: Vec::new(),
        }
    }
}

fn first_page(theme_kind: Theme, shown: Shown) -> Harness<'static, Shown> {
    let mut harness = Harness::builder()
        .with_size(shown.size)
        .with_step_dt(1.0 / 60.0)
        .wgpu()
        .build_ui_state(
            move |ui, shown: &mut Shown| {
                let id = match theme_kind {
                    Theme::Light => theme::ThemeId::Daylight,
                    Theme::Dark => theme::ThemeId::Ember,
                };
                theme::apply(ui.ctx(), id);
                kit::motion::set_reduced(ui.ctx(), true);
                let ground = theme::palette(ui.ctx()).ground;
                ui.painter().rect_filled(ui.max_rect(), 0, ground);
                let mut places = Places::default();
                places.home = Some("/Users/sam".into());
                places.developer = shown.developer.then(|| "/Users/sam/Developer".into());
                let status = shown.scan.map(|path| ScanStatus {
                    path: path.into(),
                    is_new_scan: true,
                    files: 268_114,
                    dirs: 31_902,
                    bytes: 184 * GB,
                    errors: 0,
                    elapsed: Duration::from_millis(6_400),
                });
                let page = Welcome {
                    places: &places,
                    recent: &shown.recent,
                    now: 100 * DAY,
                    offer: shown.offer,
                    surface: kit::frame::Surface::Panels,
                    scan: status.as_ref(),
                };
                let click = welcome::show(ui, &page, &mut shown.start);
                shown.clicks.extend(click);
            },
            shown,
        );
    harness.run_steps(3);
    harness
}

#[test]
fn the_first_page_says_what_the_last_scan_found_to_clear() {
    for (theme_kind, name) in THEMES {
        let mut harness = first_page(theme_kind, Shown::default());
        harness.get_by_label("Home has 69.7 GB to clear");
        harness.get_by_label("Home, Scanned today");
        harness.get_by_label("Scan & Ask");
        // Home and Developer have buttons of their own, so only the others are listed.
        harness.get_by_label("Scan /Volumes/Backup/Projects again, 12.4 GB to clear, 3 days ago");
        harness.get_by_label_contains("client-work again, Nothing to clear");
        assert!(harness.query_by_label_contains("Developer again").is_none());
        testkit::screenshot(
            &mut harness,
            "DEVSWEEP_SCREENSHOTS",
            &format!("first-{name}"),
        );

        let developer = "Developer, 37.6 GB to clear, today";
        harness.get_by_label(developer).click();
        harness.run_steps(2);
        assert_eq!(
            harness.state().clicks,
            [Click::Pick("/Users/sam/Developer".into())]
        );
        harness.state_mut().start.picked = Some("/Users/sam/Documents/client-work".into());
        harness.run_steps(2);
        harness.get_by_label("client-work has nothing to clear");
    }
}

#[test]
fn a_fresh_install_offers_home_and_another_folder() {
    for (theme_kind, name) in THEMES {
        let shown = Shown {
            offer: flows::helper::Offer {
                installed: Some(true),
                ..Default::default()
            },
            developer: false,
            recent: Vec::new(),
            ..Default::default()
        };
        let mut harness = first_page(theme_kind, shown);
        harness.get_by_label("What can you clear in Home?");
        harness.get_by_label("Home, Not scanned yet");
        assert!(harness.query_by_label_contains("Developer").is_none());
        assert!(harness.query_by_label("Recent").is_none());
        testkit::screenshot(
            &mut harness,
            "DEVSWEEP_SCREENSHOTS",
            &format!("first-new-{name}"),
        );
        harness.get_by_label("Scan").click();
        harness.run_steps(2);
        harness.get_by_label("Another folder…").click();
        harness.run_steps(2);
        assert_eq!(
            harness.state().clicks,
            [Click::Scan("/Users/sam".into()), Click::ChooseFolder]
        );
    }
}

/// Where the parts of the page are that are there before a scan and during one.
fn parts_of(harness: &Harness<'_, Shown>, button: &str) -> Vec<egui::Rect> {
    let mut rects = vec![harness.get_by_label(button).rect()];
    for label in ["Home, ", "Developer, ", "Projects again"] {
        rects.push(harness.get_by_label_contains(label).rect());
    }
    rects.push(harness.get_by_label("Recent").rect());
    rects
}

#[test]
fn a_scan_runs_on_the_same_page_and_moves_nothing() {
    for (theme_kind, name) in THEMES {
        for (what, size) in [("wide", 1200.0), ("small", 600.0)] {
            let shown = |scan, waiting: Option<&str>| Shown {
                size: egui::vec2(size, 724.0),
                scan,
                start: Start {
                    waiting: waiting.map(str::to_owned),
                    ..Default::default()
                },
                ..Default::default()
            };
            let before = parts_of(&first_page(theme_kind, shown(None, None)), "Scan");
            for (kind, waiting) in [("scan", None), ("question", Some("What is old?"))] {
                let mut during = first_page(theme_kind, shown(Some("/Users/sam"), waiting));
                during.get_by_label("184 GB checked in Home");
                assert_eq!(before, parts_of(&during, "Cancel"), "{what} {kind}");
                testkit::screenshot(
                    &mut during,
                    "DEVSWEEP_SCREENSHOTS",
                    &format!("first-{kind}-{what}-{name}"),
                );
            }
        }
    }
}

/// The first page with `home` as Home, its tools made up, and a fake `claude`. Returns the
/// folder that holds it.
fn on_first_page(harness: &mut Harness<'_, App>, home: &std::path::Path) -> tempfile::TempDir {
    let claude = temp_dir();
    let cache = home.join("Library/Caches/Yarn");
    let answer = ai::testing::proposing(&[(&cache, "Unused for a year")]);
    let script = ai::testing::answering_with(&[answer]);
    ai::testing::fake_program(claude.path(), "claude", &script);
    let folders = vec![claude.path().to_path_buf()];
    harness.state_mut().helper = flows::Helper::default()
        .for_app(super::AI_HELPER.0, super::AI_HELPER.1)
        .with_finder(flows::helper::Finder::only(folders));
    harness.run_steps(2);
    let screen = &mut harness.state_mut().screen;
    screen.look_for_tools_in(home.to_path_buf(), fake_probe);
    screen.places.home = Some(home.to_path_buf());
    screen.places.developer = None;
    until(harness, "Claude Code", |harness| {
        flows::helper::offer(&harness.ctx).installed == Some(true)
    });
    claude
}

/// Steps the app until `done` says so (or fails after a while).
fn until(harness: &mut Harness<'_, App>, what: &str, done: impl Fn(&Harness<'_, App>) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !done(harness) {
        harness.step();
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
    harness.run_steps(3);
}

#[test]
fn a_question_on_the_first_page_scans_and_is_then_answered() {
    let home = sample_home();
    let mut harness = harness(Theme::Dark);
    let _claude = on_first_page(&mut harness, home.path());
    harness.get_by_label("Which caches can go?").click();
    harness.run_steps(3);
    screenshot(&mut harness, "first-ask");
    // Typing turns nothing on, only the button that says so.
    assert!(!harness.state().helper.settings().turned_on);
    harness.get_by_label("Turn On and Ask").click();
    harness.step();
    finish_scan(&mut harness);
    until(&mut harness, "the answer", |harness| {
        harness.query_by_label("Unused for a year").is_some()
    });
    harness.get_by_label("Which caches can go?");
    assert!(harness.state().helper.is_open());
    screenshot(&mut harness, "first-answered");
}

#[test]
fn cancelling_the_scan_puts_the_question_back_in_the_box() {
    let home = sample_home();
    let mut harness = harness(Theme::Light);
    let _claude = on_first_page(&mut harness, home.path());
    let ctx = harness.ctx.clone();
    let screen = &mut harness.state_mut().screen;
    let ask = Action::ScanAndAsk(home.path().to_path_buf(), "What is old?".into());
    screen.apply(&ctx, ask);
    screen.apply(&ctx, Action::CancelScan);
    finish_scan(&mut harness);
    let screen = &harness.state().screen;
    assert!(screen.session.tree().is_none() && screen.start.waiting.is_none());
    assert_eq!(screen.start.question, "What is old?");
}

#[test]
fn a_folder_chosen_or_dropped_on_the_first_page_waits_for_the_button() {
    let (folder, home) = (sample_folder(), sample_home());
    let mut harness = harness(Theme::Light);
    let _claude = on_first_page(&mut harness, home.path());
    let picked = folder.path().to_path_buf();
    harness.state_mut().screen.open_folder(picked.clone());
    harness.run_steps(3);
    assert!(!harness.state().screen.session.is_scanning());
    let name = super::file_name(&picked);
    harness.get_by_label(&format!("What can you clear in {name}?"));
    harness.get_by_label("Scan").click();
    harness.step();
    finish_scan(&mut harness);
    let screen = &mut harness.state_mut().screen;
    assert_eq!(screen.session.tree().unwrap().root_path, picked);
    // With results on screen, it is scanned at once.
    screen.open_folder(picked.join("atlas"));
    assert!(screen.session.is_scanning());
    finish_scan(&mut harness);
}

/// The tool caches are in Home, so what Home had to clear counts them; a projects folder
/// only counts its own.
#[test]
fn homes_figure_counts_its_tool_caches_and_a_projects_folders_does_not() {
    let (_scanned, mut harness) = scanned(Theme::Light);
    let screen = &harness.state().screen;
    let (_, report) = screen.report.as_ref().unwrap();
    assert!(report.caches.total > 0);
    assert_eq!(screen.recent[0].junk, report.projects.total);

    let home = harness.state().screen.caches_home.clone().unwrap();
    harness.state_mut().screen.start_scan(home.clone());
    harness.step();
    finish_scan(&mut harness);
    let screen = &harness.state().screen;
    let (_, report) = screen.report.as_ref().unwrap();
    assert_eq!(screen.recent[0].path, home);
    assert_eq!(
        screen.recent[0].junk,
        report.projects.total + report.caches.total
    );
}

#[cfg(target_os = "macos")]
#[test]
fn how_to_allow_access_is_in_settings_and_not_on_the_first_screen() {
    let mut harness = harness(Theme::Dark);
    harness.run_steps(2);
    assert!(
        harness
            .query_by_label_contains("protected folders")
            .is_none()
    );
    act(&mut harness, Action::ShowSettings);
    harness.get_by_label("How to Allow Access").click();
    harness.run_steps(3);
    harness.get_by_label("Allow access to protected folders");
}

#[test]
fn the_results_list_projects_oldest_first_with_the_cleanup_bar() {
    let (_scanned, mut harness) = scanned(Theme::Dark);
    harness.get_by_label("Oldest");
    harness.get_by_label("Add in Bulk…");
    harness.get_by_label("Review & Move to Trash…");
    screenshot(&mut harness, "results-ember");
}

#[test]
fn ticked_projects_go_to_cleanup_and_show_in_the_bar() {
    let (_scanned, mut harness) = scanned(Theme::Light);
    for name in ["raycaster", "android-demo", "old-portfolio"] {
        let id = id_of(&harness, name);
        act(&mut harness, Action::ToggleCleanup(Selected::Project(id)));
    }
    let raycaster = id_of(&harness, "raycaster");
    act(&mut harness, Action::Select(Selected::Project(raycaster)));
    harness.get_by_label("Remove from Cleanup");
    assert_eq!(harness.state().screen.cleanup_len(), 4);
    screenshot(&mut harness, "results-daylight");
}

#[test]
fn a_build_folder_opens_its_project_in_the_map_and_back_returns() {
    let (_scanned, mut harness) = scanned(Theme::Dark);
    let folder = id_of(&harness, ".next");
    act(&mut harness, Action::Select(Selected::Folder(folder)));
    let atlas = id_of(&harness, "atlas");
    assert_eq!(harness.state().screen.view.opened, Some(atlas));
    harness.get_by_label("Add to Cleanup");
    screenshot(&mut harness, "project-ember");
    act(&mut harness, Action::Back);
    assert_eq!(harness.state().screen.view.opened, None);
    act(&mut harness, Action::Forward);
    assert_eq!(harness.state().screen.view.opened, Some(atlas));
}

#[test]
fn biggest_first_and_the_bulk_menu() {
    let (_scanned, mut harness) = scanned(Theme::Light);
    act(&mut harness, Action::SetSort(SortBy::Size));
    harness.get_by_label("Add in Bulk…").click();
    harness.run_steps(3);
    harness.get_by_label("A year or more");
    screenshot(&mut harness, "bulk-daylight");
}

#[test]
fn a_folder_without_build_folders_says_there_is_nothing_to_clear() {
    let dir = temp_dir();
    fs::write(dir.path().join("notes.txt"), b"hello").unwrap();
    let home = temp_dir();
    let mut harness = harness(Theme::Light);
    harness.state_mut().screen.caches_home = Some(home.path().to_path_buf());
    harness
        .state_mut()
        .screen
        .start_scan(dir.path().to_path_buf());
    harness.step();
    finish_scan(&mut harness);
    harness.get_by_label("Nothing to clear");
    screenshot(&mut harness, "nothing-daylight");
    act(&mut harness, Action::SetTab(Tab::Caches));
    harness.get_by_label("No tool caches");
}

#[test]
fn the_tool_caches_tab_groups_caches_by_tool_oldest_first() {
    let (_scanned, mut harness) = scanned(Theme::Light);
    // Both tabs show in the header; the projects are shown first.
    harness.get_by_label_contains("in projects");
    harness.get_by_label_contains("in tool caches").click();
    harness.run_steps(3);
    assert_eq!(harness.state().screen.view.tab, Tab::Caches);

    let app = &harness.state().screen;
    let (_, report) = app.report.as_ref().unwrap();
    let tools: Vec<_> = report
        .caches
        .groups
        .iter()
        .map(|g| g.tool.unwrap())
        .collect();
    for tool in [
        "Xcode",
        "Gradle",
        "npm",
        "Cargo",
        "Homebrew",
        "pip",
        "Yarn",
        "Simulators",
        "Hugging Face",
        "LM Studio",
    ] {
        assert!(tools.contains(&tool), "{tool} is missing from {tools:?}");
    }
    // Two folders for Gradle and Cargo; Safari's cache is not a developer tool's.
    let gradle = report
        .caches
        .groups
        .iter()
        .find(|g| g.tool == Some("Gradle"))
        .unwrap();
    assert_eq!(gradle.findings.len(), 2);
    // 12 folders, and what the tools reported: Docker 4, simulators 2, Ollama 2.
    assert_eq!(report.caches.findings.len(), 20);
    // The caches are not counted as build folders in the scanned folder.
    assert_eq!(report.projects.groups.len(), 8);

    // Ticking a tool adds its caches next to a project's build folders.
    let gradle_id = gradle.id;
    let raycaster = id_of(&harness, "raycaster");
    act(
        &mut harness,
        Action::ToggleCleanup(Selected::Project(gradle_id)),
    );
    act(
        &mut harness,
        Action::ToggleCleanup(Selected::Project(raycaster)),
    );
    assert_eq!(harness.state().screen.cleanup_len(), 3);
    act(&mut harness, Action::Select(Selected::Project(gradle_id)));
    harness.get_by_label("Remove from Cleanup");
    harness.get_by_label_contains("Shared by every project that uses Gradle");
    screenshot(&mut harness, "caches-daylight");
}

#[test]
fn a_cache_picked_from_the_other_tab_switches_to_it() {
    let (_scanned, mut harness) = scanned(Theme::Dark);
    let npm = id_of(&harness, "_cacache");
    act(&mut harness, Action::Select(Selected::Folder(npm)));
    assert_eq!(harness.state().screen.view.tab, Tab::Caches);
    harness.get_by_label("Add to Cleanup");
    act(&mut harness, Action::Back);
    act(&mut harness, Action::SetTab(Tab::Projects));
    assert_eq!(harness.state().screen.view.tab, Tab::Projects);
    act(&mut harness, Action::SetTab(Tab::Caches));
    screenshot(&mut harness, "caches-ember");
}

#[test]
fn the_tool_caches_tab_has_sections_and_shows_each_model_by_name() {
    let (_scanned, mut harness) = scanned(Theme::Light);
    act(&mut harness, Action::SetTab(Tab::Caches));
    for section in [
        "Download and build caches",
        "Containers and simulators",
        "AI models",
    ] {
        harness.get_by_label(section);
    }
    // A model is a row of its own, named as Hugging Face names it.
    let whisper = id_of(&harness, "models--openai--whisper-large-v3");
    act(&mut harness, Action::Select(Selected::Folder(whisper)));
    harness.get_by_label("openai/whisper-large-v3");
    harness.get_by_label_contains("Comes back only by downloading it again (1.5 MB)");
    screenshot(&mut harness, "models-daylight");

    // Folding a section hides its tools.
    act(&mut harness, Action::ToggleSection(Section::Caches));
    harness.get_by_label("LM Studio");
    act(&mut harness, Action::ToggleSection(Section::Models));
    assert!(harness.query_by_label("LM Studio").is_none());
    harness.get_by_label("Download and build caches");
    harness.get_by_label("AI models");

    // Picking a model in the map unfolds its section again.
    act(&mut harness, Action::Select(Selected::Folder(whisper)));
    harness.get_by_label("LM Studio");

    // "Every cache but AI models" leaves the models out: they only come back by downloading.
    let side = &harness.state().screen.report.as_ref().unwrap().1.caches;
    let every = side.rebuildable();
    // Not the 2 Ollama models, the Hugging Face and LM Studio ones, the iOS runtime,
    // nor the 2 kept items.
    assert_eq!(every.len(), side.findings.len() - 7);
    assert!(!every.contains(&whisper));
}

/// A scan asked for while one runs is refused with a toast, and the running one still
/// shows what its tools report.
#[test]
fn a_refused_scan_leaves_the_running_one_its_tools() {
    let folder = sample_folder();
    let home = sample_home();
    let mut harness = harness(Theme::Light);
    let screen = &mut harness.state_mut().screen;
    screen.caches_home = Some(home.path().to_path_buf());
    screen.probe = Some(fake_probe);
    screen.start_scan(folder.path().to_path_buf());
    screen.start_scan(folder.path().to_path_buf());
    assert!(screen.error.is_none());
    let toast = screen.toast.as_ref().map(|t| t.message.as_str());
    assert_eq!(toast, Some("A scan is already running."));
    finish_scan(&mut harness);
    let (_, report) = harness.state().screen.report.as_ref().unwrap();
    assert!(
        report
            .caches
            .groups
            .iter()
            .any(|g| g.tool == Some("Docker"))
    );
}

#[test]
fn docker_simulators_and_ollama_show_what_clears_and_what_is_kept() {
    let (_scanned, mut harness) = scanned(Theme::Light);
    act(&mut harness, Action::SetTab(Tab::Caches));
    let report = &harness.state().screen.report.as_ref().unwrap().1;
    let caches = &report.caches;
    let rank = |tool: &str| {
        caches
            .groups
            .iter()
            .position(|g| g.tool == Some(tool))
            .unwrap()
    };
    let docker = &caches.groups[rank("Docker")];
    assert_eq!(docker.section, Some(Section::Containers));
    assert_eq!(docker.size, 12_800_000 + 6_900_000 + 1_700_000);
    assert_eq!(docker.kept, 8_300_000);
    assert_eq!(caches.kept, 8_300_000 + 2_000_000);
    let docker_id = docker.id;
    let find = |name: &str| {
        caches
            .findings
            .iter()
            .find(|f| report.row_name(harness.state().screen.session.tree().unwrap(), f) == name)
            .unwrap()
            .id
    };
    let volumes = find("Volumes");
    let images = find("Images not in use");
    let runtime = find("iOS 16.4 runtime");
    let llama = find("llama3.1:70b");
    // Ollama's folder as a whole is replaced by its models.
    assert_eq!(caches.groups[rank("Ollama")].findings.len(), 2);

    // Ticking Docker takes what clears, never the volumes; a volume can't be ticked.
    act(
        &mut harness,
        Action::ToggleCleanup(Selected::Project(docker_id)),
    );
    assert_eq!(harness.state().screen.cleanup_len(), 3);
    act(
        &mut harness,
        Action::ToggleCleanup(Selected::Folder(volumes)),
    );
    assert_eq!(harness.state().screen.cleanup_len(), 3);

    // A kept item says why, and has no way into Cleanup.
    act(&mut harness, Action::Select(Selected::Folder(volumes)));
    harness.get_by_label_contains("Volumes hold your data");
    assert!(harness.query_by_label("Add to Cleanup").is_none());
    assert!(harness.query_by_label("Reveal in Finder").is_none());

    // What the tool clears says with which command.
    act(&mut harness, Action::Select(Selected::Folder(images)));
    harness.get_by_label("Cleared with Docker’s command");
    screenshot(&mut harness, "docker-daylight");
    act(&mut harness, Action::Select(Selected::Folder(runtime)));
    harness.get_by_label("Cleared with Xcode’s command");
    harness.get_by_label_contains("Comes back by downloading it again in Xcode");

    // An Ollama model goes to the Trash, and says it comes back only by downloading.
    act(&mut harness, Action::Select(Selected::Folder(llama)));
    harness.get_by_label_contains("Comes back only by downloading it again");
    assert!(
        harness
            .query_by_label("Cleared with Ollama’s command")
            .is_none()
    );
    act(&mut harness, Action::SelectRoot);
    screenshot(&mut harness, "tools-daylight");
}

#[test]
fn tools_in_ember() {
    let (_scanned, mut harness) = scanned(Theme::Dark);
    act(&mut harness, Action::SetTab(Tab::Caches));
    act(&mut harness, Action::ToggleSection(Section::Caches));
    screenshot(&mut harness, "tools-ember");
}

#[test]
fn a_cancelled_scan_leaves_the_tools_of_the_result_shown() {
    let (scanned, mut harness) = scanned(Theme::Light);
    fn nothing(_: &std::path::Path, _: &AtomicBool) -> Vec<ToolItem> {
        Vec::new()
    }
    harness.state_mut().screen.probe = Some(nothing);
    harness
        .state_mut()
        .screen
        .start_scan(scanned._folder.path().to_path_buf());
    act(&mut harness, Action::CancelScan);
    // Something changes in the result, so the report is made again.
    let npm = id_of(&harness, "_cacache");
    harness.state_mut().screen.session.forget(npm);
    harness.run_steps(3);
    let report = &harness.state().screen.report.as_ref().unwrap().1;
    assert!(
        report
            .caches
            .groups
            .iter()
            .any(|g| g.tool == Some("Docker"))
    );
}

#[test]
fn docker_items_clear_with_its_command_and_an_ollama_model_goes_to_the_trash() {
    let (scanned, mut harness) = scanned(Theme::Light);
    act(&mut harness, Action::SetTab(Tab::Caches));
    let (docker, llama) = {
        let report = &harness.state().screen.report.as_ref().unwrap().1;
        let tree = harness.state().screen.session.tree().unwrap();
        let docker = report
            .caches
            .groups
            .iter()
            .find(|g| g.tool == Some("Docker"))
            .unwrap()
            .id;
        let llama = report
            .caches
            .findings
            .iter()
            .find(|f| report.row_name(tree, f) == "llama3.1:70b")
            .unwrap()
            .id;
        (docker, llama)
    };
    act(
        &mut harness,
        Action::ToggleCleanup(Selected::Project(docker)),
    );
    act(&mut harness, Action::ToggleCleanup(Selected::Folder(llama)));
    // The bar says that some of it is cleared by a tool, not moved to the Trash.
    harness.get_by_label("Review & Clear…");

    let ids = harness.state().screen.collector.items().to_vec();
    act(&mut harness, Action::AskToRemove(ids.clone()));
    harness.get_by_label_contains("Docker clears its items with its own command");
    screenshot(&mut harness, "review-clear-daylight");
    harness.get_by_label("true image prune -a -f");
    // Clearing asks once more, naming only what has no way back; Cancel goes back.
    let mixed = "Clear & Move to Trash…";
    harness.get_by_label(mixed).click();
    harness.run_steps(3);
    harness.get_by_label("Clear 3 items for good?");
    harness.get_by_label_contains("The other item goes to the Trash.");
    assert!(harness.state().screen.clearing.is_none(), "nothing ran yet");
    screenshot(&mut harness, "clear-for-good-daylight");
    harness.get_by_label("Cancel").click();
    harness.run_steps(3);
    harness.get_by_label(mixed);

    act(&mut harness, Action::Remove(ids, Removal::Delete));
    for _ in 0..100 {
        if harness.state().screen.clearing.is_none() {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
        harness.run_steps(1);
    }
    harness.run_steps(2);
    assert!(harness.state().screen.clearing.is_none());
    let report = &harness.state().screen.report.as_ref().unwrap().1;
    let docker = report
        .caches
        .groups
        .iter()
        .find(|g| g.tool == Some("Docker"))
        .unwrap();
    // What Docker cleared is gone; the volumes it keeps stay.
    assert_eq!(docker.size, 0);
    assert_eq!(docker.kept, 8_300_000);
    // The model's own blob and manifest are gone; the other model is untouched.
    let models = scanned._home.path().join(".ollama/models");
    assert!(!models.join("blobs/sha256-11a3a").exists());
    assert!(
        !models
            .join("manifests/registry.ollama.ai/library/llama3.1/70b")
            .exists()
    );
    assert!(models.join("blobs/sha256-c0de").exists());
    assert_eq!(harness.state().screen.cleanup_len(), 0);
    harness.get_by_label_contains("Cleared 4 items");
}

/// A build folder is removed beside the window, which stays busy until it is done;
/// then the folder is gone from the disk and the list, and the toast says so.
#[test]
fn build_folders_are_removed_beside_the_window() {
    let (scanned, mut harness) = scanned(Theme::Light);
    let target = id_of(&harness, "target");
    let path = harness.state().screen.session.tree().unwrap().path(target);
    let ctx = harness.ctx.clone();
    harness
        .state_mut()
        .screen
        .apply(&ctx, Action::Remove(vec![target], Removal::Delete));
    if harness.state().screen.session.is_removing() {
        assert!(flows::Screen::busy(&harness.state().screen));
    }
    let deadline = Instant::now() + Duration::from_secs(20);
    while harness.state().screen.session.is_removing() {
        harness.step();
        assert!(Instant::now() < deadline, "removal did not finish");
        std::thread::sleep(Duration::from_millis(5));
    }
    harness.run_steps(3);
    assert!(!path.exists());
    assert!(
        !harness
            .state()
            .screen
            .session
            .tree()
            .unwrap()
            .contains(target)
    );
    harness.get_by_label_contains("Deleted 1 item");
    drop(scanned);
}

fn temp_dir() -> tempfile::TempDir {
    testkit::temp_dir(env!("CARGO_PKG_NAME"))
}

#[test]
fn the_theme_sort_and_recent_scans_survive_a_restart() {
    // Daylight and Size, since Ember and Age are what a fresh install has anyway.
    let (scanned, mut harness) = scanned(Theme::Dark);
    act(
        &mut harness,
        Action::SetTheme(theme::ThemeId::Daylight.into()),
    );
    act(&mut harness, Action::SetSort(SortBy::Size));
    let mut storage = MemoryStorage::default();
    eframe::App::save(harness.state_mut(), &mut storage);
    let saved = eframe::Storage::get_string(&storage, eframe::APP_KEY).unwrap();
    for field in ["theme_id", "sort", "recent"] {
        assert!(
            saved.contains(field),
            "{field} is saved under its old name: {saved}"
        );
    }

    let storage: &'static MemoryStorage = Box::leak(Box::new(storage));
    let reopened = Harness::builder()
        .with_size(egui::vec2(1200.0, 780.0))
        .build_eframe(move |cc| {
            theme::install(&cc.egui_ctx);
            cc.storage = Some(storage);
            App::new(cc, None)
        });
    assert_eq!(theme::active(&reopened.ctx), theme::ThemeId::Daylight);
    assert!(reopened.state().screen.view.sort == SortBy::Size);
    assert_eq!(
        reopened.state().screen.settings().recent[0].path,
        scanned._folder.path()
    );
}

#[test]
fn the_ai_helper_is_told_which_project_is_open() {
    let (_scanned, mut harness) = scanned(Theme::Light);
    let open = |harness: &Harness<'_, App>| {
        let mut open = None;
        flows::Screen::picks(&harness.state().screen, &harness.ctx, &mut |picks| {
            open = picks.unwrap().open;
        });
        open
    };
    assert_eq!(open(&harness), None);
    let project = id_of(&harness, "raycaster");
    act(&mut harness, Action::Open(Some(project)));
    assert_eq!(open(&harness), Some(project));
}

/// A path in an answer opens its project; a build folder is selected there. A folder with
/// projects in it has no place in the map.
#[test]
fn a_path_in_an_answer_opens_its_project() {
    let (_scanned, mut harness) = scanned(Theme::Light);
    let (project, target) = (id_of(&harness, "raycaster"), id_of(&harness, "target"));
    let mut opens = Vec::new();
    flows::Screen::picks(&harness.state().screen, &harness.ctx, &mut |picks| {
        let picks = picks.unwrap();
        let inside = picks.tree.node(target).children[0];
        opens = [project, target, inside, sweep::scan::Tree::ROOT]
            .map(|id| picks.marks.opens(id))
            .into();
    });
    assert_eq!(opens, [Some(project), Some(target), Some(target), None]);

    let view = |harness: &Harness<'_, App>| {
        let view = &harness.state().screen.view;
        (view.tab, view.opened, view.selected)
    };
    act(&mut harness, Action::SetTab(Tab::Caches));
    act(&mut harness, Action::from(flows::Event::Open(project)));
    let selected = Some(Selected::Project(project));
    assert_eq!(view(&harness), (Tab::Projects, Some(project), selected));
    act(&mut harness, Action::SetTab(Tab::Caches));
    act(&mut harness, Action::from(flows::Event::Open(target)));
    let selected = Some(Selected::Folder(target));
    assert_eq!(view(&harness), (Tab::Projects, Some(project), selected));
}

#[test]
fn the_ai_helper_suggests_only_build_folders_and_marks_them_in_the_list() {
    let (_scanned, mut harness) = scanned(Theme::Light);
    let root = harness
        .state()
        .screen
        .session
        .tree()
        .unwrap()
        .root_path
        .clone();
    let project = root.join("raycaster");
    let target = root.join("raycaster/target");
    let dir = tempfile::tempdir().unwrap();
    let script = ai::testing::answering_with(&[ai::testing::proposing(&[
        (&project, "A whole project"),
        (&target, "Rebuilt by cargo build"),
    ])]);
    ai::testing::fake_program(dir.path(), "claude", &script);
    harness.state_mut().helper = flows::Helper::default()
        .with_finder(flows::helper::Finder::only(vec![dir.path().to_path_buf()]));

    harness.get_by_label("AI Helper").click();
    harness.run_steps(2);
    harness.get_by_label("Turn On AI Helper").click();
    let deadline = Instant::now() + Duration::from_secs(10);
    while harness
        .query_by_label_contains("what’s safe to clear")
        .is_none()
    {
        harness.step();
        assert!(Instant::now() < deadline, "the chat never opened");
        std::thread::sleep(Duration::from_millis(5));
    }
    harness.state_mut().helper.ask("What can I clear?");
    let deadline = Instant::now() + Duration::from_secs(10);
    harness.run_steps(2);
    while harness.state().helper.is_waiting() {
        harness.step();
        assert!(Instant::now() < deadline, "the answer never finished");
        std::thread::sleep(Duration::from_millis(5));
    }
    harness.run_steps(3);

    harness.get_by_label("Rebuilt by cargo build");
    assert!(
        harness.query_by_label("A whole project").is_none(),
        "a project itself is never suggested"
    );
    let target_id = id_of(&harness, "target");
    assert!(harness.state().screen.suggested.contains(&target_id));
    harness.get_by_label_contains("Add 1 to Cleanup");
    screenshot(&mut harness, "helper-suggestion");

    harness.get_by_label_contains("Add 1 to Cleanup").click();
    harness.run_steps(3);
    assert_eq!(harness.state().screen.collector.items(), [target_id]);
    assert!(harness.state().screen.suggested.is_empty());
}

/// ⌘ and a click puts a project's build folders in Cleanup, from the list and from the
/// map, and the same again takes them out.
#[test]
fn command_click_puts_a_project_in_cleanup_and_takes_it_out() {
    use egui::accesskit::Role;
    let (_scanned, mut harness) = scanned(Theme::Light);
    for expected in [1, 0] {
        harness
            .get_by_role_and_label(Role::ListItem, "raycaster")
            .click_modifiers(egui::Modifiers::COMMAND);
        harness.run_steps(3);
        assert_eq!(harness.state().screen.cleanup_len(), expected);
    }
    // Raycaster's tile: the second biggest, at the bottom left of the map.
    let at = egui::pos2(520.0, 600.0);
    let raycaster = id_of(&harness, "raycaster");
    for expected in [1, 0] {
        harness.hover_at(at);
        harness.run_steps(2);
        for pressed in [true, false] {
            harness.event_modifiers(
                egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::COMMAND,
                },
                egui::Modifiers::COMMAND,
            );
            harness.step();
        }
        harness.run_steps(3);
        assert_eq!(harness.state().screen.cleanup_len(), expected);
        assert_ne!(
            harness.state().screen.view.selected,
            Some(Selected::Project(raycaster)),
            "it isn't selected too"
        );
    }
}

#[test]
fn the_project_list_works_from_the_keyboard() {
    use egui::Key;
    let (_scanned, mut harness) = scanned(Theme::Dark);
    let press = |harness: &mut Harness<'_, App>, key: Key| {
        harness.key_press(key);
        harness.run_steps(4);
    };
    // The scanned folder is selected to begin with; the first project is under it.
    press(&mut harness, Key::ArrowDown);
    let Some(Selected::Project(project)) = harness.state().screen.view.selected else {
        panic!("no project selected");
    };
    press(&mut harness, Key::Space);
    assert!(harness.state().screen.cleanup_len() > 0);
    press(&mut harness, Key::Space);
    assert_eq!(harness.state().screen.cleanup_len(), 0);
    // Right opens it, then goes to its first build folder; Left comes back.
    press(&mut harness, Key::ArrowRight);
    assert!(harness.state().screen.view.expanded.contains(&project));
    press(&mut harness, Key::ArrowRight);
    assert!(matches!(
        harness.state().screen.view.selected,
        Some(Selected::Folder(_))
    ));
    press(&mut harness, Key::ArrowLeft);
    assert_eq!(
        harness.state().screen.view.selected,
        Some(Selected::Project(project))
    );
    press(&mut harness, Key::Enter);
    assert_eq!(harness.state().screen.view.opened, Some(project));
    harness.key_press_modifiers(egui::Modifiers::COMMAND, Key::OpenBracket);
    harness.run_steps(3);
    assert_eq!(harness.state().screen.view.opened, None);
}
