//! Tests that run the hub headless (egui_kittest).
//!
//! Set `HUB_SCREENSHOTS=<folder>` to also save a picture of each screen there.

use super::{App, Section};
use eframe::egui::{self, Theme};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use flows::update::State;
use flows::{Event, Screen};
use kit::theme;
use std::fs;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use sweep::scan::NodeId;
use testkit::MemoryStorage;

fn harness(theme_kind: Theme) -> Harness<'static, App> {
    harness_sized(theme_kind, egui::vec2(1300.0, 800.0))
}

fn harness_sized(theme_kind: Theme, size: egui::Vec2) -> Harness<'static, App> {
    Harness::builder()
        .with_size(size)
        .with_theme(theme_kind)
        .wgpu()
        .build_eframe(move |cc| {
            theme::install(&cc.egui_ctx);
            super::introduce(&cc.egui_ctx);
            let id = match theme_kind {
                Theme::Light => theme::ThemeId::Daylight,
                Theme::Dark => theme::ThemeId::Ember,
            };
            theme::apply(&cc.egui_ctx, id);
            // Dustpanda Apps' screen has no places here, so it never reads this computer's apps.
            // Nor does it look for this computer's own Claude Code.
            let nowhere = flows::helper::Finder::only(Vec::new());
            let mut app = App::default();
            app.helper = flows::Helper::default().with_finder(nowhere);
            app
        })
}

/// Saves a picture of the window when screenshots were asked for (`HUB_SCREENSHOTS`).
fn screenshot(harness: &mut Harness<'_, App>, name: &str) {
    testkit::screenshot(harness, "HUB_SCREENSHOTS", name);
}

fn temp_dir() -> tempfile::TempDir {
    testkit::temp_dir(env!("CARGO_PKG_NAME"))
}

fn write(root: &Path, files: &[(&str, usize)]) {
    for (path, size) in files {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, vec![0u8; *size]).unwrap();
    }
}

/// Dustpanda Dev's tools, made up: none of them has anything.
fn no_tools(_: &Path, _: &AtomicBool) -> Vec<devsweep::tools::ToolItem> {
    Vec::new()
}

/// Steps the hub until `done` says so (or fails after a while).
fn wait(harness: &mut Harness<'_, App>, what: &str, done: impl Fn(&App) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !done(harness.state()) {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        harness.step();
        std::thread::sleep(Duration::from_millis(10));
    }
    harness.run_steps(3);
}

/// The id of the item called `name` in a section's scan.
fn id_in(harness: &Harness<'_, App>, section: Section, name: &str) -> NodeId {
    let app = harness.state();
    let screen: &dyn Screen = match section {
        Section::Disk => &app.disk,
        Section::Dev => &app.dev,
        Section::Apps => &app.apps,
    };
    let mut found = None;
    screen.picks(&harness.ctx, &mut |picks| {
        let tree = picks.expect("the section has results").tree;
        found =
            (0..tree.nodes.len() as NodeId).find(|&id| tree.contains(id) && tree.name(id) == name);
    });
    found.unwrap_or_else(|| panic!("no {name} in {section:?}"))
}

/// Selects `name` in a section (as the basket's chips do) and adds it to Cleanup with the
/// section's own button.
fn pick(harness: &mut Harness<'_, App>, section: Section, name: &str) {
    harness.get_by_label(section.label()).click();
    harness.run_steps(2);
    let id = id_in(harness, section, name);
    let ctx = harness.ctx.clone();
    let screen = harness.state_mut().screen(section);
    screen.handle(Event::Select(id));
    // Carried out as a window does at the end of its frame.
    screen.apply_queued(&ctx);
    harness.run_steps(2);
    harness.get_by_label("Add to Cleanup").click();
    harness.run_steps(3);
}

/// The window with `files` scanned in Explore Disk.
fn disk_scanned(files: &Path) -> Harness<'static, App> {
    let mut harness = harness(Theme::Light);
    harness.state_mut().disk.start_scan(files.to_path_buf());
    wait(&mut harness, "the scan", |app| app.disk.has_results());
    harness
}

