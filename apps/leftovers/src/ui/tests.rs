//! Tests that run the real app headless (egui_kittest), on a made-up computer.
//!
//! Set `LEFTOVERS_SCREENSHOTS=<folder>` to also save a picture of each screen there.

use super::app::App;
use super::screen::{Action, AdminRemoval, Selected};
use crate::find::Places;
use crate::gather::Search;
use crate::inventory::Tab;
use eframe::egui::{self, Theme};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use kit::theme;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use sweep::scan::NodeId;
use sweep::system::removal::Removal;
use testkit::MemoryStorage;

const DAY: u64 = 86_400;

/// A made-up computer: apps (name, bundle id, size, days since opened, their leftovers
/// as (Library folder, name, size)), and what removed apps left behind.
fn computer() -> (tempfile::TempDir, Places) {
    let dir = temp_dir();
    let places = Places {
        home: dir.path().join("home"),
        root: dir.path().join("root"),
    };
    let write = |path: PathBuf, size: usize| {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, vec![1u8; size]).unwrap();
    };
    type Leftovers = &'static [(&'static str, &'static str, usize)];
    let apps: &[(&str, &str, usize, Leftovers)] = &[
        (
            "Docker",
            "com.docker.docker",
            300_000,
            &[
                ("Containers", "com.docker.docker", 2_400_000),
                ("Application Support", "Docker", 90_000),
                ("Preferences", "com.docker.docker.plist", 2_000),
                ("/LaunchDaemons", "com.docker.vmnetd.plist", 2_000),
            ],
        ),
        (
            "Steam",
            "com.valvesoftware.steam",
            200_000,
            &[("Application Support", "Steam", 1_800_000)],
        ),
        (
            "Slack",
            "com.tinyspeck.slackmacgap",
            250_000,
            &[("Caches", "com.tinyspeck.slackmacgap", 160_000)],
        ),
        (
            "Figma",
            "com.figma.Desktop",
            220_000,
            &[("Application Support", "Figma", 80_000)],
        ),
        (
            "VLC",
            "org.videolan.vlc",
            120_000,
            &[("Preferences", "org.videolan.vlc.plist", 3_000)],
        ),
    ];
    for (name, id, size, leftovers) in apps {
        let bundle = places
            .root
            .join(format!("Applications/{name}.app/Contents"));
        fs::create_dir_all(&bundle).unwrap();
        fs::write(
            bundle.join("Info.plist"),
            format!(r#"<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>{id}</string></dict></plist>"#),
        )
        .unwrap();
        write(bundle.join("MacOS/app"), *size);
        for (folder, item, size) in *leftovers {
            let library = match folder.strip_prefix('/') {
                Some(system) => places.root.join("Library").join(system),
                None => places.home.join("Library").join(folder),
            };
            if item.ends_with(".plist") {
                write(library.join(item), *size);
            } else {
                write(library.join(item).join("data"), *size);
            }
        }
    }
    // Left by apps that are gone.
    write(
        places.home.join("Library/Containers/com.hnc.Discord/data"),
        700_000,
    );
    write(
        places
            .home
            .join("Library/Preferences/com.hnc.Discord.plist"),
        2_000,
    );
    write(
        places.home.join("Library/Caches/com.skype.skype/data"),
        300_000,
    );
    (dir, places)
}

/// When each app was last opened, in days ago.
const OPENED: &[(&str, u64)] = &[
    ("Docker", 240),
    ("Steam", 420),
    ("Slack", 2),
    ("Figma", 20),
    ("VLC", 800),
];

fn harness(theme_kind: Theme, places: Places) -> Harness<'static, App> {
    let mut harness = Harness::builder()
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
            app.screen.made_up = true;
            app.screen.remove_as_admin =
                AdminRemoval(|_, _, _| Err("Removing them needs your password.".into()));
            app.screen.places = Some(places.clone());
            app.screen.refresh();
            app.screen.wait_for_search();
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_secs();
            let inventory = app.screen.inventory.as_mut().unwrap();
            for entry in &mut inventory.installed {
                let days = OPENED
                    .iter()
                    .find(|(n, _)| *n == entry.name)
                    .map_or(0, |(_, d)| *d);
                entry.last_used = now - days * DAY;
            }
            app
        });
    harness.run_steps(3);
    harness
}

/// Saves a picture of the window when screenshots were asked for (`LEFTOVERS_SCREENSHOTS`).
fn screenshot(harness: &mut Harness<'_, App>, name: &str) {
    testkit::screenshot(harness, "LEFTOVERS_SCREENSHOTS", name);
}

