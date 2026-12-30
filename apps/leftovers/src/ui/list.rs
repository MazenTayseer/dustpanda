//! The app panel: Installed and Already removed, the search field, "Choose all", then the
//! apps (installed ones oldest first, removed ones largest first; each with a tick box, its
//! tile, how long unopened and its age color) and, under an open one, its pieces. Under
//! the list: the details strip for what is selected.

use super::screen::{Action, Selected, Shown};
use crate::find::{Domain, Kind as PieceKind};
use crate::inventory::{Entry, Piece, Tab};
use eframe::egui::{self, Align2, Rect, RichText, Sense, Ui, pos2, vec2};
use kit::shortcuts::{self, Shortcut};
use kit::theme::space;
use kit::widgets::{self, Kind, ListKey, Tick};
use kit::{format, theme};
use sweep::scan::NodeId;

const ROW_HEIGHT: f32 = 29.0;
const INDENT: f32 = 18.0;

/// One line of the list.
enum Row<'a> {
    App(&'a Entry),
    Piece(&'a Entry, Piece),
}

pub fn list(ui: &mut Ui, shown: &Shown, actions: &mut Vec<Action>) {
    toolbar(ui, shown, actions);
    let mut rows = Vec::new();
    for entry in shown.apps() {
        rows.push(Row::App(entry));
        if entry
            .anchor()
            .is_some_and(|a| shown.view.expanded.contains(&a))
        {
            rows.extend(entry.pieces.iter().map(|&p| Row::Piece(entry, p)));
        }
    }
    let selected = rows.iter().position(|row| match row {
        Row::App(entry) => {
            entry.anchor().is_some() && shown.view.selected == entry.anchor().map(Selected::App)
        }
        Row::Piece(_, piece) => shown.view.selected == Some(Selected::Piece(piece.id)),
    });
    let list = widgets::List {
        id: "apps",
        row_height: ROW_HEIGHT,
        count: rows.len(),
        selected,
        reveal: false,
    };
    let key = list.show(
        ui,
        |_| true,
        |ui, index| match rows[index] {
            Row::App(entry) => app_row(ui, shown, entry, actions),
            Row::Piece(entry, piece) => piece_row(ui, shown, entry, piece, actions),
        },
    );
    if let Some(key) = key {
        on_key(key, shown, &rows, selected, actions);
    }
}

/// Does what a key asked of the list.
fn on_key(
    key: ListKey,
    shown: &Shown,
    rows: &[Row],
    selected: Option<usize>,
    actions: &mut Vec<Action>,
) {
    let select = |index: usize| {
        let selected = match rows.get(index)? {
            Row::App(entry) => Selected::App(entry.anchor()?),
            Row::Piece(_, piece) => Selected::Piece(piece.id),
        };
        Some(Action::Select(selected))
    };
    if let ListKey::Select(index) = key {
        actions.extend(select(index));
        return;
    }
    let Some(index) = selected else { return };
    match &rows[index] {
        Row::App(entry) => {
            let Some(anchor) = entry.anchor() else { return };
            let open = shown.view.expanded.contains(&anchor);
            match key {
                ListKey::Open if open => actions.extend(select(index + 1)),
                ListKey::Close if !open => {}
                ListKey::Open | ListKey::Close => actions.push(Action::ToggleExpand(anchor)),
                ListKey::Show => actions.push(Action::Open(Some(anchor))),
                ListKey::Tick => actions.push(Action::ToggleCleanup(anchor)),
                ListKey::Select(_) => {}
            }
        }
        Row::Piece(entry, piece) => match key {
            ListKey::Close => {
                actions.extend(entry.anchor().map(|a| Action::Select(Selected::App(a))));
            }
            // The app itself always goes.
            ListKey::Tick if entry.bundle() != Some(piece.id) => {
                actions.push(Action::ToggleLeftOut(piece.id));
            }
            _ => {}
        },
    }
}

/// Installed and Already removed, the search field, then "Choose all".
fn toolbar(ui: &mut Ui, shown: &Shown, actions: &mut Vec<Action>) {
    ui.add_space(space::INSET - 4.0);
    ui.spacing_mut().interact_size.y = 0.0;
    ui.horizontal(|ui| {
        ui.add_space(space::INSET);
        let options = [
            (Tab::Installed, "Installed"),
            (Tab::Removed, "Already removed"),
        ];
        if let Some(tab) = widgets::segmented_small(ui, shown.view.tab, &options) {
            actions.push(Action::SetTab(tab));
        }
    });
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.add_space(space::INSET);
        let width = ui.available_width() - space::INSET;
        let mut text = shown.view.search.clone();
        let field = widgets::search_input(ui, &mut text, "Search apps", width);
        if shortcuts::pressed(ui.ctx(), Shortcut::Find) {
            field.request_focus();
        }
        if text != shown.view.search {
            actions.push(Action::SetSearch(text));
        }
    });
    ui.add_space(6.0);
    choose_all(ui, shown, actions);
}

