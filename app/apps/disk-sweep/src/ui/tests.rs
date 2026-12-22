//! Tests that run the real app headless (egui_kittest).
//!
//! Set `DISKSWEEP_SCREENSHOTS=<folder>` to also save a picture of each screen there.

use super::views::MapView;
use super::{Action, App, theme};
use eframe::egui::{self, Theme};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use flows::Screen as _;
use std::fs;
use std::time::{Duration, Instant};
use sweep::scan::tree::{NodeId, Tree};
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

#[test]
fn the_welcome_screen_offers_a_folder_picker_and_the_home_folder() {
    let mut harness = harness(Theme::Light);
    harness.run_steps(2);
    harness.get_by_label("Choose a Folder…");
    harness.get_by_label_contains("Scan Home");
    screenshot(&mut harness, "welcome");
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

    assert!(harness.query_by_label("Choose a Folder…").is_none());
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
    harness.get_by_label("“setup.dmg” can't go to the Trash");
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
fn how_to_allow_access_is_one_click_from_the_first_screen() {
    let mut harness = harness(Theme::Dark);
    harness.run_steps(2);
    harness
        .get_by_label("How to scan protected folders")
        .click();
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
fn unreadable_folders_link_from_the_summary_line() {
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
    screenshot(&mut harness, "unreadable-header");
    harness.get_by_label("1 unreadable folder").click();
    harness.run_steps(3);
    let opened = harness.state().screen.dialog == Some(super::screen::Dialog::Unreadable);
    // Unlock it again so the temporary folder can be cleaned up.
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(opened, "the link opens the list of unreadable folders");
}

fn temp_dir() -> tempfile::TempDir {
    testkit::temp_dir(env!("CARGO_PKG_NAME"))
}

#[test]
fn the_theme_map_and_recent_scans_survive_a_restart() {
    // Daylight, since Ember is what a fresh install has anyway.
    let (folder, mut harness) = scanned(Theme::Dark);
    act(&mut harness, Action::SetTheme(theme::ThemeId::Daylight));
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

/// Where the welcome screen's folder panel puts its "Choose a Folder…" button when the screen is drawn on `surface`.
fn folder_button_left(surface: kit::frame::Surface) -> f32 {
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
    if surface == kit::frame::Surface::Card {
        screenshot(&mut harness, "card");
    }
    harness.get_by_label("Choose a Folder…").rect().left()
}

#[test]
fn on_a_card_the_screen_drops_the_gaps_between_its_panels() {
    let panels = folder_button_left(kit::frame::Surface::Panels);
    let card = folder_button_left(kit::frame::Surface::Card);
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
}

/// The AI helper, pointed at a folder holding a fake `claude` that runs `script` (or none
/// at all), so no test talks to the real Claude Code.
fn with_helper(harness: &mut Harness<'_, App>, claude: Option<&str>) -> tempfile::TempDir {
    let dir = temp_dir();
    if let Some(script) = claude {
        ai::testing::fake_program(dir.path(), "claude", script);
    }
    let finder = flows::helper::Finder::only(vec![dir.path().to_path_buf()]);
    harness.state_mut().helper = flows::Helper::default().with_finder(finder);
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
    wait_for(&mut harness, "works with Claude Code or Codex");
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
    wait_for(&mut harness, "Claude Code isn't signed in");
    harness.get_by_label("Copy");
    screenshot(&mut harness, "helper-signed-out-dark");

    ai::testing::fake_program(claude.path(), "claude", r#"echo '{"loggedIn": true}'"#);
    harness.get_by_label("Check Again").click();
    wait_for(&mut harness, "what's safe to clear");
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
    wait_for(harness, "what's safe to clear");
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
        Some(&answering("Movies takes the most space.")),
    );
    open_chat(&mut harness);
    harness.get_by_label("Claude Code");
    harness.state_mut().helper.ask("What takes the most space?");
    wait_for_answer(&mut harness);
    harness.get_by_label("What takes the most space?");
    // The pieces and the whole text arrive both: it shows once.
    assert_eq!(
        harness
            .query_all_by_label("Movies takes the most space.")
            .count(),
        1
    );
    screenshot(&mut harness, "helper-chat");

    harness.get_by_label("New chat").click();
    harness.run_steps(2);
    assert!(
        harness
            .query_by_label("What takes the most space?")
            .is_none()
    );
    harness.get_by_label_contains("what's safe to clear");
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
grep -q Movies "$snapshot" && grep -q -- --tidybara-mcp "$config" && echo "$allowed" | grep -q mcp__tidybara__propose_cleanup && answer="has-the-scan"
while read line; do
echo '{"type":"assistant","message":{"content":[{"type":"tool_use","id":"t1","name":"mcp__tidybara__biggest","input":{"under":"/x/Movies"}}]}}'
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
        r#"{{"type":"assistant","message":{{"content":[{{"type":"tool_use","id":"t1","name":"mcp__tidybara__propose_cleanup","input":{{"items":[{{"path":"{}","reason":"Old films"}},{{"path":"{}","reason":"A note"}},{{"path":"/etc/hosts","reason":"not scanned"}}]}}}}]}}}}"#,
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
    harness.get_by_label_contains("Add 2 to Cleanup");
    screenshot(&mut harness, "helper-suggestion");

    harness
        .get_by_role_and_label(egui::accesskit::Role::CheckBox, "notes.txt")
        .click();
    harness.run_steps(2);
    harness.get_by_label_contains("Add 1 to Cleanup").click();
    harness.run_steps(3);
    harness.get_by_label("Added to Cleanup");
    assert_eq!(harness.state().screen.collector.items(), [movies_id]);
    assert!(harness.state().screen.suggested.is_empty());
}