/// The window with `files` scanned in Explore Disk and `code` in Dev Cleanup (whose
/// tools are looked for in `home`, finding none).
fn both_scanned(files: &Path, code: &Path, home: &Path) -> Harness<'static, App> {
    let mut harness = harness(Theme::Light);
    let app = harness.state_mut();
    app.disk.start_scan(files.to_path_buf());
    app.dev.look_for_tools_in(home.to_path_buf(), no_tools);
    app.dev.start_scan(code.to_path_buf());
    wait(&mut harness, "both scans", |app| {
        app.disk.has_results() && app.dev.has_results()
    });
    harness
}

/// A folder with one project, atlas, and its big node_modules.
fn atlas_project() -> tempfile::TempDir {
    let code = temp_dir();
    write(
        code.path(),
        &[
            ("atlas/package.json", 100),
            ("atlas/node_modules/react.js", 900_000),
        ],
    );
    code
}

#[test]
fn the_rail_switches_between_the_three_sections() {
    for (theme_kind, name) in [(Theme::Light, "daylight"), (Theme::Dark, "ember")] {
        let mut harness = harness(theme_kind);
        harness.run_steps(3);
        assert_eq!(harness.state().section, Section::Disk);
        harness.get_by_label("Another folder…");
        screenshot(&mut harness, &format!("disk-{name}"));

        harness.get_by_label("Dev Cleanup").click();
        harness.run_steps(3);
        assert_eq!(harness.state().section, Section::Dev);
        harness.get_by_label(
            "Finds what your tools can make or download again. You choose what goes.",
        );
        screenshot(&mut harness, &format!("dev-{name}"));

        harness.get_by_label("Uninstall Apps").click();
        harness.run_steps(3);
        assert_eq!(harness.state().section, Section::Apps);
        screenshot(&mut harness, &format!("apps-{name}"));
    }
}

#[test]
fn picks_from_two_sections_wait_in_one_basket_and_are_removed_together() {
    let files = temp_dir();
    write(
        files.path(),
        &[("Downloads/backup.zip", 380_000), ("notes.txt", 9_000)],
    );
    let code = atlas_project();
    let home = temp_dir();

    let mut harness = both_scanned(files.path(), code.path(), home.path());

    pick(&mut harness, Section::Disk, "backup.zip");
    pick(&mut harness, Section::Dev, "node_modules");
    harness.get_by_label("2 items");
    screenshot(&mut harness, "basket");

    // A chip from another section goes there.
    harness.get_by_label("Select backup.zip").click();
    harness.run_steps(3);
    assert_eq!(harness.state().section, Section::Disk);
    harness.get_by_label("Remove from Cleanup");

    harness.get_by_label("Review & Move to Trash…").click();
    harness.run_steps(3);
    harness.get_by_label("Clean up 2 items?");
    // While the review is open, the section's own shortcuts wait (⌘, opens its Settings).
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Comma);
    harness.run_steps(2);
    assert!(
        harness.query_by_label("Settings").is_none(),
        "⌘, reached the section"
    );
    // Each section's items sit under its name (the rail has the name too).
    assert_eq!(harness.get_all_by_label("Explore Disk").count(), 2);
    assert_eq!(harness.get_all_by_label("Dev Cleanup").count(), 2);
    screenshot(&mut harness, "basket-review");

    // Deleting, not the Trash, so the test leaves nothing in this computer's Trash.
    harness.get_by_label("Delete Permanently…").click();
    harness.run_steps(3);
    harness.get_by_label("Delete Permanently").click();
    harness.run_steps(3);
    wait(&mut harness, "the removal", |app| app.review.is_none());

    assert!(!files.path().join("Downloads/backup.zip").exists());
    assert!(!code.path().join("atlas/node_modules").exists());
    assert!(
        files.path().join("notes.txt").exists(),
        "only what was picked goes"
    );
    assert!(
        code.path().join("atlas/package.json").exists(),
        "only what was picked goes"
    );
    harness.run_steps(5);
    assert!(
        harness.query_by_label("2 items").is_none(),
        "the basket is empty again"
    );
}