/// A tick box for every app of the list at once, over the apps' own, and how many that is.
fn choose_all(ui: &mut Ui, shown: &Shown, actions: &mut Vec<Action>) {
    let apps = shown.choosable();
    if apps.is_empty() {
        return;
    }
    let (chosen, others): (Vec<_>, Vec<_>) =
        apps.iter().partition(|id| shown.collected.contains(id));
    let tick = match (chosen.len(), others.len()) {
        (0, _) => Tick::Off,
        (_, 0) => Tick::On,
        _ => Tick::Some,
    };
    let size = vec2(ui.available_width(), ROW_HEIGHT);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let y = rect.center().y;
    let words = widgets::TickWords {
        label: "Choose all",
        tick: "Add every app in this list to Cleanup",
        untick: "Take every app in this list back out of Cleanup",
    };
    let at = pos2(rect.left() + space::INSET + 26.0, y);
    if widgets::tick_box_with_text(ui, at, "choose-all", tick, "Choose all", &words) {
        if tick == Tick::On {
            actions.extend(chosen.into_iter().map(Action::RemoveFromCleanup));
        } else {
            actions.push(Action::AddToCleanup(others));
        }
    }
    let count = egui::Label::new(
        RichText::new(format::plural(apps.len() as u64, "app"))
            .font(theme::text::small())
            .color(shown.palette.text_muted),
    );
    let right = Rect::from_min_max(rect.min, pos2(rect.right() - space::INSET, rect.bottom()));
    let layout = egui::Layout::right_to_left(egui::Align::Center);
    ui.scope_builder(
        egui::UiBuilder::new().max_rect(right).layout(layout),
        |ui| {
            ui.add(count);
        },
    );
}

