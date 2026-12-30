//! Tests that run the real app headless (egui_kittest).
//!
//! Set `DISKSWEEP_SCREENSHOTS=<folder>` to also save a picture of each screen there.

use super::views::MapView;
use super::{Action, App, theme};
use eframe::egui::{self, Theme};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use flows::Screen as _;
use flows::first_page::{self, Click, HINT};
use kit::widgets::ToastKind;
use std::fs;
use std::time::{Duration, Instant};
use sweep::scan::scanner::ScannedEntry;
use sweep::scan::tree::{HiddenSpace, NodeId, Tree};
use sweep::system::locks::Lock;
use sweep::system::removal::Removal;
use sweep::system::volumes::Volume;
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
            let mut app = App::default();
            // Never this computer's own Claude Code.
            app.helper = flows::Helper::default().with_finder(finder_in(Vec::new()));
            app
        })
}

fn finder_in(dirs: Vec<std::path::PathBuf>) -> flows::helper::Finder {
    flows::helper::Finder::only(dirs)
}

/// Saves a picture of the window when screenshots were asked for (`DISKSWEEP_SCREENSHOTS`).
fn screenshot<State>(harness: &mut Harness<'_, State>, name: &str) {
    testkit::screenshot(harness, "DISKSWEEP_SCREENSHOTS", name);
}

/// A small folder with files of different types in a few folders.
fn sample_folder() -> tempfile::TempDir {
    let dir = temp_dir();
    let files: &[(&str, usize)] = &[
        ("Movies/trip.mov", 900_000),
        ("Movies/wedding.mov", 600_000),
        ("Movies/Raw/A001.braw", 500_000),
        ("Movies/Raw/A002.braw", 420_000),
        ("Downloads/backup.zip", 380_000),
        ("Downloads/Xcode.xip", 300_000),
        ("Downloads/setup.dmg", 160_000),
        ("Developer/app/main.rs", 40_000),
        ("Developer/app/target/build.o", 350_000),
        ("Pictures/IMG_1.heic", 120_000),
        ("Pictures/IMG_2.heic", 110_000),
        ("Music/song.mp3", 90_000),
        ("notes.txt", 9_000),
    ];
    for (path, size) in files {
        let path = dir.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, vec![1u8; *size]).unwrap();
    }
    dir
}

fn scanned(theme_kind: Theme) -> (tempfile::TempDir, Harness<'static, App>) {
    let folder = sample_folder();
    let mut harness = harness(theme_kind);
    harness
        .state_mut()
        .screen
        .start_scan(folder.path().to_path_buf());
    harness.step();
    finish_scan(&mut harness);
    (folder, harness)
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
    let session = &harness.state().screen.session;
    assert!(
        session.tree().is_some(),
        "the scan ended without a result: {:?}",
        session.error()
    );
}

/// Steps the app until the running removal has finished (it runs on another thread).
fn finish_removal(harness: &mut Harness<'_, App>) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while harness.state().screen.session.is_removing() {
        harness.step();
        assert!(Instant::now() < deadline, "removal did not finish");
        std::thread::sleep(Duration::from_millis(5));
    }
    harness.run_steps(3);
}

/// The welcome screen of a Mac with two disks, `home` scanned before, and a fake `claude`
/// (or none). Returns the folder that holds it.
fn welcome(
    harness: &mut Harness<'_, App>,
    home: &std::path::Path,
    claude: Option<&str>,
) -> tempfile::TempDir {
    let dir = with_helper(harness, claude);
    let volume = |name: &str, mount: &str, total: u64, free: u64| Volume {
        name: name.into(),
        mount_point: mount.into(),
        total_bytes: total,
        available_bytes: free,
        removable: false,
    };
    const GB: u64 = 1_000_000_000;
    let screen = &mut harness.state_mut().screen;
    screen.places.volumes = vec![
        volume("Macintosh HD", "/", 995 * GB, 214 * GB),
        volume("Backup", "/Volumes/Backup", 2_000 * GB, 1_400 * GB),
    ];
    screen.places.home = Some(home.to_path_buf());
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    screen.recent = vec![
        super::RecentScan {
            path: home.to_path_buf(),
            total_size: 306 * GB,
            scanned_at: now,
        },
        super::RecentScan {
            path: "/Volumes/Backup/Projects".into(),
            total_size: 84_200_000_000,
            scanned_at: now - 3 * 86_400,
        },
    ];
    // Looking for `claude` takes a moment.
    let deadline = Instant::now() + Duration::from_secs(10);
    while flows::helper::offer(&harness.ctx).installed.is_none() {
        harness.step();
        assert!(Instant::now() < deadline, "never looked for Claude Code");
        std::thread::sleep(Duration::from_millis(5));
    }
    harness.run_steps(2);
    dir
}

fn type_question(harness: &mut Harness<'_, App>, question: &str) {
    harness.get_by_label(HINT).focus();
    harness.run_steps(2);
    harness.get_by_label(HINT).type_text(question);
    harness.run_steps(2);
}

/// Chooses a place on the first page by the start of its button's label.
fn choose_place(harness: &mut Harness<'_, App>, name: &str) {
    harness.get_by_label_contains(&format!("{name}, ")).click();
    harness.run_steps(3);
}

#[test]
fn the_first_page_says_how_full_the_disk_is_and_offers_a_scan_and_a_question() {
    for (theme_kind, name) in [(Theme::Light, "daylight"), (Theme::Dark, "ember")] {
        let mut harness = harness(theme_kind);
        let _claude = welcome(&mut harness, "/Users/sam".as_ref(), Some(&answering("Hi.")));
        harness.get_by_label("Macintosh HD is 78% full");
        for place in ["Macintosh HD, 214 GB free", "Home, 306 GB, today"] {
            harness.get_by_label(place);
        }
        // One column: the places fill it, and the buttons end where they do.
        let first = harness.get_by_label("Macintosh HD, 214 GB free").rect();
        let last = harness.get_by_label("Another folder…").rect();
        let scan = harness.get_by_label("Scan").rect();
        assert_eq!((first.left(), last.right()), (200.0, 1000.0));
        assert_eq!((first.top(), last.top()), (first.top(), first.top()));
        assert_eq!(scan.right(), 1000.0);
        // Home has a button of its own, so only the other folder is listed.
        harness.get_by_label_contains("Scan /Volumes/Backup/Projects again");
        assert!(
            harness
                .query_by_label_contains("Scan /Users/sam again")
                .is_none()
        );
        assert!(harness.query_by_label("Set It Up").is_none());
        screenshot(&mut harness, &format!("welcome-{name}"));
        // Only looking whether `claude` is there doesn't turn anything on.
        assert!(!harness.state().helper.settings().turned_on);
        assert!(harness.state().helper.status().is_none());
    }
}

#[test]
fn picking_a_place_changes_the_title() {
    let mut harness = harness(Theme::Light);
    let _claude = welcome(&mut harness, "/Users/sam".as_ref(), None);
    choose_place(&mut harness, "Home");
    harness.get_by_label("Home takes up 306 GB");
    harness.get_by_label("Home, Scanned today");
    screenshot(&mut harness, "welcome-home");
    choose_place(&mut harness, "Backup");
    harness.get_by_label("Backup is 30% full");
    harness.state_mut().screen.recent.clear();
    choose_place(&mut harness, "Home");
    harness.get_by_label("What’s filling Home?");
    harness.get_by_label("Home, Not scanned yet");
    assert!(harness.query_by_label("Recent").is_none());
}

#[test]
fn a_folder_chosen_or_dropped_on_the_welcome_screen_waits_for_the_button() {
    let folder = sample_folder();
    let mut harness = harness(Theme::Light);
    let _claude = welcome(&mut harness, "/Users/sam".as_ref(), None);
    let screen = &mut harness.state_mut().screen;
    screen.open_folder(folder.path().to_path_buf());
    harness.run_steps(3);
    assert!(!harness.state().screen.session.is_scanning());
    let name = super::file_name(folder.path());
    harness.get_by_label(&format!("What’s filling {name}?"));
    harness.get_by_label("Scan").click();
    harness.step();
    finish_scan(&mut harness);
    let root = &harness.state().screen.session.tree().unwrap().root_path;
    assert_eq!(root, folder.path());
    // With results on screen, it is scanned at once.
    let screen = &mut harness.state_mut().screen;
    screen.open_folder(folder.path().join("Movies"));
    assert!(screen.session.is_scanning());
    finish_scan(&mut harness);
}

#[test]
fn without_claude_code_the_first_page_only_scans() {
    for (theme_kind, name) in [(Theme::Light, "daylight"), (Theme::Dark, "ember")] {
        let mut harness = harness(theme_kind);
        let _claude = welcome(&mut harness, "/Users/sam".as_ref(), None);
        harness.get_by_label("Scan");
        harness.get_by_label("Set It Up");
        assert!(harness.query_by_label(HINT).is_none());
        assert!(harness.query_by_label("What’s safe to clear?").is_none());
        screenshot(&mut harness, &format!("welcome-no-claude-{name}"));
    }
}

#[test]
fn the_first_question_says_it_turns_the_helper_on_and_is_answered_after_the_scan() {
    for (theme_kind, name) in [(Theme::Light, "daylight"), (Theme::Dark, "ember")] {
        let folder = sample_folder();
        let mut harness = harness(theme_kind);
        let _claude = welcome(
            &mut harness,
            folder.path(),
            Some(&answering("Your Movies folder is the biggest.")),
        );
        choose_place(&mut harness, "Home");
        let recent = harness.get_by_label("Recent").rect();
        harness.get_by_label("What’s safe to clear?").click();
        harness.run_steps(3);
        harness.get_by_label("This turns on the AI helper. You’re only asked this once.");
        harness.get_by_label("Names, paths, sizes and dates.");
        assert_eq!(harness.get_by_label("Recent").rect(), recent);
        screenshot(&mut harness, &format!("welcome-ask-{name}"));
        assert!(!harness.state().helper.settings().turned_on);

        harness.get_by_label("Turn On and Ask").click();
        harness.step();
        finish_scan(&mut harness);
        wait_for(&mut harness, "Your Movies folder is the biggest.");
        harness.run_steps(3);
        harness.get_by_label("What’s safe to clear?");
        let helper = &harness.state().helper;
        assert!(helper.is_open() && helper.settings().turned_on);
        assert!(harness.state().screen.start.waiting.is_none());
        screenshot(&mut harness, &format!("welcome-answered-{name}"));
    }
}

#[test]
fn just_a_scan_leaves_the_helper_off_and_the_question_unasked() {
    let folder = sample_folder();
    let mut harness = harness(Theme::Light);
    let _claude = welcome(&mut harness, folder.path(), Some(&answering("Hi.")));
    choose_place(&mut harness, "Home");
    // Return in the empty box has nothing to ask.
    harness.get_by_label(HINT).focus();
    harness.run_steps(2);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(2);
    assert!(!harness.state().screen.session.is_scanning());
    assert!(harness.state().screen.session.tree().is_none());

    type_question(&mut harness, "What is old?");
    harness.get_by_label("Scan").click();
    harness.step();
    finish_scan(&mut harness);
    let helper = &harness.state().helper;
    assert!(!helper.is_open() && !helper.settings().turned_on && !helper.has_chat());
}

#[test]
fn once_on_a_question_scans_without_asking_again() {
    for (theme_kind, name) in [(Theme::Light, "daylight"), (Theme::Dark, "ember")] {
        let folder = sample_folder();
        let mut harness = harness(theme_kind);
        let _claude = welcome(&mut harness, folder.path(), Some(&answering("Hi.")));
        harness.state_mut().helper.turn_on();
        harness.run_steps(3);
        screenshot(&mut harness, &format!("welcome-on-{name}"));
        choose_place(&mut harness, "Home");
        type_question(&mut harness, "What is old?");
        screenshot(&mut harness, &format!("welcome-on-ask-{name}"));
        harness.get_by_label("Scan & Ask");
        assert!(harness.query_by_label("What it sends").is_none());
        harness.get_by_label("Clear the question").click();
        harness.run_steps(2);
        assert!(harness.state().screen.start.question.is_empty());

        // Return asks.
        type_question(&mut harness, "What is old?");
        harness.key_press(egui::Key::Enter);
        harness.step();
        finish_scan(&mut harness);
        wait_for(&mut harness, "Hi.");
        harness.get_by_label("What is old?");
    }
}

#[test]
fn the_model_can_be_changed_on_the_first_page() {
    let mut harness = harness(Theme::Dark);
    let _claude = welcome(&mut harness, "/Users/sam".as_ref(), Some(LISTING_MODELS));
    harness.state_mut().helper.turn_on();
    // The one Claude Code picks goes by its own name, before any question.
    wait_for(&mut harness, "Model: Sonnet 5.6, effort: Medium");
    harness
        .get_by_label("Model: Sonnet 5.6, effort: Medium")
        .click();
    harness.run_steps(3);
    screenshot(&mut harness, "welcome-model");
    assert!(harness.query_by_label_contains("Default").is_none());
    harness.get_by_label("Opus 5.6").click();
    harness.run_steps(3);
    harness.get_by_label("Model: Opus 5.6, effort: Medium");
    let model = harness.state().helper.settings().model;
    assert_eq!(model, flows::helper::Model::Opus);
}

