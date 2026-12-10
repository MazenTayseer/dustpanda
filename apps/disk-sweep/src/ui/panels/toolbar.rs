//! The bar above the results: back and up, where you are, the map style, rescan, scan
//! (with a menu of other places) and settings.

use crate::scan::{NodeId, Tree};
use crate::ui::panels::places_menu;
use crate::ui::views::{MapView, View};
use crate::ui::widgets;
use crate::ui::widgets::icons::Icon;
use crate::ui::{Action, Places, RecentScan, file_name, theme};
use eframe::egui::{self, Align, Layout, RectAlign, RichText, Sense, Ui};

/// The bar above the results.
pub fn show(
    ui: &mut Ui,
    tree: &Tree,
    view: &View,
    scanning: bool,
    places: &Places,
    recent: &[RecentScan],
    actions: &mut Vec<Action>,
) {
    let p = theme::palette(ui.ctx());
    ui.spacing_mut().item_spacing.x = 2.0;
    if widgets::icon_button(ui, Icon::Back, "Back", false, view.can_go_back()).clicked() {
        actions.push(Action::Back);
    }
    if widgets::icon_button(
        ui,
        Icon::Up,
        "Up one folder (Esc)",
        false,
        view.zoom != Tree::ROOT,
    )
    .clicked()
    {
        actions.push(Action::ZoomOut);
    }
    ui.add_space(10.0);

    // Where the map is: click a part to go back up to it. Long paths keep the first part and the last few.
    let chain = tree.ancestors(view.zoom);
    let shown: Vec<Option<NodeId>> = if chain.len() > 5 {
        [
            vec![Some(chain[0]), None],
            chain[chain.len() - 3..]
                .iter()
                .map(|&id| Some(id))
                .collect(),
        ]
        .concat()
    } else {
        chain.iter().map(|&id| Some(id)).collect()
    };
    for (i, id) in shown.iter().enumerate() {
        if i > 0 {
            ui.label(RichText::new("/").color(p.text_faint));
        }
        let Some(id) = *id else {
            ui.label(RichText::new("…").color(p.text_faint));
            continue;
        };
        let name = if id == Tree::ROOT {
            file_name(&tree.root_path)
        } else {
            tree.name(id)
        };
        if i == shown.len() - 1 {
            ui.label(RichText::new(name).font(theme::medium(13.0)));
        } else if ui
            .add(egui::Label::new(RichText::new(name).color(p.text_muted)).sense(Sense::click()))
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            actions.push(Action::ShowInMap(id));
        }
    }

    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.add_space(12.0);
        ui.spacing_mut().item_spacing.x = 10.0;
        settings_button(ui, actions);
        let (scan, more) =
            widgets::split_button(ui, "Scan Folder…", "Scan another place", !scanning);
        if scan.clicked() {
            actions.push(Action::ChooseFolder);
        }
        egui::Popup::menu(&more)
            .align(RectAlign::BOTTOM_END)
            .gap(6.0)
            .show(|ui| places_menu::show(ui, places, recent, Some(&tree.root_path), actions));
        let can_rescan = !scanning && !tree.node(view.zoom).flags.other_volume;
        if widgets::icon_button(ui, Icon::Rescan, "Rescan this folder", true, can_rescan).clicked()
        {
            actions.push(Action::Rescan(view.zoom));
        }
        let options = [
            (MapView::Treemap, "Treemap"),
            (MapView::Sunburst, "Sunburst"),
        ];
        if let Some(map) = widgets::segmented(ui, view.map, &options, None) {
            actions.push(Action::SetMap(map));
        }
    });
}

/// The gear at the right end of the bar. ⌘, opens the same settings.
pub fn settings_button(ui: &mut Ui, actions: &mut Vec<Action>) {
    if widgets::icon_button(ui, Icon::Settings, "Settings (⌘,)", false, true).clicked() {
        actions.push(Action::ShowSettings);
    }
}
