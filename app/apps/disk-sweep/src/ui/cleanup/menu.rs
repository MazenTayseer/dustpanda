//! The right-click menu for an item, in the list or the map.

use crate::ui::{Action, REVEAL_LABEL, Scan, theme};
use eframe::egui::{self, RichText, Ui};
use sweep::scan::{NodeId, NodeKind, Tree};

/// The right-click menu for an item, in the list or the map.
pub fn context_menu(response: &egui::Response, scan: Scan, id: NodeId, actions: &mut Vec<Action>) {
    let Scan {
        tree,
        collected,
        scanning,
        ..
    } = scan;
    response.context_menu(|ui| {
        let p = theme::palette(ui.ctx());
        ui.set_min_width(210.0);
        let node = tree.node(id);
        let is_dir = node.kind == NodeKind::Dir;
        let is_root = id == Tree::ROOT;
        let mut item = |ui: &mut Ui, label: &str, enabled: bool, danger: bool, action: Action| {
            let text = if danger && enabled {
                RichText::new(label).color(p.danger)
            } else {
                RichText::new(label)
            };
            if ui
                .add_enabled(enabled, egui::Button::new(text).frame(false))
                .clicked()
            {
                actions.push(action);
                ui.close();
            }
        };
        item(ui, REVEAL_LABEL, true, false, Action::Reveal(id));
        item(ui, "Copy Path", true, false, Action::CopyPath(id));
        ui.separator();
        item(ui, "Show in Map", is_dir, false, Action::ShowInMap(id));
        item(
            ui,
            "Rescan This Folder",
            is_dir && !scanning && !node.flags.other_volume,
            false,
            Action::Rescan(id),
        );
        ui.separator();
        let label = if collected.contains(&id) {
            "Remove from Cleanup"
        } else {
            "Add to Cleanup"
        };
        item(ui, label, !is_root, false, Action::ToggleCleanup(id));
        item(
            ui,
            "Move to Trash…",
            !is_root && !scanning,
            false,
            Action::AskToRemove(vec![id]),
        );
        item(
            ui,
            "Delete Permanently…",
            !is_root && !scanning,
            true,
            Action::AskToDelete(vec![id]),
        );
    });
}