#[test]
fn a_restart_keeps_each_screens_settings_and_opens_on_explore_disk() {
    // Daylight, since Ember is what a fresh install has anyway.
    let mut harness = harness(Theme::Dark);
    harness.state_mut().disk = disksweep::ui::Screen::new(disksweep::ui::ScreenSettings {
        map: disksweep::ui::MapView::Treemap,
        recent: Vec::new(),
    });
    harness.state_mut().dev = devsweep::ui::Screen::new(devsweep::ui::ScreenSettings {
        sort: devsweep::ui::SortBy::Size,
        recent: Vec::new(),
    });
    harness.run_steps(2);
    harness.get_by_label("Dev Cleanup").click();
    harness.run_steps(2);
    theme::apply(&harness.ctx, theme::ThemeId::Daylight);
    harness.run_steps(2);
    let mut storage = MemoryStorage::default();
    eframe::App::save(harness.state_mut(), &mut storage);
    // Settings from when the section was saved, too, still load.
    let saved = eframe::Storage::get_string(&storage, eframe::APP_KEY).unwrap();
    let older = saved.replacen('(', "(section:Dev,", 1);
    eframe::Storage::set_string(&mut storage, eframe::APP_KEY, older);

    let storage: &'static MemoryStorage = Box::leak(Box::new(storage));
    let reopened = Harness::builder()
        .with_size(egui::vec2(1300.0, 800.0))
        .build_eframe(move |cc| {
            theme::install(&cc.egui_ctx);
            cc.storage = Some(storage);
            // No frame runs, so Dustpanda Apps never starts looking through this computer's apps.
            App::new(cc)
        });
    assert_eq!(reopened.state().section, Section::Disk);
    assert!(reopened.state().disk.settings().map == disksweep::ui::MapView::Treemap);
    assert!(reopened.state().dev.settings().sort == devsweep::ui::SortBy::Size);
    assert_eq!(theme::active(&reopened.ctx), theme::ThemeId::Daylight);
}

#[test]
fn taking_a_chip_out_of_the_basket_leaves_the_other_sections_picks() {
    let files = temp_dir();
    write(files.path(), &[("backup.zip", 380_000)]);
    let code = atlas_project();
    let home = temp_dir();

    let mut harness = both_scanned(files.path(), code.path(), home.path());
    pick(&mut harness, Section::Disk, "backup.zip");
    pick(&mut harness, Section::Dev, "node_modules");

    harness
        .get_by_label("Remove backup.zip from Cleanup")
        .click();
    harness.run_steps(3);
    harness.get_by_label("1 item");
    harness.get_by_label("Select atlas/node_modules");
    assert!(harness.query_by_label("Select backup.zip").is_none());
}

#[test]
fn a_review_ends_when_a_section_scans_again_and_nothing_is_removed() {
    let files = temp_dir();
    write(
        files.path(),
        &[("backup.zip", 380_000), ("notes.txt", 9_000)],
    );

    let mut harness = disk_scanned(files.path());
    pick(&mut harness, Section::Disk, "backup.zip");
    harness.get_by_label("Review & Move to Trash…").click();
    harness.run_steps(3);
    assert!(harness.state().review.is_some());

    // A new scan, as from another window or a rescan: the review's ids no longer hold.
    harness
        .state_mut()
        .disk
        .start_scan(files.path().to_path_buf());
    harness.run_steps(2);
    assert!(
        harness.state().review.is_none(),
        "the review outlived its scan"
    );
    wait(&mut harness, "the new scan", |app| app.disk.has_results());
    assert!(harness.state().review.is_none());
    assert!(files.path().join("backup.zip").exists());
}