#[test]
fn a_signed_out_claude_code_says_how_to_sign_in_in_the_boxs_place() {
    for (theme_kind, name) in [(Theme::Light, "daylight"), (Theme::Dark, "ember")] {
        let mut harness = harness(theme_kind);
        let signed_out = r#"echo '{"loggedIn": false}'"#;
        let claude = welcome(&mut harness, "/Users/sam".as_ref(), Some(signed_out));
        harness.state_mut().helper.turn_on();
        wait_for(&mut harness, "Copy Command");
        harness.get_by_label_contains("Claude Code isn’t signed in");
        assert!(harness.query_by_label(HINT).is_none());
        harness.get_by_label("Scan");
        screenshot(&mut harness, &format!("welcome-signed-out-{name}"));
        ai::testing::fake_program(claude.path(), "claude", &answering("Hi."));
        harness.get_by_label("Check Again").click();
        wait_for(&mut harness, HINT);
    }
}

#[test]
fn a_recent_scan_takes_the_question_along_but_never_turns_the_helper_on() {
    let folder = sample_folder();
    let mut harness = harness(Theme::Light);
    let _claude = welcome(&mut harness, "/Users/sam".as_ref(), Some(&answering("Hi.")));
    harness.state_mut().screen.recent[1].path = folder.path().to_path_buf();
    type_question(&mut harness, "What is old?");
    let again = format!("Scan {} again", folder.path().display());
    harness.get_by_label_contains(&again).click();
    harness.run_steps(3);
    // It is only chosen: the button says what a first question does.
    assert!(!harness.state().screen.session.is_scanning());
    let name = super::file_name(folder.path());
    harness.get_by_label(&format!("{name} takes up 84.2 GB"));
    harness.get_by_label("Turn On and Ask");

    harness.state_mut().screen.start.picked = None;
    harness.state_mut().helper.turn_on();
    harness.run_steps(2);
    harness.get_by_label_contains(&again).click();
    harness.step();
    finish_scan(&mut harness);
    wait_for(&mut harness, "Hi.");
    harness.get_by_label("What is old?");
}

/// What the first page shows in a window of its own, so a scan can stand still.
struct Shown {
    size: egui::Vec2,
    offer: flows::helper::Offer,
    /// The path of the scan that runs, 184 GB in.
    scan: Option<&'static str>,
    /// Things ease into place instead of standing still.
    moves: bool,
    start: first_page::Start,
    clicks: Vec<Click>,
}

impl Default for Shown {
    fn default() -> Self {
        Shown {
            size: egui::vec2(1200.0, 724.0),
            offer: flows::helper::Offer {
                installed: Some(true),
                turned_on: true,
                ..Default::default()
            },
            scan: None,
            moves: false,
            start: Default::default(),
            clicks: Vec::new(),
        }
    }
}

fn first_page(theme_kind: Theme, shown: Shown) -> Harness<'static, Shown> {
    const GB: u64 = 1_000_000_000;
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
                // Stands still in pictures.
                kit::motion::set_reduced(ui.ctx(), !shown.moves);
                let ground = theme::palette(ui.ctx()).ground;
                ui.painter().rect_filled(ui.max_rect(), 0, ground);
                let volume = |name: &str, mount: &str, total: u64, free: u64| Volume {
                    name: name.into(),
                    mount_point: mount.into(),
                    total_bytes: total * GB,
                    available_bytes: free * GB,
                    removable: false,
                };
                let mut places = super::Places::default();
                places.home = Some("/Users/sam".into());
                places.volumes = vec![
                    volume("Macintosh HD", "/", 995, 214),
                    volume("Backup", "/Volumes/Backup", 2_000, 760),
                ];
                const DAY: u64 = 86_400;
                let recent = [
                    ("/Users/sam", 306_000_000_000, 0),
                    ("/Volumes/Backup/Projects", 84_200_000_000, 3 * DAY),
                    ("/Users/sam/Downloads", 21_700_000_000, 7 * DAY),
                ]
                .map(|(path, total_size, ago)| super::RecentScan {
                    path: path.into(),
                    total_size,
                    scanned_at: 100 * DAY - ago,
                });
                let status = shown.scan.map(|path| sweep::scan::session::ScanStatus {
                    path: path.into(),
                    is_new_scan: true,
                    files: 268_114,
                    dirs: 31_902,
                    bytes: 184 * GB,
                    errors: 0,
                    elapsed: Duration::from_millis(6_400),
                });
                let page = super::screens::welcome::Welcome {
                    places: &places,
                    recent: &recent,
                    now: 100 * DAY,
                    offer: shown.offer,
                    surface: kit::frame::Surface::Panels,
                    scan: status.as_ref(),
                };
                let click = super::screens::welcome::show(ui, &page, &mut shown.start);
                shown.clicks.extend(click);
            },
            shown,
        );
    harness.run_steps(3);
    harness
}

/// The line around the question box runs from the sparkle to the far corner, and typing
/// moves nothing.
#[test]
fn the_question_box_draws_its_line_when_it_is_chosen() {
    for (theme_kind, theme) in [(Theme::Light, "daylight"), (Theme::Dark, "ember")] {
        let shown = Shown {
            moves: true,
            ..Default::default()
        };
        let mut harness = first_page(theme_kind, shown);
        harness.run_steps(20);
        let before = parts_of(&harness, "Scan");
        harness.get_by_label(HINT).focus();
        for frame in 0..5 {
            harness.run_steps(4);
            screenshot(&mut harness, &format!("ring-{frame}-{theme}"));
        }
        harness.get_by_label(HINT).type_text("What is old?");
        harness.run_steps(4);
        screenshot(&mut harness, &format!("ring-typed-{theme}"));
        harness.run_steps(20);
        assert_eq!(before, parts_of(&harness, "Scan"));
        harness.get_by_label("Scan & Ask").click();
        harness.run_steps(2);
        let clicks = &harness.state().clicks;
        assert!(matches!(clicks[..], [Click::ScanAndAsk(..)]));
    }
}

/// Where the parts of the page are that are there before a scan and during one.
fn parts_of(harness: &Harness<'_, Shown>, button: &str) -> Vec<egui::Rect> {
    let mut rects: Vec<_> = ["Macintosh HD, ", "Home, ", "Backup, "]
        .map(|place| harness.get_by_label_contains(place).rect())
        .into();
    rects.push(harness.get_by_label("Recent").rect());
    rects.push(harness.get_by_label(button).rect());
    rects.push(harness.get_by_label_contains("Projects again").rect());
    rects
}

#[test]
fn a_scan_runs_on_the_same_page_and_moves_nothing() {
    scan_moves_nothing(Theme::Light, "daylight");
}

#[test]
fn a_scan_runs_on_the_same_page_and_moves_nothing_in_ember() {
    scan_moves_nothing(Theme::Dark, "ember");
}

fn scan_moves_nothing(theme_kind: Theme, theme: &str) {
    let question = Some("What’s safe to clear?");
    let off = flows::helper::Offer {
        installed: Some(true),
        ..Default::default()
    };
    let on = Shown::default().offer;
    let none = flows::helper::Offer {
        installed: Some(false),
        ..Default::default()
    };
    let (wide, small) = (Shown::default().size, egui::vec2(600.0, 724.0));
    for (name, size, offer, waiting) in [
        ("on", wide, on, None),
        ("question", wide, on, question),
        ("off", wide, off, None),
        ("none", wide, none, None),
        ("small", small, on, None),
        ("small-question", small, on, question),
    ] {
        let shown = |scan, waiting: Option<&str>| Shown {
            size,
            offer,
            scan,
            start: first_page::Start {
                waiting: waiting.map(str::to_owned),
                ..Default::default()
            },
            ..Default::default()
        };
        let before = parts_of(&first_page(theme_kind, shown(None, None)), "Scan");
        // Places with a button, and a recent scan's folder, which has none.
        for path in ["/", "/Users/sam/Downloads"] {
            let mut during = first_page(theme_kind, shown(Some(path), waiting));
            let what = format!("{name} {theme} {path}");
            assert_eq!(before, parts_of(&during, "Cancel"), "{what}");
            if path == "/" {
                during.get_by_label("184 GB found in Macintosh HD");
                screenshot(&mut during, &format!("scanning-{name}-{theme}"));
            }
        }
    }
}

#[test]
fn a_question_can_be_asked_and_taken_back_while_the_scan_runs() {
    let shown = Shown {
        scan: Some("/"),
        ..Default::default()
    };
    let mut harness = first_page(Theme::Dark, shown);
    harness.get_by_label("Answers after the scan");
    harness.get_by_label("What’s safe to clear?").click();
    harness.run_steps(2);
    harness.get_by_label("Ask").click();
    harness.run_steps(2);
    assert!(matches!(
        &harness.state().clicks[..],
        [Click::AskAfterScan(question)] if question == "What’s safe to clear?"
    ));

    let shown = Shown {
        scan: Some("/"),
        start: first_page::Start {
            waiting: Some("What’s safe to clear?".into()),
            ..Default::default()
        },
        ..Default::default()
    };
    let mut harness = first_page(Theme::Dark, shown);
    harness.get_by_label("Your question: What’s safe to clear?");
    harness.get_by_label("Claude answers this when the scan is done");
    assert!(harness.query_by_label("Ask").is_none());
    harness.get_by_label("Remove the question").click();
    harness.run_steps(2);
    harness.get_by_label("Cancel").click();
    harness.run_steps(2);
    assert!(matches!(
        harness.state().clicks[..],
        [Click::RemoveQuestion, Click::CancelScan]
    ));
}

#[test]
fn nothing_else_can_be_scanned_while_a_scan_runs() {
    let shown = Shown {
        scan: Some("/"),
        ..Default::default()
    };
    let mut harness = first_page(Theme::Light, shown);
    for label in ["Backup, ", "Another folder…", "Projects again"] {
        harness.get_by_label_contains(label).click();
        harness.run_steps(2);
    }
    assert!(harness.state().clicks.is_empty());
}

#[test]
fn a_question_asked_during_the_scan_is_answered_after_it() {
    let folder = sample_folder();
    let mut harness = harness(Theme::Light);
    let _claude = welcome(&mut harness, folder.path(), Some(&answering("Movies is.")));
    let ctx = harness.ctx.clone();
    let screen = &mut harness.state_mut().screen;
    screen.start_scan(folder.path().to_path_buf());
    screen.apply(&ctx, Action::AskAfterScan("What is biggest?".into()));
    finish_scan(&mut harness);
    wait_for(&mut harness, "Movies is.");
    assert!(harness.state().helper.settings().turned_on);
}

#[test]
fn a_long_question_grows_the_box_and_pushes_down_what_follows() {
    let long = "What did I download last year and never open again, and which of the old \
                project folders could I archive to the Backup disk without breaking anything?";
    let before = first_page(Theme::Light, Shown::default());
    let mut shown = Shown::default();
    shown.start.question = long.into();
    let mut harness = first_page(Theme::Light, shown);
    let recent = |harness: &Harness<'_, Shown>| harness.get_by_label("Recent").rect().top();
    assert!(recent(&harness) > recent(&before) + 10.0);
    let field = harness.get_by_label(HINT).rect();
    assert!(field.bottom() <= harness.get_by_label("Scan & Ask").rect().top());
    screenshot(&mut harness, "welcome-long");
}

#[test]
fn cancelling_the_scan_puts_the_question_back_in_the_box() {
    let folder = sample_folder();
    let mut harness = harness(Theme::Light);
    let _claude = welcome(&mut harness, folder.path(), Some(&answering("Hi.")));
    let question = "What is old?";
    let ask = Action::ScanAndAsk(folder.path().to_path_buf(), question.into());
    let ctx = harness.ctx.clone();
    let screen = &mut harness.state_mut().screen;
    screen.apply(&ctx, ask);
    screen.session.cancel();
    while harness.state().screen.session.is_scanning() {
        harness.step();
        std::thread::sleep(Duration::from_millis(5));
    }
    harness.run_steps(3);
    let screen = &harness.state().screen;
    assert!(screen.start.waiting.is_none());
    assert_eq!(screen.start.question, question);
    // The button turned the helper on, so it isn't asked again.
    harness.get_by_label("Scan & Ask");
    assert!(harness.state().helper.settings().turned_on);
}

#[test]
fn turning_the_helper_off_while_the_scan_runs_drops_the_question() {
    let folder = sample_folder();
    let mut harness = harness(Theme::Light);
    let _claude = welcome(&mut harness, folder.path(), Some(&answering("Hi.")));
    let ask = Action::ScanAndAsk(folder.path().to_path_buf(), "What is old?".into());
    let ctx = harness.ctx.clone();
    harness.state_mut().screen.apply(&ctx, ask);
    flows::helper::switch(&ctx, false);
    harness.step();
    finish_scan(&mut harness);
    harness.run_steps(3);
    let helper = &harness.state().helper;
    assert!(!helper.settings().turned_on && !helper.is_open() && !helper.has_chat());
}

#[test]
fn a_question_waits_until_claude_code_is_signed_in() {
    let folder = sample_folder();
    let mut harness = harness(Theme::Dark);
    let signed_out = r#"echo '{"loggedIn": false}'"#;
    let claude = welcome(&mut harness, folder.path(), Some(signed_out));
    choose_place(&mut harness, "Home");
    type_question(&mut harness, "What is old?");
    harness.get_by_label("Turn On and Ask").click();
    harness.step();
    finish_scan(&mut harness);
    wait_for(&mut harness, "Claude Code isn’t signed in");
    ai::testing::fake_program(claude.path(), "claude", &answering("The trip video is."));
    harness.get_by_label("Check Again").click();
    wait_for(&mut harness, "The trip video is.");
}

