//! The bar above the results: back and forward, where you are, the map style, rescan,
//! scan (with a menu of other places) and settings.

use crate::ui::panels::places_menu;
use crate::ui::views::{MapView, View};
use crate::ui::widgets::icons::Icon;
use crate::ui::widgets::{self, Nav};
use crate::ui::{Action, Places, RecentScan, file_name};
use eframe::egui::{Align, Layout, RectAlign, Ui};
use kit::theme::space;
use sweep::scan::{Session, Tree};

/// Back and forward, at the start of a standalone window's bar.
pub fn nav(ui: &mut Ui, view: &View, actions: &mut Vec<Action>) {
    ui.spacing_mut().item_spacing.x = 2.0;
    match widgets::nav_buttons(ui, view.can_go_back(), view.can_go_forward()) {
        Some(Nav::Back) => actions.push(Action::Back),
        Some(Nav::Forward) => actions.push(Action::Forward),
        None => {}
    }
}

/// The bar above the results, after `nav` in a standalone window (nothing before a scan).
pub fn show(
    ui: &mut Ui,
    session: &Session,
    view: &View,
    places: &Places,
    recent: &[RecentScan],
    helper: &mut dyn FnMut(&mut Ui),
    actions: &mut Vec<Action>,
) {
    let Some(tree) = session.tree() else {
        return;
    };
    let scanning = session.is_scanning();
    ui.spacing_mut().item_spacing.x = 2.0;

    // Where the map is: the folders above the scan, then the scan's own folders down to
    // the shown one. Click one of the scan's folders to go back up to it.
    let chain = tree.ancestors(view.zoom);
    let mut parts = tree
        .root_path
        .parent()
        .map(|parent| widgets::path_parts(parent, &disk_name(places)))
        .unwrap_or_default();
    let above = parts.len();
    parts.extend(chain.iter().map(|&id| {
        let name = if id == Tree::ROOT {
            file_name(&tree.root_path)
        } else {
            tree.name(id)
        };
        (name, true)
    }));
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.add_space(space::INSET - space::ICON_BUTTON_SLACK);
        ui.spacing_mut().item_spacing.x = 10.0;
        settings_button(ui, actions);
        helper(ui);
        let (scan, more) =
            widgets::split_button(ui, "Scan Folder…", "Scan another place", !scanning);
        if scan.clicked() {
            actions.push(Action::ChooseFolder);
        }
        widgets::menu::dropdown(&more, RectAlign::BOTTOM_END, 280.0, |ui| {
            places_menu::show(ui, places, recent, Some(&tree.root_path), actions)
        });
        let can_rescan = !scanning && !tree.node(view.zoom).flags.other_volume;
        if widgets::icon_button(ui, Icon::Rescan, "Rescan this folder", false, can_rescan).clicked()
        {
            actions.push(Action::Rescan(view.zoom));
        }
        let options = [(MapView::Treemap, "Map"), (MapView::Sunburst, "Sunburst")];
        if let Some(map) = widgets::segmented(ui, view.map, &options, None) {
            actions.push(Action::SetMap(map));
        }
        // The path takes what is left, on the left.
        ui.add_space(12.0);
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            if let Some(i) = widgets::breadcrumbs(ui, &parts) {
                actions.push(Action::ShowInMap(chain[i - above]));
            }
        });
    });
}

/// The gear at the right end of the bar. ⌘, opens the same settings.
pub fn settings_button(ui: &mut Ui, actions: &mut Vec<Action>) {
    if widgets::settings_button(ui).clicked() {
        actions.push(Action::ShowSettings);
    }
}

/// The path while a scan runs: the folder being scanned and the folders above it.
/// The scanned path while a new scan runs, where it will be once there are results (past
/// back and forward when `nav`).
pub fn path(ui: &mut Ui, places: &Places, path: &std::path::Path, nav: bool) {
    if nav {
        ui.add_space(70.0);
    }
    widgets::breadcrumbs(ui, &widgets::path_parts(path, &disk_name(places)));
}

/// The startup disk's name (Macintosh HD), for "/" in paths.
fn disk_name(places: &Places) -> String {
    places
        .volumes
        .iter()
        .find(|v| v.mount_point == "/")
        .map_or_else(|| "/".to_string(), |v| v.name.clone())
}