#[test]
fn the_basket_waits_while_a_section_is_busy() {
    let files = temp_dir();
    write(files.path(), &[("backup.zip", 380_000)]);
    let mut harness = disk_scanned(files.path());
    pick(&mut harness, Section::Disk, "backup.zip");
    assert!(
        !harness
            .get_by_label("Review & Move to Trash…")
            .accesskit_node()
            .is_disabled()
    );

    // Dev Cleanup starts a scan of a big enough folder to still be going next frame.
    let code = temp_dir();
    let home = temp_dir();
    harness
        .state_mut()
        .dev
        .look_for_tools_in(home.path().to_path_buf(), slow_tools);
    harness
        .state_mut()
        .dev
        .start_scan(code.path().to_path_buf());
    harness.run_steps(2);
    assert!(harness.state().dev.busy());
    assert!(
        harness
            .get_by_label("Review & Move to Trash…")
            .accesskit_node()
            .is_disabled()
    );
}

/// Dustpanda Dev's tools, made up and slow: the scan stays busy for a while.
/// Asking for a scan while one runs is refused with a toast in the corner, whether or not
/// another section's results keep the Cleanup bar on screen.
#[test]
fn a_refused_scan_says_so_in_the_corner_with_and_without_the_basket() {
    let code = atlas_project();
    let home = temp_dir();
    let files = temp_dir();
    write(files.path(), &[("notes.txt", 9_000)]);
    for bar in [0.0, kit::frame::CLEANUP_BAR_HEIGHT] {
        let mut harness = if bar > 0.0 {
            disk_scanned(files.path())
        } else {
            harness(Theme::Dark)
        };
        let app = harness.state_mut();
        app.section = Section::Dev;
        app.dev
            .look_for_tools_in(home.path().to_path_buf(), slow_tools);
        app.dev.start_scan(code.path().to_path_buf());
        app.dev.start_scan(code.path().to_path_buf());
        harness.run_steps(3);
        assert!(harness.state().dev.busy());
        let window = harness.ctx.content_rect();
        let words = harness.get_by_label("A scan is already running.").rect();
        assert!(
            (words.right() - (window.right() - 24.0 - 16.0)).abs() <= 1.0,
            "{words}"
        );
        assert!(
            (words.bottom() - (window.bottom() - bar - 24.0 - 9.0)).abs() <= 1.0,
            "{words}"
        );
        let name = if bar > 0.0 {
            "toast-bar"
        } else {
            "toast-scanning"
        };
        screenshot(&mut harness, name);
    }
}

fn slow_tools(_: &Path, _: &AtomicBool) -> Vec<devsweep::tools::ToolItem> {
    std::thread::sleep(Duration::from_secs(2));
    Vec::new()
}

#[test]
fn a_review_ends_when_its_items_leave_their_sections_basket() {
    let files = temp_dir();
    write(
        files.path(),
        &[("backup.zip", 380_000), ("notes.txt", 9_000)],
    );
    let mut harness = disk_scanned(files.path());
    pick(&mut harness, Section::Disk, "backup.zip");
    pick(&mut harness, Section::Disk, "notes.txt");
    harness.get_by_label("Review & Move to Trash…").click();
    harness.run_steps(3);
    assert!(harness.state().review.is_some());

    // The section takes one out on its own (no scan, so nothing is busy).
    let id = id_in(&harness, Section::Disk, "notes.txt");
    let ctx = harness.ctx.clone();
    let disk = harness.state_mut().screen(Section::Disk);
    disk.handle(Event::RemoveFromCleanup(id));
    disk.apply_queued(&ctx);
    harness.run_steps(2);
    assert!(
        harness.state().review.is_none(),
        "the review still shows what changed"
    );
    assert!(files.path().join("backup.zip").exists());
}

#[test]
fn a_fresh_install_opens_in_ember() {
    let harness = Harness::builder()
        .with_size(egui::vec2(1300.0, 800.0))
        .build_eframe(|cc| {
            theme::install(&cc.egui_ctx);
            // No saved settings; no frame runs, so no app search starts.
            App::new(cc)
        });
    assert_eq!(theme::active(&harness.ctx), theme::ThemeId::Ember);
}