#[test]
fn the_helper_can_be_turned_off_in_settings() {
    let (_folder, mut harness) = scanned(Theme::Light);
    act(&mut harness, Action::ShowSettings);
    assert!(harness.query_by_label("Turn Off AI Helper").is_none());
    act(&mut harness, Action::CloseDialog);
    let _claude = with_helper(&mut harness, Some(&answering("Hi.")));
    open_chat(&mut harness);
    act(&mut harness, Action::ShowSettings);
    screenshot(&mut harness, "settings-helper-on");
    harness.get_by_label("Turn Off AI Helper").click();
    harness.run_steps(3);
    let helper = &harness.state().helper;
    assert!(!helper.settings().turned_on && !helper.is_open());
    assert!(harness.query_by_label("Turn Off AI Helper").is_none());
}

#[test]
fn the_first_page_fits_a_narrow_window() {
    let shown = Shown {
        size: egui::vec2(560.0, 700.0),
        offer: flows::helper::Offer::default(),
        start: first_page::Start {
            picked: Some("/Users/sam/Projects/a-client-with-a-rather-long-name".into()),
            question: "What is this, and can any of it go?".into(),
            waiting: None,
        },
        ..Default::default()
    };
    let mut harness = first_page(Theme::Light, shown);
    screenshot(&mut harness, "welcome-narrow");
    for label in ["Another folder…", "Turn On and Ask", "Scan"] {
        let rect = harness.get_by_label(label).rect();
        assert!(
            rect.left() >= 16.0 && rect.right() <= 544.0,
            "{label}: {rect}"
        );
    }
    let facts = harness
        .get_by_label("Claude Code, your own sign-in.")
        .rect();
    assert!(facts.bottom() < harness.get_by_label("Recent").rect().top());
    harness.get_by_label("Another folder…").click();
    harness.run_steps(2);
    assert!(matches!(harness.state().clicks[..], [Click::ChooseFolder]));
}

#[test]
fn a_finished_scan_replaces_the_welcome_screen_and_is_remembered() {
    let folder = sample_folder();
    let mut harness = harness(Theme::Light);
    harness
        .state_mut()
        .screen
        .start_scan(folder.path().to_path_buf());
    harness.step();
    finish_scan(&mut harness);

    assert!(harness.query_by_label("Another folder…").is_none());
    let recent = &harness.state().screen.recent;
    assert_eq!(recent.len(), 1);
    assert_eq!(recent[0].path, folder.path());
}

#[test]
fn the_results_show_navigation_the_map_switch_and_the_cleanup_bar() {
    let (_folder, mut harness) = scanned(Theme::Light);
    harness.get_by_label("Scan Folder…");
    harness.get_by_label("Map");
    harness.get_by_label("Sunburst");
    harness.get_by_label("Review & Move to Trash…");
    let id = id_of(&harness, "Raw");
    act(&mut harness, Action::Select(id));
    let id = id_of(&harness, "Movies");
    act(&mut harness, Action::ShowInMap(id));
    assert_eq!(harness.state().screen.view.zoom, id_of(&harness, "Movies"));
    act(&mut harness, Action::Back);
    assert_eq!(harness.state().screen.view.zoom, Tree::ROOT);
    act(&mut harness, Action::Forward);
    assert_eq!(harness.state().screen.view.zoom, id_of(&harness, "Movies"));
    act(&mut harness, Action::Back);
    screenshot(&mut harness, "results-light");
}

#[test]
fn collected_items_show_in_the_bar_and_in_the_review() {
    let (_folder, mut harness) = scanned(Theme::Light);
    for name in ["backup.zip", "Xcode.xip", "target"] {
        let id = id_of(&harness, name);
        act(&mut harness, Action::ToggleCleanup(id));
    }
    harness.get_by_label("Remove backup.zip from Cleanup");
    harness.get_by_label("Remove target from Cleanup");

    // Collecting the folder they are in replaces them.
    let id = id_of(&harness, "Downloads");
    act(&mut harness, Action::ToggleCleanup(id));
    assert!(
        harness
            .query_by_label("Remove backup.zip from Cleanup")
            .is_none()
    );
    harness.get_by_label("Remove Downloads from Cleanup");

    let items = harness.state().screen.collector.items().to_vec();
    act(&mut harness, Action::AskToRemove(items));
    harness.get_by_label("in 2 items");
    assert!(
        !harness
            .get_by_label("Move to Trash")
            .accesskit_node()
            .is_disabled()
    );
    harness.get_by_label("Delete Permanently…");
    screenshot(&mut harness, "review");
}

#[test]
fn the_scanned_folder_itself_is_refused_in_the_review() {
    let (_folder, mut harness) = scanned(Theme::Light);
    act(&mut harness, Action::AskToRemove(vec![Tree::ROOT]));
    harness.get_by_label_contains("Protected: This is the scanned folder itself.");
    assert!(
        harness
            .get_by_label("Move to Trash")
            .accesskit_node()
            .is_disabled()
    );
    assert!(
        harness
            .get_by_label("Delete Permanently…")
            .accesskit_node()
            .is_disabled()
    );
}

#[test]
fn the_sunburst_works_in_dark_mode_and_in_a_small_window() {
    let (_folder, mut harness) = scanned(Theme::Dark);
    act(&mut harness, Action::SetMap(MapView::Sunburst));
    let id = id_of(&harness, "Raw");
    act(&mut harness, Action::Select(id));
    let id = id_of(&harness, "backup.zip");
    act(&mut harness, Action::ToggleCleanup(id));
    screenshot(&mut harness, "sunburst-dark");

    harness.set_size(egui::vec2(900.0, 560.0));
    act(&mut harness, Action::SetMap(MapView::Treemap));
    screenshot(&mut harness, "narrow");
}

#[test]
fn deleting_permanently_asks_once_more_and_cancel_goes_back() {
    let (_folder, mut harness) = scanned(Theme::Light);
    let id = id_of(&harness, "backup.zip");
    act(&mut harness, Action::AskToRemove(vec![id]));
    harness.get_by_label("Delete Permanently…").click();
    harness.run_steps(3);
    harness.get_by_label("Delete “backup.zip” permanently?");
    screenshot(&mut harness, "confirm-delete");

    harness.get_by_label("Cancel").click();
    harness.run_steps(3);
    assert!(
        harness
            .query_by_label("Delete “backup.zip” permanently?")
            .is_none()
    );
    harness.get_by_label("Remove “backup.zip”?");
    assert!(
        harness.state().screen.session.tree().unwrap().contains(id),
        "nothing was deleted"
    );
}

#[test]
fn delete_permanently_removes_the_file() {
    let (folder, mut harness) = scanned(Theme::Light);
    let id = id_of(&harness, "setup.dmg");
    act(&mut harness, Action::AskToDelete(vec![id]));
    harness.get_by_label("Delete Permanently").click();
    harness.run_steps(1);
    finish_removal(&mut harness);
    assert!(!folder.path().join("Downloads/setup.dmg").exists());
    assert!(!harness.state().screen.session.tree().unwrap().contains(id));
}

/// A delete that stops halfway: the folder stays, with the size of what is left, and what
/// is gone from inside it leaves Cleanup.
#[cfg(unix)]
#[test]
fn a_folder_deleted_halfway_shows_what_is_left() {
    use std::os::unix::fs::PermissionsExt;
    let (folder, mut harness) = scanned(Theme::Light);
    let downloads = folder.path().join("Downloads");
    let inner = downloads.join("locked/inner");
    std::fs::create_dir_all(&inner).unwrap();
    std::fs::write(inner.join("big.bin"), vec![7u8; 400_000]).unwrap();
    let id = id_of(&harness, "Downloads");
    act(&mut harness, Action::Rescan(id));
    finish_scan(&mut harness);
    let big = id_of(&harness, "big.bin");
    act(&mut harness, Action::ToggleCleanup(big));
    assert_eq!(harness.state().screen.collector.items(), [big]);
    let size = |harness: &Harness<'_, App>| {
        let tree = harness.state().screen.session.tree().unwrap();
        tree.node(id).size
    };
    let before = size(&harness);

    let lock = |mode| {
        let mode = std::fs::Permissions::from_mode(mode);
        std::fs::set_permissions(downloads.join("locked"), mode).unwrap();
    };
    lock(0o555);
    act(&mut harness, Action::AskToDelete(vec![id]));
    harness.get_by_label("Delete Permanently").click();
    harness.run_steps(1);
    finish_removal(&mut harness);
    lock(0o755);

    assert!(downloads.exists() && !inner.join("big.bin").exists());
    assert!(size(&harness) + 400_000 <= before, "the old size is shown");
    assert!(harness.state().screen.collector.items().is_empty());
    let error = harness.state().screen.error.clone().unwrap_or_default();
    assert!(error.contains("Could not delete"), "{error}");
}

#[test]
fn an_item_that_cannot_go_to_the_trash_is_only_deleted_after_asking() {
    let (folder, mut harness) = scanned(Theme::Light);
    let id = id_of(&harness, "setup.dmg");
    // What a failed move to the Trash leads to (a drive with no Trash, say).
    let review = flows::Review::after_trash_failed(
        harness.state().screen.session.tree().unwrap(),
        &[id],
        "Could not move setup.dmg to the Trash: no Trash on this volume".into(),
    );
    harness.state_mut().screen.review = Some(review);
    harness.run_steps(3);
    harness.get_by_label("“setup.dmg” can’t go to the Trash");
    screenshot(&mut harness, "trash-failed");
    assert!(folder.path().join("Downloads/setup.dmg").exists());

    harness.get_by_label("Delete Permanently").click();
    harness.run_steps(1);
    finish_removal(&mut harness);
    assert!(!folder.path().join("Downloads/setup.dmg").exists());
    assert!(!harness.state().screen.session.tree().unwrap().contains(id));
}

#[cfg(target_os = "macos")]
#[test]
fn how_to_allow_access_is_in_settings_and_not_on_the_first_page() {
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
    assert!(harness.state().screen.dialog == Some(super::screen::Dialog::FullDiskAccess));
}

#[test]
fn daylight_and_ember_can_be_chosen_in_settings() {
    let (_folder, mut harness) = scanned(Theme::Dark);
    act(&mut harness, Action::ShowSettings);
    for id in super::theme::ThemeId::ALL {
        harness.get_by_label(id.name());
    }
    assert!(
        harness.query_by_label("Check for Updates").is_none(),
        "only Dustpanda itself has releases"
    );
    harness.run_steps(20);
    screenshot(&mut harness, "settings");
    assert!(
        harness.query_by_label("Map colors").is_none(),
        "map colors are switched in the results header, not here"
    );
    harness.get_by_label("Daylight").click();
    harness.run_steps(3);
    assert_eq!(theme::active(&harness.ctx), super::theme::ThemeId::Daylight);
    act(&mut harness, Action::CloseDialog);
    act(&mut harness, Action::SetMap(MapView::Sunburst));
    screenshot(&mut harness, "light-sunburst");
}

#[test]
fn the_scan_menu_lists_places_and_recent_scans() {
    let (_folder, mut harness) = scanned(Theme::Dark);
    harness.get_by_label("Scan another place").click();
    harness.run_steps(3);
    harness.get_by_label("Locations");
    harness.get_by_label("Home");
    screenshot(&mut harness, "scan-menu");
    harness.get_by_label("Clear Recent").click();
    harness.run_steps(3);
    assert!(harness.state().screen.recent.is_empty());
    assert!(
        harness.query_by_label("Locations").is_none(),
        "the menu closes"
    );
}

#[test]
fn command_comma_opens_settings_from_any_screen() {
    let mut harness = harness(Theme::Light);
    harness.run_steps(2);
    harness.get_by_label("Settings (⌘,)");
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Comma);
    harness.run_steps(3);
    assert!(harness.state().screen.dialog == Some(super::screen::Dialog::Settings));
}

#[cfg(unix)]
#[test]
fn locked_folders_link_from_the_summary_line() {
    use std::os::unix::fs::PermissionsExt;
    let folder = sample_folder();
    let locked = folder.path().join("Locked");
    fs::create_dir(&locked).unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    let mut harness = harness(Theme::Dark);
    harness
        .state_mut()
        .screen
        .start_scan(folder.path().to_path_buf());
    harness.step();
    finish_scan(&mut harness);
    harness.run_steps(3);
    screenshot(&mut harness, "locked-header");
    harness.get_by_label("1 locked folder").click();
    harness.run_steps(3);
    let opened = harness.state().screen.dialog == Some(super::screen::Dialog::Locked);
    // Unlock it again so the temporary folder can be cleaned up.
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(opened, "the link opens the list of locked folders");
    // Your own folder, closed by its own permissions: not the administrator's, not macOS's.
    harness.get_by_label("Could not be read");
    assert!(harness.query_by_label("How to Allow Access").is_none());
}

