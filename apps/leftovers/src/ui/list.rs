//! The app panel: Installed and Already removed, the search field, then the apps oldest
//! first (each with a tick box, its tile, how long unopened and its age color) and, under
//! an open one, its pieces. Under the list: the details strip for what is selected.

use super::app::{Action, Selected, Shown};
use crate::find::{Domain, Kind as PieceKind};
use crate::inventory::{Entry, Piece, Tab};
use eframe::egui::{self, Align2, Color32, Rect, RichText, Sense, Ui, pos2, vec2};
use kit::widgets::icons::{self, Icon};
use kit::widgets::{self, Kind, Tick};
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
    egui::ScrollArea::vertical().auto_shrink(false).show_rows(
        ui,
        ROW_HEIGHT,
        rows.len(),
        |ui, range| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for row in &rows[range] {
                match row {
                    Row::App(entry) => app_row(ui, shown, entry, actions),
                    Row::Piece(entry, piece) => piece_row(ui, shown, entry, *piece, actions),
                }
            }
        },
    );
}

/// Installed and Already removed, then the search field.
fn toolbar(ui: &mut Ui, shown: &Shown, actions: &mut Vec<Action>) {
    let p = shown.palette;
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.add_space(12.0);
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
        ui.add_space(12.0);
        let width = ui.available_width() - 12.0;
        let mut text = shown.view.search.clone();
        let (field, _) = ui.allocate_exact_size(vec2(width, 32.0), Sense::hover());
        ui.painter().rect_filled(field, p.r_control, p.sunk);
        let clear = Rect::from_center_size(
            pos2(field.right() - 16.0, field.center().y),
            vec2(24.0, 24.0),
        );
        let edit = Rect::from_min_max(
            pos2(field.left() + 10.0, field.top()),
            pos2(clear.left() - 4.0, field.bottom()),
        );
        let response = ui.put(
            edit,
            egui::TextEdit::singleline(&mut text)
                .hint_text("Search apps")
                .font(theme::regular(14.0))
                .frame(egui::Frame::NONE)
                .align(egui::Align2::LEFT_CENTER)
                .margin(egui::Margin::ZERO),
        );
        if !text.is_empty() {
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(clear));
            if widgets::icon_button(&mut child, Icon::Close, "Clear the search", false, true)
                .clicked()
            {
                text.clear();
                response.request_focus();
            }
        }
        if text != shown.view.search {
            actions.push(Action::SetSearch(text));
        }
    });
    ui.add_space(6.0);
}