#[test]
fn a_sections_notices_sit_inside_the_card() {
    let mut harness = harness(Theme::Dark);
    // A folder that isn't there: Dustpanda Disk says so in a banner.
    let gone = temp_dir().path().join("not-here");
    harness.state_mut().disk.start_scan(gone);
    wait(&mut harness, "the error", |app| !app.disk.busy());
    harness.run_steps(3);
    let dismiss = harness.get_by_label("Dismiss").rect();
    screenshot(&mut harness, "notice-ember");
    // Right of the rail, under the top bar: in the card, not across the window.
    assert!(dismiss.left() > super::rail::WIDTH + 16.0, "{dismiss:?}");
    assert!(dismiss.right() < 1300.0 - 16.0 - 12.0, "{dismiss:?}");
    assert!(
        harness.query_by_label("Back").is_none(),
        "the hub's bar has no back"
    );
}

#[test]
fn the_ai_helper_is_about_the_section_shown_and_starts_over_on_another() {
    let (files, code, home) = (temp_dir(), temp_dir(), temp_dir());
    write(
        files.path(),
        &[("Movies/trip.mov", 40_000), ("notes.txt", 2_000)],
    );
    write(
        code.path(),
        &[("app/package.json", 100), ("app/node_modules/x.js", 9_000)],
    );
    let mut harness = both_scanned(files.path(), code.path(), home.path());
    let trip = {
        let mut path = None;
        harness.state().disk.picks(&harness.ctx, &mut |picks| {
            let tree = picks.unwrap().tree;
            path = Some(tree.root_path.join("Movies/trip.mov"));
        });
        path.unwrap()
    };
    let claude = temp_dir();
    let script = ai::testing::answering_with(&[ai::testing::proposing(&[(&trip, "An old video")])]);
    ai::testing::fake_program(claude.path(), "claude", &script);
    harness.state_mut().helper =
        flows::Helper::default().with_finder(flows::helper::Finder::only(vec![
            claude.path().to_path_buf(),
        ]));

    harness.get_by_label(Section::Disk.label()).click();
    harness.run_steps(2);
    harness.get_by_label("AI Helper").click();
    harness.run_steps(2);
    harness.get_by_label("Turn On AI Helper").click();
    wait(&mut harness, "the chat", |app| {
        matches!(app.helper.status(), Some(flows::helper::Status::Ready(_)))
    });
    harness.state_mut().helper.ask("What can go?");
    harness.run_steps(2);
    wait(&mut harness, "the answer", |app| !app.helper.is_waiting());
    harness.get_by_label("An old video");
    screenshot(&mut harness, "helper");
    harness.get_by_label_contains("Add 1 to Cleanup").click();
    harness.run_steps(3);
    let mut in_cleanup = 0;
    harness.state().disk.picks(&harness.ctx, &mut |picks| {
        in_cleanup = picks.unwrap().collector.items().len();
    });
    assert_eq!(in_cleanup, 1);

    // Another section: a new chat, about it.
    harness.get_by_label(Section::Dev.label()).click();
    harness.run_steps(3);
    assert!(harness.query_by_label("An old video").is_none());
    assert!(!harness.state().helper.has_chat());
    harness.get_by_label_contains("what’s safe to clear");
}

#[test]
fn the_sections_have_keys_and_command_f_goes_to_the_apps() {
    use egui::Key;
    let mut harness = harness(Theme::Dark);
    let command = |harness: &mut Harness<'_, App>, key: Key| {
        harness.key_press_modifiers(egui::Modifiers::COMMAND, key);
        harness.run_steps(3);
    };
    command(&mut harness, Key::Num2);
    assert_eq!(harness.state().section, Section::Dev);
    command(&mut harness, Key::Num1);
    assert_eq!(harness.state().section, Section::Disk);
    command(&mut harness, Key::F);
    assert_eq!(harness.state().section, Section::Apps);
}

#[test]
fn the_hub_has_back_and_forward_too() {
    let files = temp_dir();
    write(
        files.path(),
        &[("Movies/trip.mov", 900_000), ("notes.txt", 9_000)],
    );
    let mut harness = disk_scanned(files.path());
    // The scanned folder, then Movies in it, shown in the map.
    for key in [egui::Key::ArrowDown, egui::Key::ArrowDown, egui::Key::Enter] {
        harness.key_press(key);
        harness.run_steps(3);
    }
    let can = |harness: &Harness<'_, App>, label: &str| {
        !harness.get_by_label(label).accesskit_node().is_disabled()
    };
    assert!(can(&harness, "Back") && !can(&harness, "Forward"));
    harness.get_by_label("Back").click();
    harness.run_steps(3);
    assert!(!can(&harness, "Back") && can(&harness, "Forward"));
    screenshot(&mut harness, "back-and-forward");
}