/// A scan of a whole disk with 38.4 GB of hidden space and folders locked in each way.
/// `access` is whether the app had Full Disk Access when it scanned.
fn whole_disk(theme_kind: Theme, access: bool) -> Harness<'static, App> {
    let dir = ScannedEntry::dir;
    let gb = |name: &str, size: f64| ScannedEntry::file(name, (size * 1e9) as u64);
    let locked = |name: &str, lock| {
        let mut entry = ScannedEntry::dir(name, Vec::new());
        entry.flags.unreadable = true;
        entry.flags.lock = Some(lock);
        entry
    };
    let private = |name| {
        if access {
            dir(name, vec![gb("data", 0.4)])
        } else {
            locked(name, Lock::NeedsAccess)
        }
    };
    let unsure = if access {
        Lock::System
    } else {
        Lock::MayNeedAccess
    };
    let sam = dir(
        "sam",
        vec![
            gb("Movies", 95.7),
            gb("Pictures", 48.9),
            gb("Developer", 38.4),
            gb("Downloads", 21.7),
            dir(
                "Library",
                vec![
                    gb("Caches", 74.2),
                    private("Mail"),
                    private("Messages"),
                    private("Safari"),
                ],
            ),
        ],
    );
    let system = |i| locked(&format!("service{i}"), Lock::Administrator);
    let mut var = vec![
        gb("vm", 21.3),
        locked("protected", Lock::System),
        locked("CoreDuet", unsure),
        locked("biome", unsure),
    ];
    var.extend((0..12).map(system));
    let root = dir(
        "/",
        vec![
            dir(
                "Users",
                vec![sam, dir("Shared", vec![gb("Photo Archive", 156.0)])],
            ),
            dir(
                "Applications",
                vec![gb("Xcode", 82.0), gb("Video Editor", 60.0)],
            ),
            dir("Library", vec![gb("Audio", 78.0)]),
            dir("System", vec![gb("Volumes", 24.1)]),
            dir("private", vec![dir("var", var)]),
            locked("alex", Lock::Administrator),
        ],
    );
    let found = root.size;
    let hidden = 38_400_000_000;
    let mut tree = Tree::from_scan("/".into(), root);
    tree.set_hidden_space(Some(HiddenSpace {
        used: found + hidden,
        hidden,
        own_volumes: 16_900_000_000,
    }));
    let mut harness = harness(theme_kind);
    harness.run_steps(2);
    harness.state_mut().screen.places.full_disk_access = Some(access);
    harness.state_mut().screen.session.show(tree);
    harness.run_steps(3);
    harness
}

fn hidden_id(harness: &Harness<'_, App>) -> NodeId {
    let tree = harness.state().screen.session.tree().unwrap();
    tree.hidden_space().unwrap().0
}

#[test]
fn a_whole_disk_shows_its_hidden_space_and_explains_it() {
    for (theme_kind, name) in [(Theme::Dark, "ember"), (Theme::Light, "daylight")] {
        let mut harness = whole_disk(theme_kind, false);
        act(&mut harness, Action::HideAccessBanner);
        act(&mut harness, Action::SetMap(MapView::Treemap));
        let library = id_of(&harness, "Mail");
        act(&mut harness, Action::Select(library));
        let id = hidden_id(&harness);
        act(&mut harness, Action::Select(id));
        // Its row in the list and its details under it.
        assert_eq!(harness.query_all_by_label("Hidden space").count(), 2);
        assert!(
            harness.query_by_label("Add to Cleanup").is_none(),
            "there is nothing to clean"
        );
        screenshot(&mut harness, &format!("hidden-map-{name}"));
        act(&mut harness, Action::SetMap(MapView::Sunburst));
        screenshot(&mut harness, &format!("hidden-sunburst-{name}"));

        harness.get_by_label("See What’s in It").click();
        // A dialog takes a few frames to settle on its height.
        harness.run_steps(6);
        harness.get_by_label("macOS’s own volumes");
        screenshot(&mut harness, &format!("hidden-dialog-{name}"));
        harness.get_by_label("See the 19 Locked Folders").click();
        harness.run_steps(6);
        harness.get_by_label("19 locked folders");
    }
}

#[test]
fn the_hidden_space_never_goes_to_cleanup_or_the_trash() {
    let mut harness = whole_disk(Theme::Dark, false);
    let id = hidden_id(&harness);
    act(&mut harness, Action::ToggleCleanup(id));
    act(&mut harness, Action::AddToCleanup(vec![id]));
    assert!(harness.state().screen.collector.items().is_empty());

    act(&mut harness, Action::Select(id));
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Backspace);
    harness.run_steps(3);
    assert!(harness.state().screen.review.is_none());

    act(&mut harness, Action::AskToRemove(vec![id]));
    let trash = harness.get_by_label("Move to Trash");
    assert!(trash.accesskit_node().is_disabled());
    act(&mut harness, Action::Remove(vec![id], Removal::Delete));
    finish_removal(&mut harness);
    let error = harness.state().screen.error.clone().unwrap_or_default();
    assert!(error.contains("not a folder"), "{error}");
    hidden_id(&harness);
}

#[test]
fn locked_folders_are_listed_by_who_could_open_them() {
    for (theme_kind, name) in [(Theme::Dark, "ember"), (Theme::Light, "daylight")] {
        let mut harness = whole_disk(theme_kind, false);
        act(&mut harness, Action::ShowLocked);
        harness.run_steps(3);
        for group in [
            "Needs Full Disk Access",
            "May open with Full Disk Access",
            "Needs an administrator",
        ] {
            harness.get_by_label(group);
        }
        screenshot(&mut harness, &format!("locked-{name}"));
        // Below the fold: the list scrolls.
        harness.get_by_label("Show 10 More").scroll_to_me();
        harness.run_steps(6);
        screenshot(&mut harness, &format!("locked-scrolled-{name}"));
        harness.get_by_label("Show 10 More").click();
        harness.run_steps(3);
        assert!(harness.query_by_label("Show 10 More").is_none());
    }
}

/// The ground is painted around banners, never over the toolbar.
#[test]
fn a_banner_leaves_the_toolbar_in_sight() {
    let harness = whole_disk(Theme::Dark, false);
    harness.get_by_label("How to Allow Access");
    let shapes = &harness.output().shapes;
    let (at, place) = shapes
        .iter()
        .enumerate()
        .find_map(|(i, clipped)| match &clipped.shape {
            egui::Shape::Text(text) if text.galley.text().starts_with("Scan Folder") => {
                Some((i, text.visual_bounding_rect()))
            }
            _ => None,
        })
        .expect("the toolbar is drawn");
    let covered = shapes[at..].iter().any(|clipped| {
        matches!(&clipped.shape, egui::Shape::Rect(rect)
            if rect.fill.is_opaque() && rect.rect.contains_rect(place))
    });
    assert!(!covered, "something is painted over the toolbar");
}

/// With access on, the scan met only folders no setting opens: nothing asks for it.
#[test]
fn with_access_on_nothing_asks_for_it() {
    for (theme_kind, name) in [(Theme::Dark, "ember"), (Theme::Light, "daylight")] {
        let mut harness = whole_disk(theme_kind, true);
        assert!(harness.query_by_label("How to Allow Access").is_none());
        assert!(harness.query_by_label("Scan Again").is_none());
        act(&mut harness, Action::ShowLocked);
        harness.run_steps(3);
        harness.get_by_label("Full Disk Access is on.");
        harness.get_by_label("Locked by macOS");
        assert!(harness.query_by_label("How to Allow Access").is_none());
        screenshot(&mut harness, &format!("locked-access-on-{name}"));
    }
}

#[test]
fn the_access_banner_counts_only_what_access_opens() {
    let mut harness = whole_disk(Theme::Dark, false);
    // Of 19 locked folders, the 3 private ones.
    harness
        .get_by_label("3 private folders were skipped. Full Disk Access lets Dustpanda read them.");
    screenshot(&mut harness, "access-banner");

    // Turned on since the scan: the way to include them is to scan again.
    harness.state_mut().screen.places.full_disk_access = Some(true);
    harness.run_steps(3);
    assert!(harness.query_by_label("How to Allow Access").is_none());
    harness.get_by_label("Scan Again");
    screenshot(&mut harness, "access-banner-on");
    act(&mut harness, Action::ShowLocked);
    assert_eq!(harness.query_all_by_label("Scan Again").count(), 2);
    act(&mut harness, Action::CloseDialog);

    harness.get_by_label("Dismiss").click();
    harness.run_steps(3);
    assert!(harness.query_by_label("Scan Again").is_none());
}

fn temp_dir() -> tempfile::TempDir {
    testkit::temp_dir(env!("CARGO_PKG_NAME"))
}

#[test]
fn the_theme_map_and_recent_scans_survive_a_restart() {
    // Daylight, since Ember is what a fresh install has anyway.
    let (folder, mut harness) = scanned(Theme::Dark);
    act(
        &mut harness,
        Action::SetTheme(theme::ThemeId::Daylight.into()),
    );
    act(&mut harness, Action::SetMap(MapView::Treemap));
    let mut storage = MemoryStorage::default();
    eframe::App::save(harness.state_mut(), &mut storage);
    let saved = eframe::Storage::get_string(&storage, eframe::APP_KEY).unwrap();
    for field in ["theme_id", "map_view", "recent"] {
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
            App::new(cc)
        });
    assert_eq!(theme::active(&reopened.ctx), theme::ThemeId::Daylight);
    assert_eq!(reopened.state().screen.view.map, MapView::Treemap);
    assert_eq!(reopened.state().screen.recent[0].path, folder.path());
}

/// Where the folder panel puts a folder's row when the results are drawn on `surface`.
fn folder_row_left(surface: kit::frame::Surface) -> f32 {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1200.0, 780.0))
        .wgpu()
        .build_ui_state(
            move |ui, screen: &mut super::Screen| {
                theme::apply(ui.ctx(), theme::ThemeId::Daylight);
                screen.poll(ui.ctx());
                screen.body(ui, surface);
                screen.apply_queued(ui.ctx());
            },
            super::Screen::default(),
        );
    harness.run_steps(2);
    let folder = sample_folder();
    harness.state_mut().start_scan(folder.path().to_path_buf());
    let deadline = Instant::now() + Duration::from_secs(20);
    while !harness.state().has_results() {
        harness.step();
        assert!(Instant::now() < deadline, "scan did not finish");
        std::thread::sleep(Duration::from_millis(5));
    }
    harness.run_steps(3);
    if surface == kit::frame::Surface::Card {
        screenshot(&mut harness, "card");
    }
    harness
        .query_all_by_label_contains("Movies")
        .map(|node| node.rect().left())
        .min_by(f32::total_cmp)
        .expect("Movies is not shown")
}

#[test]
fn on_a_card_the_screen_drops_the_gaps_between_its_panels() {
    let panels = folder_row_left(kit::frame::Surface::Panels);
    let card = folder_row_left(kit::frame::Surface::Card);
    assert_eq!(panels - card, f32::from(kit::frame::PANEL_GAP));
}

/// Removing runs beside the window: nothing can be removed twice meanwhile, and once
/// done the toast counts what is gone.
#[test]
fn removal_runs_beside_the_window_and_then_says_what_was_freed() {
    let (folder, mut harness) = scanned(Theme::Light);
    let id = id_of(&harness, "setup.dmg");
    let ctx = harness.ctx.clone();
    harness
        .state_mut()
        .screen
        .apply(&ctx, Action::Remove(vec![id], Removal::Delete));
    if harness.state().screen.session.is_removing() {
        assert!(harness.state().screen.busy());
    }
    finish_removal(&mut harness);
    assert!(!folder.path().join("Downloads/setup.dmg").exists());
    harness.get_by_label_contains("Deleted 1 item");
    let toast = harness.state().screen.toast.as_ref();
    assert_eq!(toast.map(|t| t.kind), Some(ToastKind::Done));
}

/// The AI helper, pointed at a folder holding a fake `claude` that runs `script` (or none
/// at all), so no test talks to the real Claude Code.
fn with_helper(harness: &mut Harness<'_, App>, claude: Option<&str>) -> tempfile::TempDir {
    let dir = temp_dir();
    if let Some(script) = claude {
        ai::testing::fake_program(dir.path(), "claude", script);
    }
    let finder = finder_in(vec![dir.path().to_path_buf()]);
    harness.state_mut().helper = flows::Helper::default()
        .for_app(super::AI_HELPER.0, super::AI_HELPER.1)
        .with_finder(finder);
    harness.run_steps(2);
    dir
}

