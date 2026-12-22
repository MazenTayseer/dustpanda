//! The right-click menu for an item, in the list or the map.

use crate::ui::widgets::COMMAND_CLICK;
use crate::ui::widgets::icons::Icon;
use crate::ui::widgets::menu::{self, Item};
use crate::ui::{Action, REVEAL_LABEL, Scan};
use eframe::egui::{self, Ui};
use sweep::scan::{NodeId, NodeKind, Tree};

/// The right-click menu for an item, in the list or the map.
pub fn context_menu(response: &egui::Response, scan: Scan, id: NodeId, actions: &mut Vec<Action>) {
    let Scan {
        tree,
        collected,
        scanning,
        ..
    } = scan;
    menu::context(response, |ui| {
        let node = tree.node(id);
        let is_dir = node.kind == NodeKind::Dir;
        let is_root = id == Tree::ROOT;
        if node.flags.hidden_space {
            let see = Item::new(Icon::Search, "See What’s in It");
            if see.show(ui).clicked() {
                actions.push(Action::ShowHiddenSpace);
                ui.close();
            }
            return;
        }
        let mut item = |ui: &mut Ui, item: Item, action: Action| {
            if item.show(ui).clicked() {
                actions.push(action);
                ui.close();
            }
        };
        item(
            ui,
            Item::new(Icon::Reveal, REVEAL_LABEL),
            Action::Reveal(id),
        );
        item(ui, Item::new(Icon::Copy, "Copy Path"), Action::CopyPath(id));
        flows::helper::ask_menu_item(ui, || tree.path(id));
        menu::separator(ui);
        item(
            ui,
            Item::new(Icon::Map, "Show in Map").enabled(is_dir),
            Action::ShowInMap(id),
        );
        item(
            ui,
            Item::new(Icon::Rescan, "Rescan This Folder")
                .enabled(is_dir && !scanning && !node.flags.other_volume),
            Action::Rescan(id),
        );
        menu::separator(ui);
        let toggle = if collected.contains(&id) {
            Item::new(Icon::Dash, "Remove from Cleanup")
        } else {
            Item::new(Icon::Plus, "Add to Cleanup")
        };
        item(
            ui,
            toggle.value(COMMAND_CLICK).enabled(!is_root),
            Action::ToggleCleanup(id),
        );
        let removable = !is_root && !scanning;
        item(
            ui,
            Item::new(Icon::Trash, "Move to Trash…").enabled(removable),
            Action::AskToRemove(vec![id]),
        );
        item(
            ui,
            Item::new(Icon::Delete, "Delete Permanently…")
                .danger()
                .enabled(removable),
            Action::AskToDelete(vec![id]),
        );
    });
}