/// The helper is about the section shown, so a question asked in Explore Disk waits until
/// its results are: another section never gets it.
#[test]
fn a_question_from_the_welcome_screen_is_answered_in_its_own_section() {
    let files = temp_dir();
    write(files.path(), &[("Movies/trip.mov", 40_000)]);
    let claude = temp_dir();
    let answer = ai::testing::proposing(&[(&files.path().join("Movies/trip.mov"), "Old")]);
    let script = ai::testing::answering_with(&[answer]);
    ai::testing::fake_program(claude.path(), "claude", &script);
    let mut harness = harness(Theme::Dark);
    harness.state_mut().helper =
        flows::Helper::default().with_finder(flows::helper::Finder::only(vec![
            claude.path().to_path_buf(),
        ]));
    harness.run_steps(2);
    let picked = files.path().to_path_buf();
    harness.state_mut().disk.open_folder(picked);
    let deadline = Instant::now() + Duration::from_secs(10);
    while flows::helper::offer(&harness.ctx).installed != Some(true) {
        harness.step();
        assert!(Instant::now() < deadline, "never found Claude Code");
        std::thread::sleep(Duration::from_millis(5));
    }
    harness.get_by_label("What’s safe to clear?").click();
    harness.run_steps(3);
    screenshot(&mut harness, "disk-ask");
    harness.get_by_label("Turn On and Ask").click();
    harness.step();
    // Off to another section while the scan runs.
    harness.state_mut().section = Section::Dev;
    wait(&mut harness, "the scan", |app| app.disk.has_results());
    harness.run_steps(3);
    assert!(!harness.state().helper.has_chat());

    harness.get_by_label(Section::Disk.label()).click();
    harness.run_steps(3);
    wait(&mut harness, "the answer", |app| {
        app.helper.has_chat() && !app.helper.is_waiting()
    });
    harness.run_steps(3);
    harness.get_by_label("What’s safe to clear?");
    harness.get_by_label("Old");

    // One that was passed on just as the section changed waits for its own, too, even
    // with another scan to answer about.
    let (code, home) = (temp_dir(), temp_dir());
    write(
        code.path(),
        &[("app/package.json", 100), ("app/node_modules/x.js", 9_000)],
    );
    let app = harness.state_mut();
    app.dev
        .look_for_tools_in(home.path().to_path_buf(), no_tools);
    app.dev.start_scan(code.path().to_path_buf());
    app.section = Section::Dev;
    harness.step();
    wait(&mut harness, "Dev’s scan", |app| app.dev.has_results());
    harness.run_steps(3);
    let disk = disksweep::ui::AI_HELPER.0;
    flows::helper::ask(&harness.ctx, disk, "And the rest?".into());
    harness.run_steps(3);
    assert!(!harness.state().helper.has_chat());
    harness.state_mut().section = Section::Disk;
    wait(&mut harness, "the second answer", |app| {
        app.helper.has_chat() && !app.helper.is_waiting()
    });
    harness.run_steps(2);
    harness.get_by_label("And the rest?");
}

fn open_settings(harness: &mut Harness<'_, App>) {
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Comma);
    harness.run_steps(3);
}

/// Settings, with the update as far as `state`.
fn settings_with_update(theme_kind: Theme, state: State) -> Harness<'static, App> {
    let mut harness = harness(theme_kind);
    harness.run_steps(2);
    flows::update::show_for_test(&harness.ctx, "0.1.0", state);
    open_settings(&mut harness);
    harness
}

#[test]
fn settings_says_the_version() {
    let mut harness = harness(Theme::Dark);
    harness.run_steps(2);
    open_settings(&mut harness);
    harness.get_by_label_contains(concat!(
        "You have Dustpanda ",
        env!("CARGO_PKG_VERSION"),
        "."
    ));
    harness.get_by_label("Check for Updates");
}