/// Steps until `label` shows (the check runs on another thread).
fn wait_for(harness: &mut Harness<'_, App>, label: &str) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while harness.query_by_label_contains(label).is_none() {
        harness.step();
        assert!(Instant::now() < deadline, "{label:?} never showed");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn the_ai_helper_is_off_until_turned_on_and_not_now_closes_it() {
    let (_folder, mut harness) = scanned(Theme::Light);
    let _claude = with_helper(&mut harness, None);
    assert!(harness.query_by_label("Ask about this scan").is_none());
    harness.get_by_label("AI Helper").click();
    harness.run_steps(2);
    harness.get_by_label("Ask about this scan");
    harness.get_by_label("Turn On AI Helper");
    screenshot(&mut harness, "helper-off");
    harness.get_by_label("Not Now").click();
    harness.run_steps(2);
    assert!(harness.query_by_label("Ask about this scan").is_none());
    assert!(!harness.state().helper.settings().turned_on);
}

#[test]
fn the_ai_helper_says_how_to_get_claude_code_when_it_is_missing() {
    let (_folder, mut harness) = scanned(Theme::Light);
    let _claude = with_helper(&mut harness, None);
    harness.get_by_label("AI Helper").click();
    harness.run_steps(2);
    harness.get_by_label("Turn On AI Helper").click();
    wait_for(&mut harness, "runs on Claude Code");
    harness.get_by_label("Check Again");
    harness.get_by_label("Get Claude Code");
    screenshot(&mut harness, "helper-missing");
}

#[test]
fn the_ai_helper_asks_to_sign_in_and_finds_claude_after_check_again() {
    let (_folder, mut harness) = scanned(Theme::Dark);
    let claude = with_helper(&mut harness, Some(r#"echo '{"loggedIn": false}'"#));
    harness.get_by_label("AI Helper").click();
    harness.run_steps(2);
    harness.get_by_label("Turn On AI Helper").click();
    wait_for(&mut harness, "Claude Code isn’t signed in");
    harness.get_by_label("Copy");
    screenshot(&mut harness, "helper-signed-out-dark");

    ai::testing::fake_program(claude.path(), "claude", r#"echo '{"loggedIn": true}'"#);
    harness.get_by_label("Check Again").click();
    wait_for(&mut harness, "what’s safe to clear");
}

#[test]
fn turning_the_ai_helper_on_is_remembered() {
    let (_folder, mut harness) = scanned(Theme::Light);
    let _claude = with_helper(&mut harness, None);
    harness.get_by_label("AI Helper").click();
    harness.run_steps(2);
    harness.get_by_label("Turn On AI Helper").click();
    harness.run_steps(2);
    let mut storage = MemoryStorage::default();
    eframe::App::save(harness.state_mut(), &mut storage);
    let saved = eframe::Storage::get_string(&storage, eframe::APP_KEY).unwrap();
    assert!(saved.contains("turned_on:true"), "{saved}");
}

/// A fake `claude` that is signed in and answers every question with `answer`, streamed
/// in two pieces as Claude Code does.
fn answering(answer: &str) -> String {
    let (first, rest) = answer.split_at(answer.len() / 2);
    let lines = [
        r#"{"type":"system","subtype":"init","tools":[],"mcp_servers":[]}"#.to_string(),
        format!(
            r#"{{"type":"stream_event","event":{{"type":"content_block_delta","delta":{{"type":"text_delta","text":"{first}"}}}}}}"#
        ),
        format!(
            r#"{{"type":"stream_event","event":{{"type":"content_block_delta","delta":{{"type":"text_delta","text":"{rest}"}}}}}}"#
        ),
        format!(
            r#"{{"type":"assistant","message":{{"content":[{{"type":"text","text":"{answer}"}}]}}}}"#
        ),
        format!(r#"{{"type":"result","subtype":"success","is_error":false,"result":"{answer}"}}"#),
    ];
    let echo: Vec<String> = lines.iter().map(|l| format!("echo '{l}'")).collect();
    format!(
        "case \"$1\" in auth) echo '{{\"loggedIn\": true}}'; exit 0;; esac\nwhile read line; do\n{}\ndone",
        echo.join("\n")
    )
}

/// Opens the helper, turns it on and waits for the chat.
fn open_chat(harness: &mut Harness<'_, App>) {
    harness.get_by_label("AI Helper").click();
    harness.run_steps(2);
    harness.get_by_label("Turn On AI Helper").click();
    wait_for(harness, "what’s safe to clear");
    // The question box's panel takes a frame to settle.
    harness.run_steps(2);
}

/// Steps until the answer being written is finished.
fn wait_for_answer(harness: &mut Harness<'_, App>) {
    let deadline = Instant::now() + Duration::from_secs(10);
    harness.run_steps(2);
    while harness.state().helper.is_waiting() {
        harness.step();
        assert!(Instant::now() < deadline, "the answer never finished");
        std::thread::sleep(Duration::from_millis(5));
    }
    harness.run_steps(3);
}

#[test]
fn the_ai_helper_streams_an_answer_and_starts_over() {
    let (_folder, mut harness) = scanned(Theme::Light);
    let _claude = with_helper(
        &mut harness,
        Some(&answering("`~/Movies` takes the most space.")),
    );
    open_chat(&mut harness);
    harness.get_by_label("Model: Claude, effort: Medium");
    harness.state_mut().helper.ask("What takes the most space?");
    wait_for_answer(&mut harness);
    harness.get_by_label("What takes the most space?");
    // The pieces and the whole text arrive both: it shows once.
    assert_eq!(
        harness
            .query_all_by_label("~/Movies takes the most space.")
            .count(),
        1
    );
    screenshot(&mut harness, "helper-chat");

    harness.get_by_label("New Chat").click();
    harness.run_steps(2);
    assert!(
        harness
            .query_by_label("What takes the most space?")
            .is_none()
    );
    harness.get_by_label_contains("what’s safe to clear");
    assert!(
        harness.query_by_label("New Chat").is_none(),
        "no chat to leave"
    );
}

/// A fake `claude` that answers "pointed-at" when the question names `path` and the
/// snapshot lists it among what was pointed at, "not-pointed-at" otherwise.
fn checking_reference(path: &std::path::Path) -> String {
    let path = path.display();
    format!(
        r#"case "$1" in auth) echo '{{"loggedIn": true}}'; exit 0;; esac
config=""
while [ $# -gt 0 ]; do
  case "$1" in --mcp-config) config="$2";; esac
  shift
done
snapshot="$(dirname "$config")/snapshot.json"
while read line; do
answer="not-pointed-at"
echo "$line" | grep -q "{path}" && sed 's/.*"referenced"//' "$snapshot" | grep -q "{path}" && answer="pointed-at"
echo "{{\"type\":\"assistant\",\"message\":{{\"content\":[{{\"type\":\"text\",\"text\":\"$answer\"}}]}}}}"
echo '{{"type":"result","subtype":"success","is_error":false,"result":""}}'
done"#
    )
}

fn scan_root(harness: &Harness<'_, App>) -> std::path::PathBuf {
    harness
        .state()
        .screen
        .session
        .tree()
        .map(|tree| tree.root_path.clone())
        .unwrap()
}

#[test]
fn right_clicking_an_item_asks_the_ai_helper_about_it() {
    let (_folder, mut harness) = scanned(Theme::Light);
    let downloads = scan_root(&harness).join("Downloads");
    let _claude = with_helper(&mut harness, Some(&checking_reference(&downloads)));
    open_chat(&mut harness);
    harness.get_by_label("AI Helper").click();
    harness.run_steps(2);
    assert!(!harness.state().helper.is_open());

    harness
        .get_all_by_label("Downloads")
        .next()
        .unwrap()
        .click_secondary();
    harness.run_steps(2);
    screenshot(&mut harness, "context-menu");
    harness.get_by_label("Ask AI Helper About This").click();
    harness.run_steps(3);
    assert!(harness.state().helper.is_open());
    harness.get_by_label("Remove Downloads from your question");
    screenshot(&mut harness, "helper-reference");

    // A reference alone can be sent.
    harness.get_by_label("Send").click();
    wait_for_answer(&mut harness);
    harness.get_by_label("pointed-at");
    screenshot(&mut harness, "helper-reference-sent");
    assert!(
        harness
            .query_by_label("Remove Downloads from your question")
            .is_none(),
        "the chip went with the question"
    );
}

/// Clicks the path `name` in an answer.
fn click_path(harness: &mut Harness<'_, App>, name: &str) {
    harness
        .get_by_role_and_label(egui::accesskit::Role::Link, name)
        .click();
    harness.run_steps(3);
}

/// A path in an answer opens in the map: a folder itself, a file selected in its folder.
/// Anything else in an answer is only text.
#[test]
fn a_path_in_an_answer_opens_in_the_map() {
    use egui::accesskit::Role;
    let (_folder, mut harness) = scanned(Theme::Light);
    let root = scan_root(&harness);
    let path = |name: &str| root.join(name).display().to_string();
    let (raw, zip) = (path("Movies/Raw"), path("Downloads/backup.zip"));
    let answer = format!(
        "Look in `{raw}`, then at `{zip}`. `{}` is gone, `Downloads` is only a name, and \
         `rm {zip}` a command.",
        path("nothing")
    );
    let _claude = with_helper(&mut harness, Some(&answering(&answer)));
    open_chat(&mut harness);
    harness.state_mut().helper.ask("Where?");
    wait_for_answer(&mut harness);
    screenshot(&mut harness, "helper-links");
    assert_eq!(harness.query_all_by_role(Role::Link).count(), 2);

    let zoom = |harness: &Harness<'_, App>| harness.state().screen.view.zoom;
    click_path(&mut harness, &raw);
    assert_eq!(zoom(&harness), id_of(&harness, "Raw"));
    click_path(&mut harness, &zip);
    assert_eq!(zoom(&harness), id_of(&harness, "Downloads"));
    let selected = harness.state().screen.view.selected;
    assert_eq!(selected, Some(id_of(&harness, "backup.zip")));
    screenshot(&mut harness, "helper-link-opened");
    // Back goes where the map was before.
    act(&mut harness, Action::Back);
    assert_eq!(zoom(&harness), id_of(&harness, "Raw"));
    assert!(harness.state().screen.collector.items().is_empty());
}

/// The folder open in the map is a chip on the question: seen, and gone with its ×.
#[test]
fn the_open_folder_is_a_chip_on_the_question() {
    const DOWNLOADS: &str = "Remove Downloads from your question";
    const MOVIES: &str = "Remove Movies from your question";
    let (_folder, mut harness) = scanned(Theme::Light);
    let path = scan_root(&harness).join("Downloads");
    let _claude = with_helper(&mut harness, Some(&checking_reference(&path)));
    open_chat(&mut harness);
    let shows = |harness: &Harness<'_, App>, chip: &str| harness.query_by_label(chip).is_some();
    let open = |harness: &mut Harness<'_, App>, name: &str| {
        let id = id_of(harness, name);
        act(harness, Action::ShowInMap(id));
    };
    let any = |harness: &Harness<'_, App>| {
        let chips = harness.query_all_by_label_contains(" from your question");
        chips.count()
    };
    assert_eq!(any(&harness), 0, "all of the scan shows");

    open(&mut harness, "Downloads");
    assert!(shows(&harness, DOWNLOADS));
    screenshot(&mut harness, "helper-open-folder");
    // It alone asks nothing: Enter in the empty box sends nothing.
    harness.get_by_label("Send").click();
    harness.run_steps(2);
    assert!(!harness.state().helper.has_chat());
    // It follows what is open.
    open(&mut harness, "Movies");
    assert!(shows(&harness, MOVIES) && !shows(&harness, DOWNLOADS));

    // Taken off, it stays off and isn't sent, until something else is open.
    open(&mut harness, "Downloads");
    harness.get_by_label(DOWNLOADS).click();
    harness.run_steps(3);
    assert_eq!(any(&harness), 0);
    harness.state_mut().helper.ask("Is it old?");
    wait_for_answer(&mut harness);
    harness.get_by_label("not-pointed-at");
    assert_eq!(any(&harness), 0);

    // Left on, it goes with the question, and shows there.
    open(&mut harness, "Movies");
    open(&mut harness, "Downloads");
    assert!(shows(&harness, DOWNLOADS));
    let input = egui::accesskit::Role::MultilineTextInput;
    harness.get_by_role(input).focus();
    harness.run_steps(2);
    harness.get_by_role(input).type_text("What is this?");
    harness.run_steps(2);
    harness.get_by_label("Send").click();
    wait_for_answer(&mut harness);
    harness.get_by_label("pointed-at");
    screenshot(&mut harness, "helper-open-folder-sent");
    assert_eq!(any(&harness), 0, "Claude was told");

    // A new chat knows nothing of it.
    harness.get_by_label("New Chat").click();
    harness.run_steps(3);
    assert!(shows(&harness, DOWNLOADS));

    act(&mut harness, Action::ShowInMap(Tree::ROOT));
    assert_eq!(any(&harness), 0);
}

/// Pointing at the open folder too gives one chip, and taking that off leaves none.
#[test]
fn the_open_folder_has_one_chip_when_pointed_at_too() {
    const DOWNLOADS: &str = "Remove Downloads from your question";
    let (_folder, mut harness) = scanned(Theme::Light);
    let path = scan_root(&harness).join("Downloads");
    let _claude = with_helper(&mut harness, Some(&answering("Fine.")));
    open_chat(&mut harness);
    let id = id_of(&harness, "Downloads");
    act(&mut harness, Action::ShowInMap(id));
    harness.state_mut().helper.point_at(path);
    harness.run_steps(3);
    assert_eq!(harness.query_all_by_label(DOWNLOADS).count(), 1);
    harness.get_by_label(DOWNLOADS).click();
    harness.run_steps(3);
    assert!(harness.query_by_label(DOWNLOADS).is_none());
}

#[test]
fn the_ai_helper_finds_items_of_the_scan_to_point_at() {
    let (_folder, mut harness) = scanned(Theme::Light);
    let _claude = with_helper(&mut harness, Some(&answering("Fine.")));
    open_chat(&mut harness);
    harness.get_by_label("Add a file or folder").click();
    harness.run_steps(2);
    harness.get_by_label("Choose a Folder…");
    harness.get_by_label("Choose a File…");
    harness.get_by_label("Search this scan").type_text("SETUP");
    // The search waits for typing to pause.
    let deadline = Instant::now() + Duration::from_secs(5);
    while harness
        .query_by_role_and_label(egui::accesskit::Role::MenuItem, "setup.dmg")
        .is_none()
    {
        harness.step();
        assert!(Instant::now() < deadline, "the search never found it");
        std::thread::sleep(Duration::from_millis(10));
    }
    // The picker grows to fit what it found.
    harness.run_steps(2);
    screenshot(&mut harness, "helper-picker");
    harness
        .get_by_role_and_label(egui::accesskit::Role::MenuItem, "setup.dmg")
        .click();
    harness.run_steps(3);
    harness
        .get_by_label("Remove setup.dmg from your question")
        .click();
    harness.run_steps(2);
    assert!(
        harness
            .query_by_label("Remove setup.dmg from your question")
            .is_none()
    );
}

#[test]
fn the_ai_helper_measures_what_is_pointed_at_outside_the_scan() {
    let (_folder, mut harness) = scanned(Theme::Light);
    let outside = temp_dir();
    std::fs::create_dir(outside.path().join("Archive")).unwrap();
    std::fs::write(outside.path().join("Archive/old.zip"), vec![1u8; 300_000]).unwrap();
    let archive = outside.path().join("Archive").canonicalize().unwrap();
    let _claude = with_helper(&mut harness, Some(&checking_reference(&archive)));
    open_chat(&mut harness);
    harness.state_mut().helper.point_at(archive.clone());
    wait_for(&mut harness, "Remove Archive from your question");
    let deadline = Instant::now() + Duration::from_secs(10);
    while harness.state().helper.is_measuring() {
        harness.step();
        assert!(Instant::now() < deadline, "never measured");
        std::thread::sleep(Duration::from_millis(5));
    }
    harness.run_steps(2);
    harness.get_by_label_contains("Not in this scan");
    harness.state_mut().helper.ask("What is this?");
    wait_for_answer(&mut harness);
    harness.get_by_label("pointed-at");
}

#[test]
fn the_ai_helper_says_when_claude_code_stops() {
    let (_folder, mut harness) = scanned(Theme::Light);
    let script = "case \"$1\" in auth) echo '{\"loggedIn\": true}'; exit 0;; esac\n\
                  read line; echo 'Usage limit reached' >&2; exit 1";
    let _claude = with_helper(&mut harness, Some(script));
    open_chat(&mut harness);
    harness.state_mut().helper.ask("Hello?");
    wait_for_answer(&mut harness);
    harness.get_by_label("Claude Code stopped: Usage limit reached");
}

#[test]
fn the_ai_helper_gets_the_scan_and_says_what_it_looked_at() {
    let (_folder, mut harness) = scanned(Theme::Light);
    // Answers whether it was given the tools and the snapshot holds the scan, after
    // "looking" with one of the tools.
    let script = r#"case "$1" in auth) echo '{"loggedIn": true}'; exit 0;; esac
config=""; allowed=""
while [ $# -gt 0 ]; do
  case "$1" in --mcp-config) config="$2";; --allowedTools) allowed="$2";; esac
  shift
done
snapshot="$(dirname "$config")/snapshot.json"
answer="no-scan"
grep -q Movies "$snapshot" && grep -q -- --dustpanda-mcp "$config" && echo "$allowed" | grep -q mcp__dustpanda__propose_cleanup && answer="has-the-scan"
while read line; do
echo '{"type":"assistant","message":{"content":[{"type":"tool_use","id":"t1","name":"mcp__dustpanda__biggest","input":{"under":"/x/Movies"}}]}}'
echo "{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"text\",\"text\":\"$answer\"}]}}"
echo '{"type":"result","subtype":"success","is_error":false,"result":""}'
done"#;
    let _claude = with_helper(&mut harness, Some(script));
    open_chat(&mut harness);
    harness.state_mut().helper.ask("What's big?");
    wait_for_answer(&mut harness);
    harness.get_by_label("Looked at the biggest items in Movies");
    harness.get_by_label("has-the-scan");
}

#[test]
fn the_ai_helpers_suggestions_are_outlined_and_go_to_cleanup_when_added() {
    let (folder, mut harness) = scanned(Theme::Light);
    let root = folder.path().canonicalize().unwrap();
    let root = harness
        .state()
        .screen
        .session
        .tree()
        .map(|tree| tree.root_path.clone())
        .unwrap_or(root);
    let movies = root.join("Movies");
    let notes = root.join("notes.txt");
    let call = format!(
        r#"{{"type":"assistant","message":{{"content":[{{"type":"tool_use","id":"t1","name":"mcp__dustpanda__propose_cleanup","input":{{"items":[{{"path":"{}","reason":"Old films","safety":"safe"}},{{"path":"{}","reason":"A note","safety":"check_first"}},{{"path":"/etc/hosts","reason":"not scanned"}}]}}}}]}}}}"#,
        movies.display(),
        notes.display()
    );
    let script = format!(
        "case \"$1\" in auth) echo '{{\"loggedIn\": true}}'; exit 0;; esac\nwhile read line; do\necho '{call}'\necho '{{\"type\":\"result\",\"subtype\":\"success\",\"is_error\":false,\"result\":\"\"}}'\ndone"
    );
    let _claude = with_helper(&mut harness, Some(&script));
    open_chat(&mut harness);
    harness.state_mut().helper.ask("What can I clear?");
    wait_for_answer(&mut harness);

    harness.get_by_label("Suggested to clear");
    harness.get_by_label("Old films");
    assert!(
        harness.query_by_label("hosts").is_none(),
        "only items in the scan"
    );
    let (movies_id, notes_id) = (id_of(&harness, "Movies"), id_of(&harness, "notes.txt"));
    let suggested = &harness.state().screen.suggested;
    assert!(suggested.contains(&movies_id) && suggested.contains(&notes_id));
    // Only what Claude calls safe starts ticked.
    harness.get_by_label_contains("Add 1 to Cleanup");
    harness.get_by_label("Check first");
    screenshot(&mut harness, "helper-suggestion");

    let notes = |harness: &Harness<'_, App>| {
        harness
            .get_by_role_and_label(egui::accesskit::Role::CheckBox, "notes.txt")
            .click();
    };
    notes(&harness);
    harness.run_steps(2);
    harness.get_by_label_contains("Add 2 to Cleanup");
    harness.get_by_label("Untick All").click();
    harness.run_steps(2);
    harness.get_by_label_contains("Add 0 to Cleanup");
    harness.get_by_label("Tick All").click();
    harness.run_steps(2);
    notes(&harness);
    harness.run_steps(2);
    harness.get_by_label_contains("Add 1 to Cleanup").click();
    harness.run_steps(3);
    harness.get_by_label("Added to Cleanup");
    assert_eq!(harness.state().screen.collector.items(), [movies_id]);
    assert!(harness.state().screen.suggested.is_empty());
}

/// A card for an amount of space: the safest first, and how far the ticked items get.
#[test]
fn a_space_goal_shows_how_far_the_ticked_items_get() {
    use egui::accesskit::Role;
    let (_folder, mut harness) = scanned(Theme::Light);
    let root = scan_root(&harness);
    let size = |name: &str| {
        let tree = harness.state().screen.session.tree().unwrap();
        tree.node(tree.find(&root.join(name)).unwrap()).size
    };
    let (zip, movies) = (size("Downloads/backup.zip"), size("Movies"));
    let goal = 2_000_000;
    assert!(zip < goal && movies > goal);
    let call = format!(
        r#"{{"type":"assistant","message":{{"content":[{{"type":"tool_use","id":"t1","name":"mcp__dustpanda__propose_cleanup","input":{{"goal_bytes":{goal},"items":[{{"path":"{}","reason":"Old films","safety":"check_first"}},{{"path":"{}","reason":"An old copy","safety":"safe"}}]}}}}]}}}}"#,
        root.join("Movies").display(),
        root.join("Downloads/backup.zip").display()
    );
    let script = ai::testing::answering_with(&[call]);
    let _claude = with_helper(&mut harness, Some(&script));
    open_chat(&mut harness);
    harness.state_mut().helper.ask("Free 2 MB");
    wait_for_answer(&mut harness);

    let bytes = kit::format::bytes;
    let to_go = format!(
        "Goal: 2 MB · {} ticked · {} to go",
        bytes(zip),
        bytes(goal - zip)
    );
    harness.get_by_label(&to_go);
    // Again by the button, in sight when the top of a long card isn't.
    let left = format!("{} to go", bytes(goal - zip));
    let button = harness.get_by_label_contains("Add 1 to Cleanup").rect();
    let gap = button.top() - harness.get_by_label(&left).rect().bottom();
    assert!((0.0..16.0).contains(&gap), "{gap}");
    harness.get_by_label_contains("until you empty it");
    let top = |harness: &Harness<'_, App>, name: &str| {
        let row = harness.get_by_role_and_label(Role::CheckBox, name);
        row.rect().top()
    };
    assert!(top(&harness, "backup.zip") < top(&harness, "Movies"));
    screenshot(&mut harness, "helper-goal");

    // It follows the ticks.
    let movies_row = |harness: &Harness<'_, App>| {
        let row = harness.get_by_role_and_label(Role::CheckBox, "Movies");
        row.click();
    };
    movies_row(&harness);
    harness.run_steps(2);
    let reached = format!("Goal: 2 MB · {} ticked · goal reached", bytes(zip + movies));
    harness.get_by_label(&reached);
    harness.get_by_label("Goal reached");
    movies_row(&harness);
    harness.run_steps(2);
    harness.get_by_label(&to_go);

    harness.get_by_label_contains("Add 1 to Cleanup").click();
    harness.run_steps(3);
    harness.get_by_label(&to_go.replace("ticked", "added"));
    assert!(
        harness.query_by_label(&left).is_none(),
        "no button, no line"
    );
    screenshot(&mut harness, "helper-goal-added");
}