/// Carries out `action`, and waits for a removal it started (it runs on another thread).
fn act(harness: &mut Harness<'_, App>, action: Action) {
    let ctx = harness.ctx.clone();
    harness.state_mut().screen.apply(&ctx, action);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while harness.state().screen.removing.is_some() {
        harness.step();
        assert!(
            std::time::Instant::now() < deadline,
            "removal did not finish"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    harness.run_steps(3);
}

/// The anchor of the app called `name`, in either list.
fn app(harness: &Harness<'_, App>, name: &str) -> NodeId {
    let inventory = harness.state().screen.inventory.as_ref().unwrap();
    inventory
        .installed
        .iter()
        .chain(&inventory.removed)
        .find(|e| e.name == name)
        .and_then(|e| e.anchor())
        .unwrap_or_else(|| panic!("no app {name}"))
}

fn names_in_list(harness: &Harness<'_, App>, tab: Tab) -> Vec<String> {
    let inventory = harness.state().screen.inventory.as_ref().unwrap();
    inventory.list(tab).iter().map(|e| e.name.clone()).collect()
}

#[test]
fn the_apps_show_on_shelves_by_when_they_were_last_opened() {
    for theme_kind in [Theme::Light, Theme::Dark] {
        let (_dir, places) = computer();
        let mut harness = harness(theme_kind, places);
        for name in ["Docker", "Steam", "Slack", "Figma", "VLC"] {
            assert!(
                harness.query_all_by_label(name).count() >= 1,
                "{name} is listed"
            );
        }
        harness.get_by_label("Installed");
        harness.get_by_label("Already removed");
        harness.get_by_label("Review & Move to Trash…");
        let suffix = if theme_kind == Theme::Dark {
            "ember"
        } else {
            "daylight"
        };
        screenshot(&mut harness, &format!("main-{suffix}"));
    }
}

#[test]
fn an_app_is_gathered_from_its_details_and_reviewed_with_everything_it_keeps() {
    let (_dir, places) = computer();
    let mut harness = harness(Theme::Light, places);
    let docker = app(&harness, "Docker");
    act(&mut harness, Action::Select(Selected::App(docker)));
    harness.get_by_label("Add to Cleanup").click();
    harness.run_steps(3);
    assert_eq!(harness.state().screen.cleanup_len(), 1);
    harness.get_by_label("Remove from Cleanup");
    harness.get_by_label("Review & Move to Trash…").click();
    harness.run_steps(3);
    harness.get_by_label("Remove “Docker”?");
    // The app and its four places, one of them in /Library.
    assert!(
        harness
            .query_all_by_label_contains("and 4 places in your Library")
            .count()
            >= 2
    );
    harness.get_by_label("One item is in /Library and asks for your password");
    harness.get_by_label("in 1 app, 5 places");
    screenshot(&mut harness, "review");
}

#[test]
fn opening_an_app_takes_it_apart() {
    for theme_kind in [Theme::Light, Theme::Dark] {
        let (_dir, places) = computer();
        let mut harness = harness(theme_kind, places);
        let docker = app(&harness, "Docker");
        act(&mut harness, Action::Open(Some(docker)));
        harness.get_by_label("What goes with Docker");
        harness.get_by_label("com.docker.docker");
        harness.get_by_label("Docker.app");
        assert!(
            harness
                .query_by_label_contains("asks for your password")
                .is_some()
        );
        let suffix = if theme_kind == Theme::Dark {
            "ember"
        } else {
            "daylight"
        };
        screenshot(&mut harness, &format!("open-{suffix}"));
        // Back goes to every app.
        act(&mut harness, Action::Back);
        assert!(harness.query_by_label("What goes with Docker").is_none());
    }
}

#[test]
fn removing_an_app_removes_what_it_keeps_but_what_is_left_out() {
    let (_dir, places) = computer();
    let support = places.home.join("Library/Application Support/Steam");
    let bundle = places.root.join("Applications/Steam.app");
    let mut harness = harness(Theme::Light, places);
    let steam = app(&harness, "Steam");
    let support_id = {
        let inventory = harness.state().screen.inventory.as_ref().unwrap();
        let entry = inventory
            .installed
            .iter()
            .find(|e| e.name == "Steam")
            .unwrap();
        entry.leftovers()[0].id
    };
    act(&mut harness, Action::ToggleLeftOut(support_id));
    act(&mut harness, Action::Remove(vec![steam], Removal::Delete));
    assert!(!bundle.exists());
    assert!(support.exists(), "the folder left out stays");
    // What stayed now shows among the removed apps' leftovers.
    assert!(!names_in_list(&harness, Tab::Installed).contains(&"Steam".to_string()));
    assert!(names_in_list(&harness, Tab::Removed).contains(&"Steam".to_string()));
}

#[test]
fn removing_items_in_library_asks_for_a_password_and_reports_when_it_cannot() {
    let (_dir, places) = computer();
    let daemon = places
        .root
        .join("Library/LaunchDaemons/com.docker.vmnetd.plist");
    let mut harness = harness(Theme::Light, places);
    let docker = app(&harness, "Docker");
    act(&mut harness, Action::Remove(vec![docker], Removal::Delete));
    // The made-up computer can't ask for a password: the /Library item stays, and says so.
    assert!(daemon.exists());
    assert!(
        harness
            .state()
            .screen
            .error
            .as_deref()
            .is_some_and(|e| e.contains("password"))
    );
}

#[test]
fn an_app_is_only_counted_as_removed_when_all_of_it_went() {
    let (_dir, places) = computer();
    let mut harness = harness(Theme::Light, places);
    let docker = app(&harness, "Docker");
    act(&mut harness, Action::Remove(vec![docker], Removal::Delete));
    // Its /Library item stayed (no password), so no "Deleted 1 app".
    assert_eq!(harness.state().screen.toast_text(), None);
    let steam = app(&harness, "Steam");
    act(&mut harness, Action::Remove(vec![steam], Removal::Delete));
    assert!(
        harness
            .state()
            .screen
            .toast_text()
            .is_some_and(|t| t.starts_with("Deleted 1 app"))
    );
}

#[test]
fn a_file_you_cannot_change_asks_for_the_password() {
    use std::os::unix::fs::PermissionsExt;
    let (_dir, places) = computer();
    let support = places.home.join("Library/Application Support");
    let mut harness = harness(Theme::Light, places);
    let figma = app(&harness, "Figma");
    fs::set_permissions(&support, fs::Permissions::from_mode(0o555)).unwrap();
    act(&mut harness, Action::Remove(vec![figma], Removal::Delete));
    fs::set_permissions(&support, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(support.join("Figma").exists());
    let error = harness.state().screen.error.clone().unwrap_or_default();
    assert!(error.contains("password"), "{error}");
}

/// A delete that stops halfway: the folder stays listed, with the size of what is left.
#[test]
fn a_folder_deleted_halfway_shows_what_is_left() {
    use std::os::unix::fs::PermissionsExt;
    let (_dir, places) = computer();
    let support = places.home.join("Library/Application Support/Figma");
    let locked = support.join("locked");
    fs::create_dir_all(locked.join("inner")).unwrap();
    fs::write(locked.join("inner/big.bin"), vec![7u8; 400_000]).unwrap();
    let mut harness = harness(Theme::Light, places);
    let figma = app(&harness, "Figma");
    let size = |harness: &Harness<'_, App>| {
        let tree = &harness.state().screen.inventory.as_ref().unwrap().tree;
        tree.node(tree.find(&support).expect("listed")).size
    };
    let before = size(&harness);

    fs::set_permissions(&locked, fs::Permissions::from_mode(0o555)).unwrap();
    act(&mut harness, Action::Remove(vec![figma], Removal::Delete));
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();

    assert!(support.exists() && !locked.join("inner/big.bin").exists());
    assert!(size(&harness) + 400_000 <= before, "the old size is shown");
}

#[test]
fn what_the_password_script_did_not_remove_stays_listed() {
    let (_dir, places) = computer();
    let daemon = places
        .root
        .join("Library/LaunchDaemons/com.docker.vmnetd.plist");
    let mut harness = harness(Theme::Light, places);
    // As `mv -n` does when the Trash already holds the name: success, but nothing moved.
    harness.state_mut().screen.remove_as_admin = AdminRemoval(|_, _, _| Ok(()));
    let docker = app(&harness, "Docker");
    act(&mut harness, Action::Remove(vec![docker], Removal::Delete));
    assert!(daemon.exists());
    assert_eq!(harness.state().screen.toast_text(), None);
    let inventory = harness.state().screen.inventory.as_ref().unwrap();
    let left = inventory
        .list(Tab::Removed)
        .iter()
        .find(|e| e.name == "Docker");
    assert!(
        left.is_some_and(|e| e.pieces.len() == 1),
        "the daemon is still listed"
    );
}

#[test]
fn a_running_app_is_not_removed_and_offers_to_quit() {
    let (_dir, places) = computer();
    let bundle = places.root.join("Applications/Slack.app");
    let mut harness = harness(Theme::Light, places);
    harness.state_mut().screen.running = vec![bundle.join("Contents/MacOS/app")];
    let slack = app(&harness, "Slack");
    act(&mut harness, Action::Open(Some(slack)));
    harness.get_by_label("Slack is open");
    harness.get_by_label("Quit Slack");
    screenshot(&mut harness, "running");
    act(&mut harness, Action::Remove(vec![slack], Removal::Delete));
    assert!(bundle.exists());
    assert!(
        harness
            .state()
            .screen
            .error
            .as_deref()
            .is_some_and(|e| e.contains("Slack is open"))
    );
}

#[test]
fn what_removed_apps_left_is_listed_and_can_go() {
    let (_dir, places) = computer();
    let container = places.home.join("Library/Containers/com.hnc.Discord");
    let mut harness = harness(Theme::Dark, places);
    act(&mut harness, Action::SetTab(Tab::Removed));
    assert_eq!(names_in_list(&harness, Tab::Removed), ["Discord", "Skype"]);
    assert!(harness.query_all_by_label("Discord").count() >= 1);
    screenshot(&mut harness, "removed");
    let discord = app(&harness, "Discord");
    act(&mut harness, Action::Remove(vec![discord], Removal::Delete));
    assert!(!container.exists());
    assert_eq!(names_in_list(&harness, Tab::Removed), ["Skype"]);
    screenshot(&mut harness, "removed-toast");
}

/// How far down the window the row of the app called `name` is in the app panel (the
/// leftmost place its name shows; the shelves are to its right).
fn row_top(harness: &Harness<'_, App>, name: &str) -> f32 {
    harness
        .query_all_by_label(name)
        .map(|node| node.rect())
        .min_by(|a, b| a.left().total_cmp(&b.left()))
        .unwrap_or_else(|| panic!("{name} is not shown"))
        .top()
}

#[test]
fn removed_apps_are_shown_largest_first_and_installed_ones_oldest_first() {
    let (_dir, places) = computer();
    let mut harness = harness(Theme::Light, places);
    // Discord left more than Skype, but Skype's files are older.
    let inventory = harness.state_mut().screen.inventory.as_mut().unwrap();
    for entry in &mut inventory.removed {
        entry.last_used -= if entry.name == "Skype" { 900 } else { 10 } * DAY;
    }
    act(&mut harness, Action::SetTab(Tab::Removed));
    assert!(row_top(&harness, "Discord") < row_top(&harness, "Skype"));

    // VLC is smaller than Docker, but has gone unopened longer.
    act(&mut harness, Action::SetTab(Tab::Installed));
    assert!(row_top(&harness, "VLC") < row_top(&harness, "Docker"));
}

#[test]
fn leaving_a_piece_out_keeps_removed_apps_in_place() {
    let (_dir, places) = computer();
    let mut harness = harness(Theme::Light, places);
    act(&mut harness, Action::SetTab(Tab::Removed));
    // Without its container, Discord would free less than Skype.
    let container = app(&harness, "Discord");
    act(&mut harness, Action::ToggleLeftOut(container));
    assert!(row_top(&harness, "Discord") < row_top(&harness, "Skype"));
}

#[test]
fn with_nothing_left_behind_the_removed_list_says_so() {
    let (_dir, places) = computer();
    fs::remove_dir_all(places.home.join("Library/Containers/com.hnc.Discord")).unwrap();
    fs::remove_file(
        places
            .home
            .join("Library/Preferences/com.hnc.Discord.plist"),
    )
    .unwrap();
    fs::remove_dir_all(places.home.join("Library/Caches/com.skype.skype")).unwrap();
    let mut harness = harness(Theme::Dark, places);
    act(&mut harness, Action::SetTab(Tab::Removed));
    harness.get_by_label("Nothing left behind");
    screenshot(&mut harness, "nothing");
}

#[test]
fn searching_narrows_the_list() {
    let (_dir, places) = computer();
    let mut harness = harness(Theme::Light, places);
    act(&mut harness, Action::SetSearch("doc".into()));
    assert!(harness.query_by_label("Steam").is_none());
    assert!(harness.query_all_by_label("Docker").count() >= 1);
    act(&mut harness, Action::SetSearch("zzz".into()));
    harness.get_by_label("No apps match");
}

/// Clicks "Choose all", and returns how many apps are in Cleanup then.
fn choose_all(harness: &mut Harness<'_, App>) -> usize {
    harness.get_by_label("Choose all").click();
    harness.run_steps(3);
    harness.state().screen.cleanup_len()
}

#[test]
fn choose_all_puts_every_app_in_cleanup_and_takes_them_out() {
    for theme_kind in [Theme::Light, Theme::Dark] {
        let (_dir, places) = computer();
        let mut harness = harness(theme_kind, places);
        harness.get_by_label("5 apps");
        // With some chosen already, the rest join them.
        let docker = app(&harness, "Docker");
        act(&mut harness, Action::ToggleCleanup(docker));
        screenshot(&mut harness, &format!("choose-some-{theme_kind:?}"));
        assert_eq!(choose_all(&mut harness), 5);
        screenshot(&mut harness, &format!("choose-all-{theme_kind:?}"));
        assert_eq!(choose_all(&mut harness), 0);
    }
}

#[test]
fn choose_all_is_only_about_the_apps_listed() {
    let (_dir, places) = computer();
    let mut harness = harness(Theme::Light, places);
    let (docker, steam) = (app(&harness, "Docker"), app(&harness, "Steam"));
    let chosen = |harness: &Harness<'_, App>| harness.state().screen.collector.ids();
    act(&mut harness, Action::ToggleCleanup(steam));
    // What the search hides stays as it was, both ways.
    act(&mut harness, Action::SetSearch("doc".into()));
    // Once for the list, once for Cleanup.
    assert_eq!(harness.query_all_by_label("1 app").count(), 2);
    choose_all(&mut harness);
    assert_eq!(chosen(&harness), [steam, docker].into());
    choose_all(&mut harness);
    assert_eq!(chosen(&harness), [steam].into());
    // And so does the other list.
    act(&mut harness, Action::SetSearch(String::new()));
    act(&mut harness, Action::SetTab(Tab::Removed));
    assert_eq!(choose_all(&mut harness), 3);
    assert_eq!(choose_all(&mut harness), 1);
    // With nothing listed there is nothing to choose.
    act(&mut harness, Action::SetSearch("zzz".into()));
    assert!(harness.query_by_label("Choose all").is_none());
}

/// macOS keeps its own apps (Safari): removing one would only take its files.
#[test]
fn choose_all_leaves_out_the_apps_macos_protects() {
    let (_dir, places) = computer();
    let mut harness = harness(Theme::Light, places);
    let inventory = harness.state_mut().screen.inventory.as_mut().unwrap();
    for entry in &mut inventory.installed {
        assert!(!entry.protected, "{} is made up", entry.name);
        entry.protected = entry.name == "Figma";
    }
    let figma = app(&harness, "Figma");
    harness.run_steps(2);
    assert_eq!(choose_all(&mut harness), 4);
    assert!(!harness.state().screen.collector.ids().contains(&figma));
}

/// The app that is running can't remove itself, so it isn't chosen with the others.
#[test]
fn choose_all_leaves_out_this_app() {
    let (_dir, places) = computer();
    let slack_path = places.root.join("Applications/Slack.app");
    let mut harness = harness(Theme::Light, places);
    harness.state_mut().screen.this_program = Some(slack_path.join("Contents/MacOS/app"));
    let slack = app(&harness, "Slack");
    harness.run_steps(2);
    harness.get_by_label("4 apps");
    assert_eq!(choose_all(&mut harness), 4);
    assert!(!harness.state().screen.collector.ids().contains(&slack));
    // Chosen by hand it stays: "Choose all" is not about it.
    act(&mut harness, Action::ToggleCleanup(slack));
    assert_eq!(choose_all(&mut harness), 1);
    // Alone in the list, it leaves nothing to choose.
    act(&mut harness, Action::SetSearch("slack".into()));
    assert!(harness.query_by_label("Choose all").is_none());
}

/// Looks through this Mac's own apps and saves pictures (reads only; removes nothing).
/// Run with `LEFTOVERS_SCREENSHOTS=<folder> cargo test -p leftovers -- --ignored`.
#[test]
#[ignore = "reads this computer's apps"]
fn this_computer() {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1200.0, 780.0))
        .with_theme(Theme::Dark)
        .wgpu()
        .build_eframe(|cc| {
            theme::install(&cc.egui_ctx);
            theme::apply(&cc.egui_ctx, theme::ThemeId::Ember);
            let mut app = App::default();
            app.screen.places = Places::here();
            app.screen.remove_as_admin = AdminRemoval(|_, _, _| Err("Not here.".into()));
            app.screen.refresh();
            app.screen.wait_for_search();
            app
        });
    harness.run_steps(3);
    screenshot(&mut harness, "real-installed");
    act(&mut harness, Action::SetTab(Tab::Removed));
    screenshot(&mut harness, "real-removed");
    let largest = harness
        .state()
        .screen
        .inventory
        .as_ref()
        .unwrap()
        .list(Tab::Installed)
        .iter()
        .max_by_key(|e| e.size(&harness.state().screen.inventory.as_ref().unwrap().tree))
        .and_then(|e| e.anchor())
        .unwrap();
    act(&mut harness, Action::SetTab(Tab::Installed));
    act(&mut harness, Action::Open(Some(largest)));
    screenshot(&mut harness, "real-open");
}