fn app_row(ui: &mut Ui, shown: &Shown, entry: &Entry, actions: &mut Vec<Action>) {
    let Some(anchor) = entry.anchor() else {
        return;
    };
    let p = shown.palette;
    let open = shown.view.expanded.contains(&anchor);
    let selected = shown.view.selected == Some(Selected::App(anchor));
    let (rect, response) = widgets::list_row(ui, ROW_HEIGHT, selected, &entry.name);
    let painter = ui.painter();
    let y = rect.center().y;
    let x = rect.left() + space::INSET;

    let toggled = widgets::disclosure(ui, pos2(x + 6.0, y), anchor, open, &entry.name);
    let tick = if shown.collected.contains(&anchor) {
        Tick::On
    } else {
        Tick::Off
    };
    let words = widgets::TickWords {
        label: &format!("{} in Cleanup", entry.name),
        tick: "Add to Cleanup",
        untick: "Take back out of Cleanup",
    };
    if widgets::tick_box(ui, pos2(x + 26.0, y), ("app", anchor), tick, &words) {
        actions.push(Action::ToggleCleanup(anchor));
    }
    let tile = Rect::from_center_size(pos2(x + 48.0, y), vec2(18.0, 18.0));
    super::paint_tile(
        painter,
        tile,
        &entry.name,
        shown.is_removed(entry),
        shown.icon(entry),
    );

    let size = painter.text(
        pos2(rect.right() - space::INSET, y),
        Align2::RIGHT_CENTER,
        format::bytes(shown.size(entry)),
        theme::text::small_strong(),
        p.text,
    );
    let mut swatch = Rect::from_center_size(pos2(size.left() - 17.0, y), vec2(10.0, 10.0));
    widgets::paint_swatch(painter, swatch, shown.color(entry), p);
    if shown.suggested.contains(&anchor) {
        swatch = flows::paint_suggested_mark(painter, pos2(swatch.left() - 14.0, y), p);
    }
    let age = match entry.last_used {
        0 => "never".to_string(),
        t => super::short_age(shown.now.saturating_sub(t)),
    };
    let age = painter.text(
        pos2(swatch.left() - 8.0, y),
        Align2::RIGHT_CENTER,
        age,
        theme::text::small(),
        p.text_muted,
    );
    let text_left = tile.right() + 8.0;
    let name = widgets::text_line(
        painter,
        &entry.name,
        theme::text::strong(),
        p.text,
        age.left() - 10.0 - text_left,
    );
    painter.galley(pos2(text_left, y - name.size().y / 2.0), name, p.text);

    flows::helper::ask_menu(&response, || shown.inventory.tree.path(anchor));
    if toggled {
        actions.push(Action::ToggleExpand(anchor));
    } else if widgets::command_clicked(&response) {
        actions.push(Action::ToggleCleanup(anchor));
    } else if response.double_clicked() {
        actions.push(Action::Open(Some(anchor)));
    } else if response.clicked() {
        actions.push(Action::Select(Selected::App(anchor)));
    }
}

fn piece_row(ui: &mut Ui, shown: &Shown, entry: &Entry, piece: Piece, actions: &mut Vec<Action>) {
    let p = shown.palette;
    let tree = &shown.inventory.tree;
    let name = tree.name(piece.id);
    let selected = shown.view.selected == Some(Selected::Piece(piece.id));
    let (rect, response) = widgets::list_row(ui, ROW_HEIGHT, selected, &name);
    let painter = ui.painter();
    let y = rect.center().y;
    let x = rect.left() + space::INSET + INDENT;
    let is_bundle = entry.bundle() == Some(piece.id);
    let left_out = shown.left_out.contains(&piece.id);
    let tick = if left_out { Tick::Off } else { Tick::On };
    if is_bundle {
        // The app itself always goes.
        let check = Rect::from_center_size(pos2(x + 26.0, y), vec2(16.0, 16.0));
        widgets::paint_checkbox(painter, check, Tick::On, p);
        painter.rect_filled(check, 3, p.bg.gamma_multiply(0.45));
    } else if widgets::tick_box(
        ui,
        pos2(x + 26.0, y),
        ("piece", piece.id),
        tick,
        &widgets::TickWords {
            label: &format!("Remove {name} with the app"),
            tick: "Remove it with the app",
            untick: "Leave it when the app is removed",
        },
    ) {
        actions.push(Action::ToggleLeftOut(piece.id));
    }
    let ink = if left_out { p.text_faint } else { p.text };
    let size = painter.text(
        pos2(rect.right() - space::INSET, y),
        Align2::RIGHT_CENTER,
        format::bytes(tree.node(piece.id).size),
        theme::text::label(),
        ink,
    );
    let text_left = x + 40.0;
    let label = if is_bundle {
        name.clone()
    } else {
        format!("{} · {}", piece.kind.label(), name)
    };
    let label = widgets::text_line(
        painter,
        &label,
        theme::text::label(),
        ink,
        size.left() - 10.0 - text_left,
    );
    painter.galley(pos2(text_left, y - label.size().y / 2.0), label, ink);
    flows::helper::ask_menu(&response, || tree.path(piece.id));
    if response.clicked() {
        actions.push(Action::Select(Selected::Piece(piece.id)));
    }
}