/// A goal out of reach says so while there is something to tick; a card without a goal has
/// no word of one.
#[test]
fn a_goal_out_of_reach_says_so_and_no_goal_says_nothing() {
    let (_folder, mut harness) = scanned(Theme::Light);
    let zip = scan_root(&harness).join("Downloads/backup.zip");
    let plain = ai::testing::proposing(&[(&zip, "An old copy")]);
    let with_goal = plain.replacen("\"items\"", "\"goal_bytes\":9000000,\"items\"", 1);
    assert_ne!(plain, with_goal);
    for (call, goal) in [(plain, false), (with_goal, true)] {
        let script = ai::testing::answering_with(&[call]);
        let _claude = with_helper(&mut harness, Some(&script));
        open_chat(&mut harness);
        harness.state_mut().helper.ask("Free some space");
        wait_for_answer(&mut harness);
        harness.get_by_label_contains("Add 1 to Cleanup");
        for text in ["Goal: 9 MB", "less than your goal", "until you empty it"] {
            let shown = harness.query_by_label_contains(text).is_some();
            assert_eq!(shown, goal, "{text}");
        }
    }
    screenshot(&mut harness, "helper-goal-short");
    harness.get_by_label_contains("Add 1 to Cleanup").click();
    harness.run_steps(3);
    harness.get_by_label_contains("added · ");
    let short = harness.query_by_label_contains("less than your goal");
    assert!(short.is_none(), "nothing left to tick");
}

/// The first question brings what was found, so Claude needn't look first; the next ones
/// don't, until there is another scan.
#[test]
fn the_ai_helpers_first_question_about_a_scan_brings_what_was_found() {
    let (folder, mut harness) = scanned(Theme::Light);
    let script = r#"case "$1" in auth) echo '{"loggedIn": true}'; exit 0;; esac
while read line; do
n=$((n + 1)); answer="$n without"
case "$line" in *"What Dustpanda found"*biggest_that_can_be_cleared*Movies*) answer="$n with";; esac
echo "{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"text\",\"text\":\"$answer\"}]}}"
echo '{"type":"result","subtype":"success","is_error":false,"result":""}'
done"#;
    let _claude = with_helper(&mut harness, Some(script));
    open_chat(&mut harness);
    for answer in ["1 with", "2 without"] {
        harness.state_mut().helper.ask("What's big?");
        wait_for_answer(&mut harness);
        harness.get_by_label(answer);
    }
    let screen = &mut harness.state_mut().screen;
    screen.start_scan(folder.path().to_path_buf());
    harness.step();
    finish_scan(&mut harness);
    harness.run_steps(2);
    harness.state_mut().helper.ask("And now?");
    wait_for_answer(&mut harness);
    harness.get_by_label("3 with");
}

/// Claude hears what is in Cleanup with the next question, when that has changed.
#[test]
fn the_ai_helper_hears_what_is_in_cleanup() {
    let (_folder, mut harness) = scanned(Theme::Light);
    let script = r#"case "$1" in auth) echo '{"loggedIn": true}'; exit 0;; esac
while read line; do
n=$((n + 1)); answer="$n not told"
case "$line" in
*"In Cleanup now"*backup.zip*) answer="$n told";;
*"Cleanup is empty now"*) answer="$n empty";;
esac
echo "{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"text\",\"text\":\"$answer\"}]}}"
echo '{"type":"result","subtype":"success","is_error":false,"result":""}'
done"#;
    let _claude = with_helper(&mut harness, Some(script));
    open_chat(&mut harness);
    let ask = |harness: &mut Harness<'_, App>, answer: &str| {
        harness.run_steps(2);
        harness.state_mut().helper.ask("What else?");
        wait_for_answer(harness);
        harness.get_by_label(answer);
    };
    ask(&mut harness, "1 not told");
    let zip = id_of(&harness, "backup.zip");
    act(&mut harness, Action::AddToCleanup(vec![zip]));
    ask(&mut harness, "2 told");
    ask(&mut harness, "3 not told");
    act(&mut harness, Action::RemoveFromCleanup(zip));
    ask(&mut harness, "4 empty");
    ask(&mut harness, "5 not told");
}