fn temp_dir() -> tempfile::TempDir {
    testkit::temp_dir(env!("CARGO_PKG_NAME"))
}

#[test]
fn the_theme_survives_a_restart() {
    // Daylight, since Ember is what a fresh install has anyway.
    let (_dir, places) = computer();
    let mut harness = harness(Theme::Dark, places.clone());
    act(
        &mut harness,
        Action::SetTheme(theme::ThemeId::Daylight.into()),
    );
    let mut storage = MemoryStorage::default();
    eframe::App::save(harness.state_mut(), &mut storage);

    let storage: &'static MemoryStorage = Box::leak(Box::new(storage));
    let reopened = Harness::builder()
        .with_size(egui::vec2(1200.0, 780.0))
        .build_eframe(move |cc| {
            theme::install(&cc.egui_ctx);
            cc.storage = Some(storage);
            let mut app = App::new(cc, None);
            // The harness draws a frame, which starts the search: not on this computer.
            app.screen.places = Some(places);
            app.screen.made_up = true;
            app
        });
    assert_eq!(theme::active(&reopened.ctx), theme::ThemeId::Daylight);
}

/// Lets the password step of `the_password_step_waits_beside_the_window` finish.
static PASSWORD_GIVEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The password prompt waits on the removal's thread: the window keeps drawing and
/// says what it is waiting for, and once the step is done what is gone is counted.
#[test]
fn the_password_step_waits_beside_the_window() {
    use std::sync::atomic::Ordering;
    let (_dir, places) = computer();
    let daemon = places
        .root
        .join("Library/LaunchDaemons/com.docker.vmnetd.plist");
    let mut harness = harness(Theme::Light, places);
    harness.state_mut().screen.remove_as_admin = AdminRemoval(|paths, _, _| {
        while !PASSWORD_GIVEN.load(Ordering::Relaxed) {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        for path in paths {
            fs::remove_file(path).map_err(|e| e.to_string())?;
        }
        Ok(())
    });
    let docker = app(&harness, "Docker");
    let ctx = harness.ctx.clone();
    harness
        .state_mut()
        .screen
        // Not the Trash: that would be this computer's own.
        .apply(&ctx, Action::Remove(vec![docker], Removal::Delete));
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while harness
        .query_by_label("Waiting for your password…")
        .is_none()
    {
        harness.step();
        assert!(
            std::time::Instant::now() < deadline,
            "no password step shown"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(flows::Screen::busy(&harness.state().screen));
    assert!(daemon.exists());
    PASSWORD_GIVEN.store(true, Ordering::Relaxed);
    act(&mut harness, Action::DismissError);
    assert!(!daemon.exists());
    let toast = harness.state().screen.toast_text().unwrap_or_default();
    assert!(toast.starts_with("Deleted 1 app"), "{toast}");
}

#[test]
fn the_ai_helper_suggests_whole_apps_and_marks_them_in_the_list() {
    let (_dir, places) = computer();
    let mut harness = harness(Theme::Light, places);
    let (docker, steam) = (app(&harness, "Docker"), app(&harness, "Steam"));
    let (docker_path, steam_support) = {
        let inventory = harness.state().screen.inventory.as_ref().unwrap();
        let steam_entry = inventory.entry(inventory.find(steam).unwrap());
        (
            inventory.tree.path(docker),
            inventory.tree.path(steam_entry.pieces[1].id),
        )
    };
    let dir = tempfile::tempdir().unwrap();
    let script = ai::testing::answering_with(&[ai::testing::proposing(&[
        (&docker_path, "Not opened in a year"),
        (&steam_support, "Steam's games"),
    ])]);
    ai::testing::fake_program(dir.path(), "claude", &script);
    harness.state_mut().helper = flows::Helper::default()
        .with_finder(flows::helper::Finder::only(vec![dir.path().to_path_buf()]));

    harness.get_by_label("AI Helper").click();
    harness.run_steps(2);
    harness.get_by_label("Turn On AI Helper").click();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while harness
        .query_by_label_contains("what’s safe to clear")
        .is_none()
    {
        harness.step();
        assert!(
            std::time::Instant::now() < deadline,
            "the chat never opened"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    harness.state_mut().helper.ask("Which apps can go?");
    harness.run_steps(2);
    while harness.state().helper.is_waiting() {
        harness.step();
        assert!(
            std::time::Instant::now() < deadline,
            "the answer never finished"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    harness.run_steps(3);

    // A folder Steam keeps offers Steam itself, with everything it keeps.
    harness.get_by_label("Steam's games");
    let suggested = &harness.state().screen.suggested;
    assert!(suggested.contains(&docker) && suggested.contains(&steam));
    harness.get_by_label_contains("Add 2 to Cleanup");
    screenshot(&mut harness, "helper-suggestion");
    harness.get_by_label_contains("Add 2 to Cleanup").click();
    harness.run_steps(3);
    assert_eq!(harness.state().screen.cleanup_len(), 2);
    assert!(harness.state().screen.suggested.is_empty());
}

/// Claude hears when an app was last opened; for what a removed app left there is no such
/// date, only the last change.
#[test]
fn the_ai_helper_hears_when_an_app_was_opened() {
    let (_dir, places) = computer();
    let harness = harness(Theme::Light, places);
    let inventory = harness.state().screen.inventory.as_ref().unwrap();
    let mut opened = Vec::new();
    flows::Screen::picks(&harness.state().screen, &harness.ctx, &mut |picks| {
        let marks = picks.unwrap().marks;
        opened = [&inventory.installed, &inventory.removed]
            .map(|list| {
                let of = |entry: &crate::inventory::Entry| marks.opened(entry.anchor().unwrap());
                list.iter().map(of).collect::<Vec<_>>()
            })
            .into();
    });
    let dates: Vec<_> = inventory
        .installed
        .iter()
        .map(|e| Some(e.last_used))
        .collect();
    assert!(!dates.is_empty() && opened[0] == dates);
    assert!(!opened[1].is_empty() && opened[1].iter().all(Option::is_none));
}

/// A path in an answer opens the app it belongs to, from either list.
#[test]
fn a_path_in_an_answer_opens_its_app() {
    let (_dir, places) = computer();
    let mut harness = harness(Theme::Light, places);
    let steam = app(&harness, "Steam");
    let piece = {
        let inventory = harness.state().screen.inventory.as_ref().unwrap();
        let entry = inventory.entry(inventory.find(steam).unwrap());
        entry.pieces.iter().map(|p| p.id).find(|&id| id != steam)
    }
    .unwrap();
    let mut opens = Vec::new();
    flows::Screen::picks(&harness.state().screen, &harness.ctx, &mut |picks| {
        let picks = picks.unwrap();
        let inside = picks.tree.node(piece).children.first().copied();
        opens = [steam, piece, inside.unwrap_or(piece)]
            .map(|id| picks.marks.opens(id))
            .into();
    });
    assert_eq!(opens, [Some(steam), Some(piece), Some(piece)]);

    act(&mut harness, Action::SetTab(Tab::Removed));
    act(&mut harness, Action::from(flows::Event::Open(piece)));
    let view = &harness.state().screen.view;
    assert_eq!((view.tab, view.opened), (Tab::Installed, Some(steam)));
    assert_eq!(view.selected, Some(Selected::Piece(piece)));
    act(&mut harness, Action::from(flows::Event::Open(steam)));
    let view = &harness.state().screen.view;
    assert_eq!(view.opened, Some(steam));
    assert_eq!(view.selected, Some(Selected::App(steam)));
}

/// The helper is told which app is open, by its name and with everything it keeps.
#[test]
fn the_ai_helper_is_told_which_app_is_open() {
    let (_dir, places) = computer();
    let mut harness = harness(Theme::Light, places);
    let open = |harness: &Harness<'_, App>| {
        let mut open = None;
        flows::Screen::picks(&harness.state().screen, &harness.ctx, &mut |picks| {
            let picks = picks.unwrap();
            open = picks.open.map(|id| (id, picks.marks.name(id)));
        });
        open
    };
    assert_eq!(open(&harness), None);
    let steam = app(&harness, "Steam");
    act(&mut harness, Action::Open(Some(steam)));
    assert_eq!(open(&harness), Some((steam, Some("Steam".into()))));
}

/// ⌘ and a click puts an app in Cleanup, from the list and from its shelf, and the same
/// again takes it out.
#[test]
fn command_click_puts_an_app_in_cleanup_and_takes_it_out() {
    use egui::accesskit::Role;
    let (_dir, places) = computer();
    let mut harness = harness(Theme::Light, places);
    for role in [Role::ListItem, Role::Button] {
        for expected in [1, 0] {
            harness
                .get_by_role_and_label(role, "Docker")
                .click_modifiers(egui::Modifiers::COMMAND);
            harness.run_steps(3);
            assert_eq!(harness.state().screen.cleanup_len(), expected, "{role:?}");
        }
    }
}

#[test]
fn an_open_app_waits_in_the_review_until_it_quits() {
    let (_dir, places) = computer();
    let docker_path = places.root.join("Applications/Docker.app");
    let mut harness = harness(Theme::Light, places);
    let (docker, steam) = (app(&harness, "Docker"), app(&harness, "Steam"));
    act(&mut harness, Action::ToggleCleanup(docker));
    act(&mut harness, Action::ToggleCleanup(steam));
    harness.state_mut().screen.running = vec![docker_path.join("Contents/MacOS/app")];
    act(&mut harness, Action::AskToRemove(vec![docker, steam]));
    // Only Steam counts, on the bar and in the review; Docker says why and offers to quit.
    harness.get_by_label("2 apps, 1 open");
    harness.get_by_label_contains("in 1 app,");
    harness.get_by_label("Docker is open. Quit it first; its files are in use.");
    harness.get_by_label("Quit Docker");
    assert!(harness.query_by_label("Include Docker").is_none());
    screenshot(&mut harness, "review-open-app");
    harness.state_mut().screen.running.clear();
    harness.run_steps(3);
    harness.get_by_label("Include Docker");
    harness.get_by_label_contains("in 2 apps,");
}

#[test]
fn the_app_list_works_from_the_keyboard_and_command_f_searches() {
    use egui::Key;
    let (_folder, places) = computer();
    let mut harness = harness(Theme::Light, places);
    let press = |harness: &mut Harness<'_, App>, key: Key| {
        harness.key_press(key);
        harness.run_steps(4);
    };
    press(&mut harness, Key::ArrowDown);
    let Some(Selected::App(first)) = harness.state().screen.view.selected else {
        panic!("no app selected");
    };
    press(&mut harness, Key::ArrowRight);
    press(&mut harness, Key::ArrowRight);
    assert!(matches!(
        harness.state().screen.view.selected,
        Some(Selected::Piece(_))
    ));
    press(&mut harness, Key::ArrowLeft);
    press(&mut harness, Key::Space);
    assert_eq!(harness.state().screen.cleanup_len(), 1);
    press(&mut harness, Key::Enter);
    assert_eq!(harness.state().screen.view.opened, Some(first));

    harness.key_press_modifiers(egui::Modifiers::COMMAND, Key::F);
    harness.run_steps(3);
    harness.event(egui::Event::Text("dock".into()));
    harness.run_steps(3);
    assert_eq!(harness.state().screen.view.search, "dock");
}

#[test]
fn an_app_shows_its_own_icon_once_it_is_read() {
    let (_folder, places) = computer();
    let contents = places.root.join("Applications/Figma.app/Contents");
    fs::write(
        contents.join("Info.plist"),
        r#"<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>com.figma.Desktop</string><key>CFBundleIconFile</key><string>AppIcon</string></dict></plist>"#,
    )
    .unwrap();
    fs::create_dir_all(contents.join("Resources")).unwrap();
    let picture = include_bytes!("../../assets/icons/icon.png");
    let icns = super::icons::tests::icns(&[(b"ic10", picture)]);
    fs::write(contents.join("Resources/AppIcon.icns"), icns).unwrap();

    let mut harness = harness(Theme::Dark, places.clone());
    let bundle = |name: &str| places.root.join(format!("Applications/{name}.app"));
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while harness.state().screen.icons.of(&bundle("Figma")).is_none() {
        assert!(std::time::Instant::now() < deadline, "no icon was read");
        std::thread::sleep(std::time::Duration::from_millis(10));
        harness.step();
    }
    harness.run_steps(2);
    // One without an icon keeps its letter tile.
    assert!(harness.state().screen.icons.of(&bundle("VLC")).is_none());
    screenshot(&mut harness, "icon");
}

/// Without a home folder there is nothing to wait for, so the screen says what is wrong and
/// what to do instead of looking busy for ever.
#[test]
fn without_a_home_folder_it_says_so_and_offers_to_try_again() {
    let (_folder, places) = computer();
    let mut harness = harness(Theme::Light, places.clone());
    let screen = &mut harness.state_mut().screen;
    screen.inventory = None;
    screen.places = None;
    screen.refresh();
    harness.run_steps(2);
    harness.get_by_label("Can’t look through your apps");
    assert!(harness.query_by_label("Finding your apps…").is_none());
    screenshot(&mut harness, "no-home");

    harness.state_mut().screen.places = Some(places);
    harness.get_by_label("Try Again").click();
    harness.step();
    harness.state_mut().screen.wait_for_search();
    harness.run_steps(2);
    assert!(harness.state().screen.inventory.is_some());
}

/// macOS holds the search until its question about other apps' data is answered, and that
/// question can be out of sight. With Full Disk Access it never asks.
#[test]
fn a_long_search_says_macos_may_be_asking_for_permission() {
    use std::time::{Duration, Instant};
    for theme_kind in [Theme::Light, Theme::Dark] {
        let (_dir, places) = computer();
        let mut harness = harness(theme_kind, places);
        harness.state_mut().screen.inventory = None;
        let mut says = |seconds, access| {
            let screen = &mut harness.state_mut().screen;
            let started = Instant::now().checked_sub(Duration::from_secs(seconds));
            screen.search = Some(Search::stuck(started.unwrap()));
            screen.full_disk_access = access;
            harness.run_steps(2);
            harness.get_by_label("Looking through your apps");
            harness
                .query_by_label_contains("If macOS asks about data from other apps, choose Allow.")
                .is_some()
        };
        assert!(!says(0, Some(false)), "too soon");
        assert!(!says(10, Some(true)), "macOS has nothing to ask");
        assert!(!says(10, None), "no such setting");
        assert!(says(10, Some(false)));
        screenshot(&mut harness, &format!("waiting-{theme_kind:?}"));
    }
}
