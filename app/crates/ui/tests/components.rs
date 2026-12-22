//! The components as a person meets them: what a click, a key or the pointer does.

use cleaning_kits_ui as kit;
use egui::{CursorIcon, RectAlign, accesskit::Role};
use egui_kittest::{Harness, kittest::Queryable};
use kit::theme;
use kit::widgets::icons::Icon;
use kit::widgets::{self, Kind, menu};

fn harness<State: 'static>(
    state: State,
    mut show: impl FnMut(&mut egui::Ui, &mut State) + 'static,
) -> Harness<'static, State> {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(420.0, 360.0))
        .build_ui_state(
            move |ui, state| {
                // The fonts are there from the frame after they are installed.
                let id = egui::Id::unique("installed");
                if ui.data(|d| d.get_temp::<bool>(id)).is_none() {
                    theme::install(ui.ctx());
                    ui.data_mut(|d| d.insert_temp(id, true));
                    return;
                }
                show(ui, state);
            },
            state,
        );
    harness.run_steps(3);
    harness
}

fn cursor<S>(harness: &Harness<'_, S>) -> CursorIcon {
    harness.output().platform_output.cursor_icon
}

#[derive(Default)]
struct Menu {
    picked: Vec<&'static str>,
}

fn with_menu() -> Harness<'static, Menu> {
    let mut harness = harness(Menu::default(), |ui, state: &mut Menu| {
        let button = widgets::button(ui, "More", Kind::Normal, true);
        menu::dropdown(&button, RectAlign::BOTTOM_START, 220.0, |ui| {
            menu::heading(ui, "Do");
            for (item, name) in [
                (menu::Item::new(Icon::Copy, "Copy"), "copy"),
                (
                    menu::Item::new(Icon::Trash, "Trash").enabled(false),
                    "trash",
                ),
                (menu::Item::choice(true, "Chosen"), "chosen"),
            ] {
                if item.show(ui).clicked() {
                    state.picked.push(name);
                }
            }
        });
    });
    harness.get_by_label("More").click();
    harness.run_steps(3);
    harness
}

#[test]
fn a_menu_item_is_picked_and_the_menu_closes() {
    let mut harness = with_menu();
    harness
        .get_by_role_and_label(Role::MenuItem, "Copy")
        .click();
    harness.run_steps(3);
    assert_eq!(harness.state().picked, ["copy"]);
    assert!(harness.query_by_label("Copy").is_none(), "it closed");
}

#[test]
fn a_disabled_menu_item_does_nothing_and_shows_no_pointer() {
    let mut harness = with_menu();
    harness.get_by_label("Copy").hover();
    harness.run_steps(2);
    assert_eq!(cursor(&harness), CursorIcon::PointingHand);
    harness.get_by_label("Trash").hover();
    harness.run_steps(2);
    assert_eq!(cursor(&harness), CursorIcon::Default);
    harness.get_by_label("Trash").click();
    harness.run_steps(2);
    assert!(harness.state().picked.is_empty());
}

fn with_search(text: &str) -> Harness<'static, String> {
    harness(text.to_owned(), |ui, text: &mut String| {
        let field = widgets::search_input(ui, text, "Search apps", 240.0);
        ui.data_mut(|d| d.insert_temp(egui::Id::unique("field"), field.rect));
    })
}

#[test]
fn a_search_is_typed_and_cleared() {
    let mut harness = with_search("");
    assert!(harness.query_by_label("Clear the search").is_none());
    harness.get_by_label("Search apps").click();
    harness.run_steps(2);
    harness.get_by_label("Search apps").type_text("doc");
    harness.run_steps(2);
    assert_eq!(harness.state(), "doc");
    harness.get_by_label("Clear the search").click();
    harness.run_steps(2);
    assert_eq!(harness.state(), "");
    assert!(harness.get_by_label("Search apps").is_focused());
}

#[test]
fn search_text_is_one_line_tall_so_it_sits_in_the_middle_of_its_field() {
    for text in ["", "docker"] {
        let harness = with_search(text);
        let rect: egui::Rect = harness
            .ctx
            .data(|d| d.get_temp(egui::Id::unique("field")))
            .unwrap();
        let line = harness
            .ctx
            .fonts_mut(|fonts| fonts.row_height(&theme::text::body()));
        // Any taller and the text, drawn from the top, would sit too high.
        assert!((rect.height() - line).abs() <= 1.0, "{rect:?} for {line}");
    }
}