/// A new question comes into view, also when the person had scrolled up.
#[test]
fn a_new_question_is_scrolled_to() {
    let (_folder, mut harness) = scanned(Theme::Light);
    let long = "A long line of the answer that goes on for a while. ".repeat(60);
    // The second answer takes a moment, so the question is on its own for a while.
    let answer = answering(&long).replace(
        "while read line; do",
        "while read line; do $wait; wait='sleep 1'",
    );
    assert!(answer.contains("sleep 1"));
    let _claude = with_helper(&mut harness, Some(&answer));
    open_chat(&mut harness);
    harness.state_mut().helper.ask("First?");
    wait_for_answer(&mut harness);
    harness.run_steps(3);
    let window = harness.ctx.content_rect();
    let seen = |harness: &Harness<'_, App>, text: &str| {
        window.contains_rect(harness.get_by_label(text).rect())
    };
    assert!(
        !seen(&harness, "First?"),
        "the end of the answer is in view"
    );
    harness.hover_at(egui::pos2(window.right() - 180.0, 300.0));
    harness.step();
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, 9000.0),
        source: egui::MouseWheelSource::Wheel,
        phase: egui::TouchPhase::Move,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run_steps(30);
    assert!(seen(&harness, "First?"), "scrolled up");

    harness.state_mut().helper.ask("Second?");
    harness.run_steps(2);
    assert!(harness.state().helper.is_waiting() && seen(&harness, "Second?"));
    // And its answer is followed as it comes.
    wait_for_answer(&mut harness);
    harness.run_steps(3);
    assert!(!seen(&harness, "Second?") && !seen(&harness, "First?"));
}

/// Stop takes Send's place while an answer is written, and keeps the chat.
#[test]
fn the_ai_helpers_answer_can_be_stopped() {
    let (_folder, mut harness) = scanned(Theme::Dark);
    let script = r#"case "$1" in auth) echo '{"loggedIn": true}'; exit 0;; esac
read line
echo '{"type":"system","subtype":"api_retry","attempt":1,"error_status":529}'
read stop
echo '{"type":"result","subtype":"error_during_execution","is_error":true}'
read end"#;
    let _claude = with_helper(&mut harness, Some(script));
    open_chat(&mut harness);
    assert!(harness.query_by_label("Stop").is_none());
    harness.state_mut().helper.ask("What's big?");
    wait_for(&mut harness, "Claude is busy. Trying again…");
    assert!(harness.query_by_label("Send").is_none());
    screenshot(&mut harness, "helper-busy");
    harness.get_by_label("Stop").click();
    wait_for_answer(&mut harness);
    harness.get_by_label("You stopped this answer.");
    harness.get_by_label("What's big?");
    harness.get_by_label("Send");
    screenshot(&mut harness, "helper-stopped");
}

/// What can't go to Cleanup never gets on a card. Scans /bin, which is small, and only
/// reads it.
#[cfg(target_os = "macos")]
#[test]
fn the_ai_helper_never_suggests_a_protected_item() {
    let mut harness = harness(Theme::Light);
    act(&mut harness, Action::Scan("/bin".into()));
    finish_scan(&mut harness);
    let call = ai::testing::proposing(&[("/bin/ls".as_ref(), "Rarely used")]);
    let script = ai::testing::answering_with(&[call]);
    let _claude = with_helper(&mut harness, Some(&script));
    open_chat(&mut harness);
    harness.state_mut().helper.ask("What can I clear?");
    wait_for_answer(&mut harness);
    assert!(harness.query_by_label("Suggested to clear").is_none());
    assert!(harness.state().screen.suggested.is_empty());
}

/// Two build folders with the same name are told apart by the folder they are in, in the
/// Cleanup bar, the review and the AI helper's suggestions.
#[test]
fn items_with_the_same_name_say_which_folder_they_are_in() {
    let (folder, mut harness) = scanned(Theme::Dark);
    let app = |name: &str| folder.path().join(name).join("node_modules");
    for (name, size) in [("weather", 80_000), ("notes", 60_000)] {
        std::fs::create_dir_all(app(name)).unwrap();
        std::fs::write(app(name).join("lib.js"), vec![1u8; size]).unwrap();
    }
    let screen = &mut harness.state_mut().screen;
    screen.start_scan(folder.path().to_path_buf());
    harness.step();
    finish_scan(&mut harness);
    let root = scan_root(&harness);
    let paths = ["weather", "notes"].map(|name| root.join(name).join("node_modules"));
    let call = ai::testing::proposing(&[
        (&paths[0], "`npm install` brings it back"),
        (&paths[1], "Not opened in a year"),
    ]);
    let script = ai::testing::answering_with(&[call]);
    let _claude = with_helper(&mut harness, Some(&script));
    open_chat(&mut harness);
    harness.state_mut().helper.ask("What can I clear?");
    wait_for_answer(&mut harness);
    harness.get_by_label("npm install brings it back");
    screenshot(&mut harness, "same-names-suggested");
    harness.get_by_label_contains("Add 2 to Cleanup").click();
    harness.run_steps(3);

    for name in ["weather/node_modules", "notes/node_modules"] {
        harness.get_by_label(&format!("Remove {name} from Cleanup"));
    }
    // The suggestion card names them too, so the review adds to what is there.
    let shown = |harness: &Harness<'_, App>| {
        ["weather/node_modules", "notes/node_modules"]
            .map(|name| harness.query_all_by_label(name).count())
    };
    let before = shown(&harness);
    harness.get_by_label("Review & Move to Trash…").click();
    harness.run_steps(3);
    let after = shown(&harness);
    assert!(after[0] > before[0] && after[1] > before[1], "{after:?}");
    screenshot(&mut harness, "same-names-review");
}

/// ⌘ and a click puts an item in Cleanup, and the same again takes it out, without
/// selecting it or opening it in the map.
#[test]
fn command_click_puts_an_item_in_cleanup_and_takes_it_out() {
    let (_folder, mut harness) = scanned(Theme::Light);
    let movies = id_of(&harness, "Movies");
    let zoom = harness.state().screen.view.zoom;
    for expected in [vec![movies], vec![]] {
        harness
            .get_by_role_and_label(egui::accesskit::Role::ListItem, "Movies")
            .click_modifiers(egui::Modifiers::COMMAND);
        harness.run_steps(3);
        assert_eq!(harness.state().screen.collector.items(), expected);
    }
    assert_eq!(harness.state().screen.view.selected, None);
    assert_eq!(harness.state().screen.view.zoom, zoom);

    // The scanned folder itself never goes to Cleanup.
    let root = harness
        .state()
        .screen
        .session
        .tree()
        .map(|tree| crate::ui::file_name(&tree.root_path))
        .unwrap();
    harness
        .get_by_role_and_label(egui::accesskit::Role::ListItem, &root)
        .click_modifiers(egui::Modifiers::COMMAND);
    harness.run_steps(3);
    assert!(harness.state().screen.collector.items().is_empty());
}

/// The same on the map: the item under the pointer.
#[test]
fn command_click_on_the_map_puts_the_tile_in_cleanup() {
    let (_folder, mut harness) = scanned(Theme::Light);
    harness.get_by_label("Map").click();
    harness.run_steps(3);
    let at = egui::pos2(620.0, 420.0);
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
        assert_eq!(harness.state().screen.collector.items().len(), expected);
    }
}

/// A fake `claude` that says what each model stands for, and picks Sonnet by default.
const LISTING_MODELS: &str = r#"case "$1" in auth) echo '{"loggedIn": true}'; exit 0;; esac
while read line; do
  case "$line" in
    *initialize*)
      echo '{"type":"control_response","response":{"subtype":"success","response":{"models":[{"value":"default","resolvedModel":"claude-sonnet-5-6"},{"value":"opus","resolvedModel":"claude-opus-5-6"},{"value":"fable","resolvedModel":"claude-fable-5-2"},{"value":"sonnet","resolvedModel":"claude-sonnet-5-6"},{"value":"haiku","resolvedModel":"claude-haiku-5-5"}]}}}';;
    *) echo '{"type":"result","subtype":"success","is_error":false,"result":""}';;
  esac
done"#;

#[test]
fn the_ai_helper_names_the_model_claude_code_picks_and_never_says_default() {
    use egui::accesskit::{Role, Toggled};
    let (_folder, mut harness) = scanned(Theme::Light);
    let _claude = with_helper(&mut harness, Some(LISTING_MODELS));
    open_chat(&mut harness);
    wait_for(&mut harness, "Model: Sonnet 5.6, effort: Medium");
    harness.get_by_label_contains("Model: ").click();
    harness.run_steps(3);
    screenshot(&mut harness, "helper-models-named");
    assert!(harness.query_by_label_contains("Default").is_none());
    let ticked = |name: &str| {
        let item = harness.get_by_role_and_label(Role::MenuItemRadio, name);
        item.accesskit_node().toggled() == Some(Toggled::True)
    };
    assert!(ticked("Sonnet 5.6"));
    assert!(!ticked("Haiku 5.5") && !ticked("Opus 5.6") && !ticked("Fable 5.2"));
}

/// A Claude Code that doesn't list its models: until it answers there is no version, and
/// still no "Default".
#[test]
fn the_ai_helper_says_claude_until_it_knows_the_model() {
    let (_folder, mut harness) = scanned(Theme::Light);
    let _claude = with_helper(&mut harness, Some(&answering("Hi.")));
    open_chat(&mut harness);
    harness.run_steps(5);
    harness.get_by_label("Model: Claude, effort: Medium");
}

/// A fake `claude` that names the model it was started with or last changed to in every
/// answer, and refuses Fable.
const CHANGING_MODEL: &str = r#"case "$1" in auth) echo '{"loggedIn": true}'; exit 0;; esac
model=claude-opus-5-6
while [ $# -gt 0 ]; do
  case "$1" in --model) model="claude-$2-5-6";; esac
  shift
done
while read line; do
  case "$line" in
    *fable*set_model*)
      echo '{"type":"control_response","response":{"subtype":"error","error":"not in your plan"}}';;
    *set_model*)
      model=$(echo "$line" | sed 's/.*"model":"\([a-z]*\)".*/claude-\1-5-6/')
      echo '{"type":"control_response","response":{"subtype":"success"}}';;
    *)
      echo "{\"type\":\"system\",\"subtype\":\"init\",\"model\":\"$model\"}"
      echo "{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"text\",\"text\":\"from $model\"}]}}"
      echo '{"type":"result","subtype":"success","is_error":false,"result":""}';;
  esac
done"#;

fn choose_model(harness: &mut Harness<'_, App>, name: &str) {
    harness.get_by_label_contains("Model: ").click();
    harness.run_steps(3);
    if name == "Sonnet" {
        screenshot(harness, "helper-models");
    }
    harness
        .get_by_role_and_label(egui::accesskit::Role::MenuItemRadio, name)
        .click();
    harness.run_steps(3);
}

#[test]
fn the_ai_helper_shows_its_model_and_changes_it_in_the_same_chat() {
    let (_folder, mut harness) = scanned(Theme::Light);
    let _claude = with_helper(&mut harness, Some(CHANGING_MODEL));
    open_chat(&mut harness);
    harness.state_mut().helper.ask("One");
    wait_for_answer(&mut harness);
    harness.get_by_label("from claude-opus-5-6");
    harness.get_by_label("Model: Opus 5.6, effort: Medium");

    choose_model(&mut harness, "Sonnet");
    harness.get_by_label("Model: Sonnet, effort: Medium");
    harness.state_mut().helper.ask("Two");
    wait_for_answer(&mut harness);
    harness.get_by_label("from claude-sonnet-5-6");
    harness.get_by_label("Model: Sonnet 5.6, effort: Medium");
    harness.get_by_label("from claude-opus-5-6");

    // One it can't use: it says so, and goes back to the one before.
    choose_model(&mut harness, "Fable");
    harness.state_mut().helper.ask("Three");
    wait_for_answer(&mut harness);
    harness.get_by_label("Claude Code can’t use Fable: not in your plan");
    harness.get_by_label("Model: Sonnet 5.6, effort: Medium");
    assert_eq!(
        harness.state().helper.settings().model,
        flows::helper::Model::Sonnet
    );

    // A new chat starts with the model chosen.
    harness.get_by_label("New Chat").click();
    harness.run_steps(2);
    harness.state_mut().helper.ask("Four");
    wait_for_answer(&mut harness);
    harness.get_by_label("from claude-sonnet-5-6");

    // Refused with the first question of a chat: back to the default, which answers.
    harness.get_by_label("New Chat").click();
    harness.run_steps(2);
    choose_model(&mut harness, "Fable");
    harness.state_mut().helper.ask("Five");
    wait_for_answer(&mut harness);
    harness.get_by_label("Claude Code can’t use Fable: not in your plan");
    harness.get_by_label("from claude-opus-5-6");
    assert_eq!(
        harness.state().helper.settings().model,
        flows::helper::Model::Default
    );
}

/// A fake `claude` that says the effort it was started with or last changed to in every
/// answer, and refuses the highest.
const CHANGING_EFFORT: &str = r#"case "$1" in auth) echo '{"loggedIn": true}'; exit 0;; esac
effort=none
while [ $# -gt 0 ]; do
  case "$1" in --effort) effort="$2";; esac
  shift
done
while read line; do
  case "$line" in
    *'"max"'*)
      echo '{"type":"control_response","response":{"subtype":"error","request_id":"effort","error":"not in your plan"}}';;
    *effortLevel*)
      effort=$(echo "$line" | sed 's/.*"effortLevel":"\([a-z]*\)".*/\1/')
      echo '{"type":"control_response","response":{"subtype":"success","request_id":"effort"}}';;
    *)
      echo "{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"text\",\"text\":\"effort $effort\"}]}}"
      echo '{"type":"result","subtype":"success","is_error":false,"result":""}';;
  esac
done"#;

fn choose_effort(harness: &mut Harness<'_, App>, name: &str) {
    harness.get_by_label_contains("Model: ").click();
    harness.run_steps(3);
    harness.get_by_label("Effort").click();
    harness.run_steps(3);
    if name == "Extra high" {
        screenshot(harness, "helper-effort");
    }
    harness
        .get_by_role_and_label(egui::accesskit::Role::MenuItemRadio, name)
        .click();
    harness.run_steps(3);
}