#[test]
fn settings_opens_the_releases_page_when_the_app_cant_replace_itself() {
    let mut harness = settings_with_update(Theme::Dark, State::ByHand("0.2.0".into()));
    let opened = Arc::new(Mutex::new(Vec::new()));
    let seen = opened.clone();
    harness.ctx.on_end_pass(
        "opened pages",
        Arc::new(move |ctx| {
            ctx.output(|o| {
                for command in &o.commands {
                    if let egui::OutputCommand::OpenUrl(open) = command {
                        seen.lock().unwrap().push(open.url.clone());
                    }
                }
            });
        }),
    );
    let button = if kit::frame::MAC {
        "Open Releases Page"
    } else {
        "Check for Updates"
    };
    harness.get_by_label(button).click();
    harness.run_steps(3);
    assert_eq!(
        *opened.lock().unwrap(),
        ["https://github.com/MazenTayseer/dustpanda/releases/latest"]
    );
    harness.get_by_label("Settings");
}

/// Only macOS replaces the app.
#[cfg(target_os = "macos")]
#[test]
fn settings_shows_how_far_an_update_is() {
    let new = || "0.2.0".to_owned();
    for (name, state, text, button) in [
        ("latest", State::Latest, "the latest version", "Check Again"),
        ("checking", State::Checking, "Looking for", "Checking…"),
        (
            "downloading",
            State::Downloading(new()),
            "Downloading Dustpanda 0.2.0",
            "Downloading…",
        ),
        (
            "preparing",
            State::Preparing(new()),
            "Getting Dustpanda 0.2.0",
            "Getting Ready…",
        ),
        (
            "ready",
            State::Ready(new()),
            "Dustpanda 0.2.0 is ready",
            "Update and Reopen",
        ),
        (
            "by-hand",
            State::ByHand(new()),
            "drag it to Applications",
            "Open Releases Page",
        ),
        (
            "failed",
            State::Failed("No connection.".into()),
            "No connection. You still have Dustpanda 0.1.0",
            "Try Again",
        ),
    ] {
        for theme_kind in [Theme::Dark, Theme::Light] {
            let working = state.working();
            let mut harness = settings_with_update(theme_kind, state.clone());
            screenshot(&mut harness, &format!("update-{name}-{theme_kind:?}"));
            harness.get_by_label_contains(text);
            let button = harness.get_by_label(button);
            assert_eq!(button.accesskit_node().is_disabled(), working, "{name}");
        }
    }
}

#[test]
fn settings_scrolls_in_the_smallest_window() {
    let size = egui::Vec2::from(super::SMALLEST);
    let mut harness = harness_sized(Theme::Dark, size);
    // With the AI helper on, Settings is at its tallest.
    harness.state_mut().helper = flows::Helper::new(flows::HelperSettings {
        turned_on: true,
        ..Default::default()
    })
    .with_finder(flows::helper::Finder::only(Vec::new()));
    harness.run_steps(2);
    open_settings(&mut harness);
    harness.get_by_label("Turn Off AI Helper");
    screenshot(&mut harness, "settings-small");
    let window = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
    let in_window = |harness: &Harness<'_, App>, label: &str| {
        window.contains_rect(harness.get_by_label(label).rect())
    };
    assert!(in_window(&harness, "Close settings"));
    // Only macOS has the part about protected folders. Without it, everything fits.
    assert_eq!(
        in_window(&harness, "Check for Updates"),
        !kit::frame::MAC,
        "it has to scroll on macOS"
    );

    harness.hover_at(window.center());
    harness.step();
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        source: egui::MouseWheelSource::Wheel,
        delta: egui::vec2(0.0, -600.0),
        phase: egui::TouchPhase::Move,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run_steps(30);
    screenshot(&mut harness, "settings-small-scrolled");
    assert!(in_window(&harness, "Check for Updates"));
    assert!(in_window(&harness, "Close settings"), "the title stays");
}