/// The strip under the list: what is selected, where it is, and what can be done with it.
pub fn details(ui: &mut Ui, shown: &Shown, actions: &mut Vec<Action>) {
    let p = shown.palette;
    let tree = &shown.inventory.tree;
    let side = space::INSET;
    let width = ui.available_width() - 2.0 * side;
    let (rule, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(
        rule.x_range(),
        rule.center().y,
        egui::Stroke::new(1.0, p.border),
    );
    ui.add_space(space::INSET);

    // (the item to show and copy, its name, size, the lines under it, its app)
    let (id, name, size, lines, app): (Option<NodeId>, String, u64, Vec<String>, Option<&Entry>) =
        match shown.view.selected {
            Some(Selected::App(anchor)) => match shown.app(anchor) {
                Some(entry) => (
                    Some(entry.bundle().unwrap_or(anchor)),
                    entry.name.clone(),
                    shown.size(entry),
                    vec![format!(
                        "{} · {}",
                        shown.place_line(entry),
                        shown.used_line(entry)
                    )],
                    Some(entry),
                ),
                None => nothing_selected(shown),
            },
            Some(Selected::Piece(piece)) if tree.contains(piece) => {
                let owner = shown.owner(piece);
                let kind = owner
                    .and_then(|e| e.pieces.iter().find(|x| x.id == piece))
                    .map(|x| (x.kind, x.domain));
                let mut lines = vec![shown.short_path(&tree.path(piece))];
                match (kind, owner) {
                    (Some((PieceKind::App, _)), _) => {
                        lines.push("The app itself. It always goes when the app is removed.".into())
                    }
                    (Some((kind, domain)), Some(owner)) => {
                        let mut line = format!("{} of {}", kind.label(), owner.name);
                        if domain == Domain::System {
                            line.push_str(" · in /Library, asks for your password");
                        }
                        lines.push(line);
                    }
                    _ => {}
                }
                (
                    Some(piece),
                    tree.name(piece),
                    tree.node(piece).size,
                    lines,
                    None,
                )
            }
            _ => nothing_selected(shown),
        };

    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(side as i8, 0))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            widgets::name_and_size(ui, name, size, width);
            for line in lines {
                let is_path = line.starts_with('/') || line.starts_with('~');
                let label = egui::Label::new(
                    RichText::new(line)
                        .font(theme::text::small())
                        .color(p.text_muted),
                );
                ui.add(if is_path {
                    label.truncate()
                } else {
                    label.wrap()
                });
            }
            ui.add_space(10.0);
            if let Some(id) = id {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if widgets::button_sized(ui, kit::frame::REVEAL_LABEL, Kind::Normal, true, 32.0)
                        .clicked()
                    {
                        actions.push(Action::Reveal(id));
                    }
                    if widgets::button_sized(ui, "Copy Path", Kind::Normal, true, 32.0).clicked() {
                        actions.push(Action::CopyPath(id));
                    }
                });
            }
            if let Some(anchor) = app.and_then(Entry::anchor) {
                ui.add_space(8.0);
                let (label, kind) = if shown.collected.contains(&anchor) {
                    ("Remove from Cleanup", Kind::AccentOutline)
                } else {
                    ("Add to Cleanup", Kind::Primary)
                };
                if widgets::button_wide(ui, label, kind, true, width).clicked() {
                    actions.push(Action::ToggleCleanup(anchor));
                }
            }
        });
    ui.add_space(space::INSET);
}

/// What the strip says with nothing selected: the list shown, and how to go on.
fn nothing_selected<'a>(
    shown: &Shown<'a>,
) -> (Option<NodeId>, String, u64, Vec<String>, Option<&'a Entry>) {
    let tree = &shown.inventory.tree;
    let apps = shown.inventory.list(shown.view.tab);
    let total = apps.iter().map(|e| e.size(tree)).sum();
    let (name, line) = match shown.view.tab {
        Tab::Installed => (
            "Your apps",
            "Pick an app to see what it keeps. Double-click it to take it apart.",
        ),
        Tab::Removed => (
            "Already removed",
            "Files apps you removed left in your Library. Nothing uses them now.",
        ),
    };
    (None, name.to_string(), total, vec![line.to_string()], None)
}