#[test]
fn the_ai_helpers_effort_changes_in_the_same_chat() {
    let (_folder, mut harness) = scanned(Theme::Dark);
    let _claude = with_helper(&mut harness, Some(CHANGING_EFFORT));
    open_chat(&mut harness);
    harness.state_mut().helper.ask("One");
    wait_for_answer(&mut harness);
    harness.get_by_label("effort medium");

    choose_effort(&mut harness, "Extra high");
    harness.get_by_label("Model: Claude, effort: Extra high");
    harness.state_mut().helper.ask("Two");
    wait_for_answer(&mut harness);
    harness.get_by_label("effort xhigh");
    harness.get_by_label("effort medium");

    // One it can't use: it says so, and goes back to the one before.
    choose_effort(&mut harness, "Max");
    harness.state_mut().helper.ask("Three");
    wait_for_answer(&mut harness);
    harness.get_by_label("Claude Code can’t use max effort: not in your plan");
    harness.get_by_label("Model: Claude, effort: Extra high");

    // A new chat starts with the effort chosen.
    harness.get_by_label("New Chat").click();
    harness.run_steps(2);
    harness.state_mut().helper.ask("Four");
    wait_for_answer(&mut harness);
    harness.get_by_label("effort xhigh");
}

/// What it looked at is one line, and a click on it shows each step.
#[test]
fn the_ai_helper_folds_what_it_looked_at_into_one_line() {
    let (_folder, mut harness) = scanned(Theme::Dark);
    let script = r#"case "$1" in auth) echo '{"loggedIn": true}'; exit 0;; esac
look() { echo "{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"tool_use\",\"id\":\"t1\",\"name\":\"mcp__dustpanda__$1\",\"input\":$2}]}}"; }
while read line; do
look overview '{}'
look biggest '{}'
look biggest '{"under":"/x/Movies"}'
look item '{"path":"/x/target"}'
echo '{"type":"assistant","message":{"content":[{"type":"text","text":"Movies is the biggest."}]}}'
look item '{"path":"/x/notes.txt"}'
echo '{"type":"assistant","message":{"content":[{"type":"text","text":"The notes are small."}]}}'
echo '{"type":"result","subtype":"success","is_error":false,"result":""}'
done"#;
    let _claude = with_helper(&mut harness, Some(script));
    open_chat(&mut harness);
    harness
        .state_mut()
        .helper
        .ask("Can you tell me the best files to remove from this folder?");
    wait_for_answer(&mut harness);
    harness.get_by_label("Looked at 4 things");
    assert!(harness.query_by_label("Looked at target").is_none());
    // One step alone has nothing to fold.
    harness.get_by_label("Looked at notes.txt");
    screenshot(&mut harness, "helper-steps");

    harness.get_by_label("Looked at 4 things").click();
    harness.run_steps(2);
    for step in [
        "Looked at the scan",
        "Looked at the biggest items",
        "Looked at the biggest items in Movies",
        "Looked at target",
    ] {
        harness.get_by_label(step);
    }
    screenshot(&mut harness, "helper-steps-open");

    harness.get_by_label("Looked at 4 things").click();
    harness.run_steps(2);
    assert!(harness.query_by_label("Looked at target").is_none());
}

/// What the review would refuse to remove doesn't get into Cleanup in the first place.
/// Scans /bin, which is small, and only reads it.
#[cfg(target_os = "macos")]
#[test]
fn a_protected_item_is_refused_with_its_reason() {
    let mut harness = harness(Theme::Light);
    act(&mut harness, Action::Scan("/bin".into()));
    finish_scan(&mut harness);
    let ls = id_of(&harness, "ls");
    for action in [Action::ToggleCleanup(ls), Action::AddToCleanup(vec![ls])] {
        act(&mut harness, action);
        assert!(harness.state().screen.collector.items().is_empty());
        harness.get_by_label("ls can’t go to Cleanup. This is part of the operating system.");
    }
}

#[test]
fn the_ai_helper_is_resized_by_its_edge_and_stays_that_wide() {
    let (_folder, mut harness) = scanned(Theme::Light);
    let _claude = with_helper(&mut harness, Some(&answering("Hello.")));
    open_chat(&mut harness);
    let gap = f32::from(kit::frame::PANEL_GAP);
    let edge = |width: f32| egui::pos2(1200.0 - gap - width, 300.0);
    let drag = |harness: &mut Harness<'_, App>, from: egui::Pos2, to: egui::Pos2| {
        harness.hover_at(from);
        harness.run_steps(2);
        assert_eq!(
            harness.output().platform_output.cursor_icon,
            egui::CursorIcon::ResizeHorizontal
        );
        harness.drag_at(from);
        harness.run_steps(2);
        harness.hover_at(to);
        harness.run_steps(2);
        harness.drop_at(to);
        harness.run_steps(3);
    };
    // Grabbed a little off the line: it doesn't jump to the pointer.
    drag(&mut harness, edge(363.0), edge(483.0));
    let width = harness.state().helper.settings().width;
    assert_eq!(width, 480.0);
    screenshot(&mut harness, "helper-wide");
    // It stops where its header would no longer fit.
    drag(&mut harness, edge(width), edge(100.0));
    assert_eq!(harness.state().helper.settings().width, 320.0);
    screenshot(&mut harness, "helper-narrow");
}

/// Toasts float 24 from the window's edge and the Cleanup bar, and beside the AI helper
/// rather than over it.
#[test]
fn toasts_keep_their_distance_and_stay_off_the_ai_helper() {
    let (_folder, mut harness) = scanned(Theme::Light);
    let _claude = with_helper(&mut harness, Some(&answering("Hello.")));
    let movies = id_of(&harness, "Movies");
    act(&mut harness, Action::CopyPath(movies));
    // The words are 16 inside the toast.
    let words = harness.get_by_label("Path copied").rect();
    assert!(
        (words.right() - (1200.0 - 24.0 - 16.0)).abs() <= 1.0,
        "{words}"
    );
    let bar = 780.0 - kit::frame::CLEANUP_BAR_HEIGHT;
    assert!(
        (words.bottom() - (bar - 24.0 - 9.0)).abs() <= 1.0,
        "{words}"
    );
    open_chat(&mut harness);
    act(&mut harness, Action::CopyPath(movies));
    let words = harness.get_by_label("Path copied").rect();
    let helper = 1200.0 - f32::from(kit::frame::PANEL_GAP) - 360.0;
    assert!(
        (words.right() - (helper - 24.0 - 16.0)).abs() <= 1.0,
        "{words}"
    );
    screenshot(&mut harness, "helper-toast");
}

/// Asking for a scan while one runs says so at the bottom right: with no Cleanup bar on
/// screen, 24 from the window's own edge.
#[test]
fn toasts_sit_at_the_window_s_bottom_when_there_is_no_cleanup_bar() {
    let folder = sample_folder();
    let mut harness = harness(Theme::Light);
    harness.run_steps(2);
    let screen = &mut harness.state_mut().screen;
    screen.start_scan(folder.path().to_path_buf());
    screen.start_scan(folder.path().to_path_buf());
    let toast = screen.toast.take();
    let refusal = toast
        .clone()
        .expect("a second scan is refused with a toast");
    let message = refusal.message;
    // Nothing was done, so it does not look like a success.
    assert_eq!(refusal.kind, ToastKind::Note);
    // Shown on the welcome screen, which has no bar either and does not end by itself.
    screen.session.cancel();
    while harness.state().screen.session.is_scanning() {
        harness.step();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(!harness.state().screen.has_results());
    harness.state_mut().screen.toast = toast;
    harness.run_steps(3);
    let words = harness.get_by_label(&message).rect();
    assert!(
        (words.right() - (1200.0 - 24.0 - 16.0)).abs() <= 1.0,
        "{words}"
    );
    assert!(
        (words.bottom() - (780.0 - 24.0 - 9.0)).abs() <= 1.0,
        "{words}"
    );
    screenshot(&mut harness, "toast-no-bar");
}

/// A longer message in place of a shorter one is in its place from its first frame, not
/// where the shorter one's width would put it.
#[test]
fn a_toast_whose_words_change_stays_in_the_corner() {
    let (_folder, mut harness) = scanned(Theme::Light);
    let movies = id_of(&harness, "Movies");
    act(&mut harness, Action::CopyPath(movies));
    harness.state_mut().screen.toast = Some(flows::Toast::note("A scan is already running."));
    harness.step();
    let words = harness.get_by_label("A scan is already running.").rect();
    assert!(
        (words.right() - (1200.0 - 24.0 - 16.0)).abs() <= 1.0,
        "{words}"
    );
}

#[test]
fn what_the_bar_has_no_room_for_is_listed_by_its_more_button() {
    let (_folder, mut harness) = scanned(Theme::Light);
    harness.set_size(egui::vec2(960.0, 700.0));
    for name in ["backup.zip", "Xcode.xip", "target", "Raw"] {
        let id = id_of(&harness, name);
        act(&mut harness, Action::ToggleCleanup(id));
    }
    assert!(harness.query_by_label("Select Raw").is_none());
    harness.get_by_label("Show +2 more").click();
    harness.run_steps(3);
    screenshot(&mut harness, "bar-more");
    harness.get_by_label("Raw").click();
    harness.run_steps(3);
    assert_eq!(
        harness.state().screen.view.selected,
        Some(id_of(&harness, "Raw"))
    );
}

/// Presses a key on its own.
fn press(harness: &mut Harness<'_, App>, key: egui::Key) {
    harness.key_press(key);
    harness.run_steps(4);
}

#[test]
fn the_folder_list_works_from_the_keyboard() {
    use egui::Key;
    let (_folder, mut harness) = scanned(Theme::Light);
    let selected = |harness: &Harness<'_, App>| {
        let screen = &harness.state().screen;
        let tree = screen.session.tree().unwrap();
        screen.view.selected.map(|id| match id {
            Tree::ROOT => "/".to_string(),
            id => tree.name(id),
        })
    };
    // The scanned folder, then what is in it, largest first, without a click before.
    press(&mut harness, Key::ArrowDown);
    assert_eq!(selected(&harness).as_deref(), Some("/"));
    press(&mut harness, Key::ArrowDown);
    assert_eq!(selected(&harness).as_deref(), Some("Movies"));
    // Right opens it, then goes into it; Left goes back out, then closes it.
    press(&mut harness, Key::ArrowRight);
    press(&mut harness, Key::ArrowRight);
    let inside = selected(&harness).unwrap();
    assert_ne!(inside, "Movies");
    press(&mut harness, Key::ArrowLeft);
    assert_eq!(selected(&harness).as_deref(), Some("Movies"));
    press(&mut harness, Key::ArrowLeft);
    press(&mut harness, Key::ArrowDown);
    assert_ne!(selected(&harness).unwrap(), inside, "Movies is still open");
    press(&mut harness, Key::ArrowUp);
    // Space puts it in Cleanup, Return shows it in the map.
    let movies = id_of(&harness, "Movies");
    press(&mut harness, Key::Space);
    assert_eq!(harness.state().screen.collector.items(), &[movies]);
    press(&mut harness, Key::Space);
    assert!(harness.state().screen.collector.items().is_empty());
    press(&mut harness, Key::Enter);
    assert_eq!(harness.state().screen.view.zoom, movies);
    // And back and forward have their Mac keys.
    harness.key_press_modifiers(egui::Modifiers::COMMAND, Key::OpenBracket);
    harness.run_steps(3);
    assert_eq!(harness.state().screen.view.zoom, Tree::ROOT);
    harness.key_press_modifiers(egui::Modifiers::COMMAND, Key::CloseBracket);
    harness.run_steps(3);
    assert_eq!(harness.state().screen.view.zoom, movies);
}

#[test]
fn a_dialog_keeps_the_keys_to_itself() {
    use egui::Key;
    let (_folder, mut harness) = scanned(Theme::Dark);
    act(&mut harness, Action::ShowSettings);
    press(&mut harness, Key::ArrowDown);
    assert_eq!(harness.state().screen.view.selected, None);
    harness.key_press_modifiers(egui::Modifiers::COMMAND, Key::R);
    harness.run_steps(2);
    assert!(!harness.state().screen.session.is_scanning());
}

#[test]
fn the_control_the_keyboard_is_on_has_a_ring() {
    for theme_kind in [Theme::Light, Theme::Dark] {
        let mut harness = harness(theme_kind);
        harness.run_steps(3);
        let before = harness.render().unwrap();
        harness.get_by_label("Another folder…").focus();
        harness.run_steps(3);
        let after = harness.render().unwrap();
        let changed = before
            .pixels()
            .zip(after.pixels())
            .filter(|(a, b)| a != b)
            .count();
        assert!(changed > 500, "{theme_kind:?}: {changed} pixels changed");
        screenshot(&mut harness, &format!("focus-{theme_kind:?}"));
    }
}

#[test]
fn match_system_follows_the_mac_and_is_remembered() {
    let mut harness = harness(Theme::Light);
    act(&mut harness, Action::ShowSettings);
    screenshot(&mut harness, "settings-themes");
    harness.get_by_label("Match System").click();
    harness.run_steps(3);
    let showing = |harness: &mut Harness<'_, App>, system: Theme| {
        harness.input_mut().system_theme = Some(system);
        harness.run_steps(3);
        theme::active(&harness.ctx)
    };
    assert_eq!(showing(&mut harness, Theme::Dark), theme::ThemeId::Ember);
    assert_eq!(
        showing(&mut harness, Theme::Light),
        theme::ThemeId::Daylight
    );
    assert_eq!(theme::choice(&harness.ctx), theme::ThemeChoice::System);
}