fn app_row(ui: &mut Ui, shown: &Shown, entry: &Entry, actions: &mut Vec<Action>) {
    let Some(anchor) = entry.anchor() else {
        return;
    };
    let p = shown.palette;
    let open = shown.view.expanded.contains(&anchor);
    let selected = shown.view.selected == Some(Selected::App(anchor));
    let (rect, response) = row_frame(ui, selected, &entry.name);
    let painter = ui.painter();
    let y = rect.center().y;
    let x = rect.left() + 14.0;

    let chevron = Rect::from_center_size(pos2(x + 6.0, y), vec2(18.0, 18.0));
    let chevron_hit = ui
        .interact(
            chevron,
            ui.scope_id().with(("open", anchor)),
            Sense::click(),
        )
        .on_hover_text(if open {
            "Hide what it keeps"
        } else {
            "Show what it keeps"
        });
    icons::paint(
        painter,
        chevron.shrink(3.0),
        if open {
            Icon::ChevronOpen
        } else {
            Icon::Chevron
        },
        if chevron_hit.hovered() {
            p.text
        } else {
            p.text_muted
        },
    );
    let tick = if shown.collected.contains(&anchor) {
        Tick::On
    } else {
        Tick::Off
    };
    if checkbox(
        ui,
        pos2(x + 26.0, y),
        ("app", anchor),
        tick,
        &format!("{} in Cleanup", entry.name),
        "Add to Cleanup",
        "Take back out of Cleanup",
    ) {
        actions.push(Action::ToggleCleanup(anchor));
    }
    let tile = Rect::from_center_size(pos2(x + 48.0, y), vec2(18.0, 18.0));
    super::paint_tile(painter, tile, &entry.name, shown.is_removed(entry));

    let size = painter.text(
        pos2(rect.right() - 14.0, y),
        Align2::RIGHT_CENTER,
        format::bytes(shown.size(entry)),
        theme::semibold(13.0),
        p.text,
    );
    let swatch = Rect::from_center_size(pos2(size.left() - 17.0, y), vec2(10.0, 10.0));
    widgets::paint_swatch(painter, swatch, shown.color(entry), p);
    let age = match entry.last_used {
        0 => "never".to_string(),
        t => super::short_age(shown.now.saturating_sub(t)),
    };
    let age = painter.text(
        pos2(swatch.left() - 8.0, y),
        Align2::RIGHT_CENTER,
        age,
        theme::regular(13.0),
        p.text_muted,
    );
    let text_left = tile.right() + 8.0;
    let name = widgets::text_line(
        painter,
        &entry.name,
        theme::semibold(14.0),
        p.text,
        age.left() - 10.0 - text_left,
    );
    painter.galley(pos2(text_left, y - name.size().y / 2.0), name, p.text);

    if chevron_hit.clicked() {
        actions.push(Action::ToggleExpand(anchor));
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
    let (rect, response) = row_frame(ui, selected, &name);
    let painter = ui.painter();
    let y = rect.center().y;
    let x = rect.left() + 14.0 + INDENT;
    let is_bundle = entry.bundle() == Some(piece.id);
    let left_out = shown.left_out.contains(&piece.id);
    let tick = if left_out { Tick::Off } else { Tick::On };
    if is_bundle {
        // The app itself always goes.
        let check = Rect::from_center_size(pos2(x + 26.0, y), vec2(16.0, 16.0));
        widgets::paint_checkbox(painter, check, Tick::On, p);
        painter.rect_filled(check, 3, p.bg.gamma_multiply(0.45));
    } else if checkbox(
        ui,
        pos2(x + 26.0, y),
        ("piece", piece.id),
        tick,
        &format!("Remove {name} with the app"),
        "Remove it with the app",
        "Leave it when the app is removed",
    ) {
        actions.push(Action::ToggleLeftOut(piece.id));
    }
    let ink = if left_out { p.text_faint } else { p.text };
    let size = painter.text(
        pos2(rect.right() - 14.0, y),
        Align2::RIGHT_CENTER,
        format::bytes(tree.node(piece.id).size),
        theme::medium(13.0),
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
        theme::medium(13.0),
        ink,
        size.left() - 10.0 - text_left,
    );
    painter.galley(pos2(text_left, y - label.size().y / 2.0), label, ink);
    if response.clicked() {
        actions.push(Action::Select(Selected::Piece(piece.id)));
    }
}

/// A row's space, its hover and selection fill; clicking it selects.
fn row_frame(ui: &mut Ui, selected: bool, label: &str) -> (Rect, egui::Response) {
    let p = theme::palette(ui.ctx());
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), Sense::click());
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::Role::ListItem, true, selected, label));
    let fill = if selected {
        p.selection
    } else if response.hovered() {
        p.hover
    } else {
        Color32::TRANSPARENT
    };
    ui.painter()
        .rect_filled(rect.shrink2(vec2(8.0, 0.0)), p.r_control, fill);
    (rect, response)
}

/// A tick box centered on `at`. Returns whether it was clicked.
fn checkbox(
    ui: &Ui,
    at: egui::Pos2,
    id: impl std::hash::Hash + std::fmt::Debug,
    tick: Tick,
    label: &str,
    tick_hint: &str,
    untick_hint: &str,
) -> bool {
    let p = theme::palette(ui.ctx());
    let rect = Rect::from_center_size(at, vec2(16.0, 16.0));
    let on = tick == Tick::On;
    let hint = if on { untick_hint } else { tick_hint };
    let response = ui
        .interact(rect.expand(4.0), ui.scope_id().with(id), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(hint);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, label));
    widgets::paint_checkbox(ui.painter(), rect, tick, p);
    response.clicked()
}

/// The strip under the list: what is selected, where it is, and what can be done with it.
pub fn details(ui: &mut Ui, shown: &Shown, actions: &mut Vec<Action>) {
    let p = shown.palette;
    let tree = &shown.inventory.tree;
    let side = 14.0;
    let width = ui.available_width() - 2.0 * side;
    let (rule, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(
        rule.x_range(),
        rule.center().y,
        egui::Stroke::new(1.0, p.border),
    );
    ui.add_space(12.0);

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
            ui.horizontal(|ui| {
                ui.set_width(width);
                let size_text = format::bytes(size);
                let size_width = ui
                    .painter()
                    .layout_no_wrap(size_text.clone(), theme::bold(16.0), p.text)
                    .size()
                    .x;
                ui.scope(|ui| {
                    ui.set_max_width(width - size_width - 12.0);
                    ui.add(
                        egui::Label::new(RichText::new(name).font(theme::bold(16.0))).truncate(),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(size_text).font(theme::bold(16.0)));
                });
            });
            for line in lines {
                let is_path = line.starts_with('/') || line.starts_with('~');
                let label = egui::Label::new(
                    RichText::new(line)
                        .font(theme::regular(13.0))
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
    ui.add_space(14.0);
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
