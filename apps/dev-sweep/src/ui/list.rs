//! The folder panel: the sort switch and "Add in Bulk…", then the scanned folder, its
//! projects (each with a tick box, how long untouched and its age color) and, under an
//! open project, its build folders. On the Tool caches side: the tools and their caches.

use super::app::{Action, Scan, Selected, SortBy};
use crate::report::Tab;
use crate::rules::Section;
use eframe::egui::{self, Align, Align2, Color32, Layout, Rect, Sense, Ui, pos2, vec2};
use kit::widgets::icons::{self, Icon};
use kit::widgets::{self, Kind, Tick, menu};
use kit::{format, theme};
use sweep::scan::NodeId;

const ROW_HEIGHT: f32 = 28.0;
const INDENT: f32 = 16.0;
const MONTH: u64 = 30 * 86_400;

/// One line of the list.
enum Row {
    /// The scanned folder.
    Root,
    /// A heading of the Tool caches list, which folds its tools away.
    Section(Section),
    /// A project or tool, by rank.
    Project(usize),
    /// A junk folder, by its index into the side's findings.
    Folder(usize),
}

pub fn list(ui: &mut Ui, scan: &Scan, actions: &mut Vec<Action>) {
    toolbar(ui, scan, actions);
    let rows = rows(scan);
    egui::ScrollArea::vertical().auto_shrink(false).show_rows(
        ui,
        ROW_HEIGHT,
        rows.len(),
        |ui, range| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for row in &rows[range] {
                match *row {
                    Row::Root => root_row(ui, scan, actions),
                    Row::Section(section) => section_row(ui, scan, section, actions),
                    Row::Project(rank) => project_row(ui, scan, rank, actions),
                    Row::Folder(index) => folder_row(ui, scan, index, actions),
                }
            }
        },
    );
}

/// The scanned folder, then the projects in the chosen order, each followed by its
/// build folders when it is open.
fn rows(scan: &Scan) -> Vec<Row> {
    let side = scan.side();
    let mut order: Vec<usize> = (0..side.groups.len()).collect();
    if scan.view.sort == SortBy::Age {
        // Oldest first; unknown ages last.
        order.sort_by_key(|&r| match side.groups[r].last_touched {
            0 => u64::MAX,
            t => t,
        });
    }
    let mut rows = vec![Row::Root];
    let push_group = |rows: &mut Vec<Row>, rank: usize| {
        rows.push(Row::Project(rank));
        let group = &side.groups[rank];
        if scan.view.expanded.contains(&group.id) {
            rows.extend(group.findings.iter().map(|&i| Row::Folder(i)));
        }
    };
    if scan.view.tab == Tab::Caches {
        // Each section that has tools, with its tools under it unless folded.
        for section in Section::ALL {
            let ranks: Vec<usize> = order
                .iter()
                .copied()
                .filter(|&r| side.groups[r].section == Some(section))
                .collect();
            if ranks.is_empty() {
                continue;
            }
            rows.push(Row::Section(section));
            if !scan.view.folded.contains(&section) {
                for rank in ranks {
                    push_group(&mut rows, rank);
                }
            }
        }
    } else {
        for rank in order {
            push_group(&mut rows, rank);
        }
    }
    rows
}

/// The sort switch, and the menu that adds many folders at once.
fn toolbar(ui: &mut Ui, scan: &Scan, actions: &mut Vec<Action>) {
    ui.horizontal(|ui| {
        ui.set_height(48.0);
        ui.add_space(12.0);
        let options = [(SortBy::Age, "Oldest"), (SortBy::Size, "Biggest")];
        if let Some(sort) = widgets::segmented_small(ui, scan.view.sort, &options) {
            actions.push(Action::SetSort(sort));
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_space(12.0);
            let enabled = !scan.scanning && !scan.side().findings.is_empty();
            let hint = match scan.view.tab {
                Tab::Projects => "Add the build folders of old projects, or of one kind",
                Tab::Caches => "Add the caches of tools you have not used for a while",
            };
            let button = widgets::button_sized(ui, "Add in Bulk…", Kind::Normal, enabled, 30.0)
                .on_hover_text(hint);
            egui::Popup::menu(&button)
                .align(egui::RectAlign::BOTTOM_END)
                .gap(6.0)
                .show(|ui| bulk_menu(ui, scan, actions));
        });
    });
}

fn bulk_menu(ui: &mut Ui, scan: &Scan, actions: &mut Vec<Action>) {
    ui.set_width(300.0);
    ui.spacing_mut().item_spacing.y = 0.0;
    let side = scan.side();
    let mut offer = |ui: &mut Ui, label: &str, ids: Vec<NodeId>| {
        let value = if ids.is_empty() {
            "none".to_string()
        } else {
            format!("{} · {}", ids.len(), format::bytes(side.size_of(&ids)))
        };
        if bulk_row(ui, scan, label, &value, !ids.is_empty()).clicked() {
            actions.push(Action::Add(ids));
            ui.close();
        }
    };

    menu::heading(
        ui,
        match scan.view.tab {
            Tab::Projects => "Projects untouched for",
            Tab::Caches => "Tools unused for",
        },
    );
    for (months, label) in [
        (1, "A month or more"),
        (3, "3 months or more"),
        (6, "6 months or more"),
        (12, "A year or more"),
    ] {
        let ids = side.untouched_for(months * MONTH, scan.now);
        offer(ui, label, ids);
    }
    if scan.view.tab == Tab::Caches {
        ui.add_space(6.0);
        ui.separator();
        ui.add_space(2.0);
        // Not the AI models: they come back only by downloading them again, so each is picked
        // by hand (or by age, above).
        offer(ui, "Every cache but AI models", side.rebuildable());
        return;
    }
    let report = scan.report;
    ui.add_space(6.0);
    ui.separator();
    ui.add_space(2.0);
    menu::heading(ui, "Everything of one kind");
    let mut kinds = report.ecosystems.clone();
    kinds.sort_by_key(|kind| std::cmp::Reverse(kind.1));
    for (kind, ..) in kinds {
        offer(
            ui,
            &format!("All {}", kind.label()),
            report.projects.of_ecosystem(kind),
        );
    }
}

/// A menu item: the label, and what it adds on the right.
fn bulk_row(ui: &mut Ui, scan: &Scan, label: &str, value: &str, enabled: bool) -> egui::Response {
    let p = scan.palette;
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), sense);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::MenuItem, enabled, label));
    let painter = ui.painter();
    if response.hovered() && enabled {
        painter.rect_filled(rect, p.r_control, p.hover);
    }
    let y = rect.center().y;
    let ink = if enabled { p.text } else { p.text_faint };
    painter.text(
        pos2(rect.left() + 10.0, y),
        Align2::LEFT_CENTER,
        label,
        theme::medium(14.0),
        ink,
    );
    painter.text(
        pos2(rect.right() - 10.0, y),
        Align2::RIGHT_CENTER,
        value,
        theme::medium(13.0),
        if enabled { p.text_muted } else { p.text_faint },
    );
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

/// How long ago, in a few letters: "today", "2 days", "3 wk", "11 mo", "2 yr".
pub fn short_age(seconds: u64) -> String {
    let days = seconds / 86_400;
    match days {
        0 => "today".into(),
        1 => "1 day".into(),
        2..=13 => format!("{days} days"),
        14..=59 => format!("{} wk", days / 7),
        60..=364 => format!("{} mo", days / 30),
        _ => format!("{} yr", days / 365),
    }
}

fn root_row(ui: &mut Ui, scan: &Scan, actions: &mut Vec<Action>) {
    let p = scan.palette;
    let name = match scan.view.tab {
        Tab::Projects => super::file_name(&scan.tree.root_path),
        Tab::Caches => "Tool caches".to_string(),
    };
    let selected = scan.view.selected.is_none();
    let (rect, response) = row_frame(ui, selected, &name);
    let painter = ui.painter();
    let y = rect.center().y;
    let x = rect.left() + 14.0;
    icons::paint(
        painter,
        Rect::from_center_size(pos2(x + 6.0, y), vec2(12.0, 12.0)),
        Icon::ChevronOpen,
        p.text_muted,
    );
    icons::paint(
        painter,
        Rect::from_center_size(pos2(x + 26.0, y), vec2(16.0, 16.0)),
        Icon::Folder,
        p.text,
    );
    let size = painter.text(
        pos2(rect.right() - 14.0, y),
        Align2::RIGHT_CENTER,
        format::bytes(scan.side().total),
        theme::semibold(13.0),
        p.text,
    );
    let name = widgets::text_line(
        painter,
        &name,
        theme::semibold(14.0),
        p.text,
        size.left() - x - 50.0,
    );
    painter.galley(pos2(x + 40.0, y - name.size().y / 2.0), name, p.text);
    if response.clicked() {
        actions.push(Action::SelectRoot);
    }
}

/// A heading of the Tool caches list: its name and total; clicking folds it.
fn section_row(ui: &mut Ui, scan: &Scan, section: Section, actions: &mut Vec<Action>) {
    let p = scan.palette;
    let label = section.label();
    let folded = scan.view.folded.contains(&section);
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, !folded, label));
    let response = response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(if folded {
            "Show these tools"
        } else {
            "Fold these tools away"
        });
    let painter = ui.painter();
    let y = rect.center().y + 3.0;
    let x = rect.left() + 14.0 + INDENT;
    let ink = if response.hovered() {
        p.text
    } else {
        p.text_muted
    };
    icons::paint(
        painter,
        Rect::from_center_size(pos2(x + 6.0, y), vec2(12.0, 12.0)),
        if folded {
            Icon::Chevron
        } else {
            Icon::ChevronOpen
        },
        ink,
    );
    let size = painter.text(
        pos2(rect.right() - 14.0, y),
        Align2::RIGHT_CENTER,
        format::bytes(scan.side().section_size(section)),
        theme::semibold(12.0),
        ink,
    );
    let name = widgets::text_line(
        painter,
        label.to_uppercase(),
        theme::bold(11.0),
        ink,
        size.left() - 10.0 - (x + 18.0),
    );
    painter.galley(pos2(x + 18.0, y - name.size().y / 2.0), name, ink);
    if response.clicked() {
        actions.push(Action::ToggleSection(section));
    }
}

fn project_row(ui: &mut Ui, scan: &Scan, rank: usize, actions: &mut Vec<Action>) {
    let p = scan.palette;
    let side = scan.side();
    let project = &side.groups[rank];
    let open = scan.view.expanded.contains(&project.id);
    let clearable = side.ids_of(rank);
    let in_cleanup = clearable
        .iter()
        .filter(|id| scan.collected.contains(id))
        .count();
    let tick = match in_cleanup {
        0 => Tick::Off,
        n if n == clearable.len() => Tick::On,
        _ => Tick::Some,
    };
    // A tool with nothing but what is kept shows what it keeps, locked.
    let all_kept = clearable.is_empty() && project.kept > 0;
    let name = scan.group_name(rank);
    let selected = scan.view.selected == Some(Selected::Project(project.id));
    let (rect, response) = row_frame(ui, selected, &name);
    let painter = ui.painter();
    let y = rect.center().y;
    let x = rect.left() + 14.0 + INDENT;

    let chevron = Rect::from_center_size(pos2(x + 6.0, y), vec2(18.0, 18.0));
    let chevron_hit = ui.interact(
        chevron,
        ui.scope_id().with(("open", project.id)),
        Sense::click(),
    );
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
    if all_kept {
        lock(painter, pos2(x + 26.0, y), p);
    } else if checkbox(ui, pos2(x + 26.0, y), ("project", project.id), tick, p) {
        actions.push(Action::ToggleCleanup(Selected::Project(project.id)));
    }

    // The size, the age color and how long untouched on the right.
    let size = painter.text(
        pos2(rect.right() - 14.0, y),
        Align2::RIGHT_CENTER,
        format::bytes(if all_kept { project.kept } else { project.size }),
        theme::semibold(13.0),
        if all_kept { p.text_muted } else { p.text },
    );
    let swatch = Rect::from_center_size(pos2(size.left() - 17.0, y), vec2(10.0, 10.0));
    widgets::paint_swatch(painter, swatch, scan.group_color(rank), p);
    let age = match project.last_touched {
        0 => "?".to_string(),
        t => short_age(scan.now.saturating_sub(t)),
    };
    let age = painter.text(
        pos2(swatch.left() - 8.0, y),
        Align2::RIGHT_CENTER,
        age,
        theme::regular(13.0),
        p.text_muted,
    );
    let text_left = x + 40.0;
    let name = widgets::text_line(
        painter,
        &name,
        theme::semibold(14.0),
        p.text,
        age.left() - 10.0 - text_left,
    );
    painter.galley(pos2(text_left, y - name.size().y / 2.0), name, p.text);

    if chevron_hit.clicked() {
        actions.push(Action::ToggleExpand(project.id));
    } else if response.double_clicked() {
        actions.push(Action::Open(Some(project.id)));
    } else if response.clicked() {
        actions.push(Action::Select(Selected::Project(project.id)));
        if !open {
            actions.push(Action::ToggleExpand(project.id));
        }
    }
}

fn folder_row(ui: &mut Ui, scan: &Scan, index: usize, actions: &mut Vec<Action>) {
    let p = scan.palette;
    let finding = &scan.side().findings[index];
    let name = scan.folder_name(finding.id);
    let selected = scan.view.selected == Some(Selected::Folder(finding.id));
    let (rect, response) = row_frame(ui, selected, &name);
    let painter = ui.painter();
    let y = rect.center().y;
    let x = rect.left() + 14.0 + 2.0 * INDENT;
    let tick = if scan.collected.contains(&finding.id) {
        Tick::On
    } else {
        Tick::Off
    };
    // What is kept shows a lock, and can't be ticked.
    let ink = if finding.kept { p.text_muted } else { p.text };
    if finding.kept {
        lock(painter, pos2(x + 26.0, y), p);
    } else if checkbox(ui, pos2(x + 26.0, y), ("folder", finding.id), tick, p) {
        actions.push(Action::ToggleCleanup(Selected::Folder(finding.id)));
    }
    let size = painter.text(
        pos2(rect.right() - 14.0, y),
        Align2::RIGHT_CENTER,
        format::bytes(finding.size),
        theme::medium(13.0),
        ink,
    );
    // "kept", or a terminal mark for what the tool's own command clears.
    let mut right = size.left();
    if finding.kept {
        right = painter
            .text(
                pos2(right - 10.0, y),
                Align2::RIGHT_CENTER,
                "kept",
                theme::regular(13.0),
                p.text_muted,
            )
            .left();
    } else if scan
        .report
        .tool_item(finding)
        .is_some_and(|i| matches!(i.how, crate::tools::How::Command(_)))
    {
        let mark = Rect::from_center_size(pos2(right - 18.0, y), vec2(13.0, 13.0));
        icons::paint(painter, mark, Icon::Terminal, p.text_muted);
        right = mark.left();
    }
    let text_left = x + 40.0;
    let name = widgets::text_line(
        painter,
        &name,
        theme::medium(14.0),
        ink,
        right - 10.0 - text_left,
    );
    painter.galley(pos2(text_left, y - name.size().y / 2.0), name, ink);
    if response.clicked() {
        actions.push(Action::Select(Selected::Folder(finding.id)));
    }
}

/// The lock that stands where a tick box would, for what is kept.
fn lock(painter: &egui::Painter, at: egui::Pos2, p: &theme::Palette) {
    icons::paint(
        painter,
        Rect::from_center_size(at, vec2(15.0, 15.0)),
        Icon::Lock,
        p.text_muted,
    );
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

/// The Cleanup tick box centered on `at`. Returns whether it was clicked.
fn checkbox(
    ui: &Ui,
    at: egui::Pos2,
    id: impl std::hash::Hash + std::fmt::Debug,
    tick: Tick,
    p: &theme::Palette,
) -> bool {
    let rect = Rect::from_center_size(at, vec2(16.0, 16.0));
    let response = ui
        .interact(rect.expand(4.0), ui.scope_id().with(id), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(match tick {
            Tick::On => "Take back out of Cleanup",
            _ => "Add to Cleanup",
        });
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::CheckBox, true, tick == Tick::On, "In Cleanup")
    });
    widgets::paint_checkbox(ui.painter(), rect, tick, p);
    response.clicked()
}

#[cfg(test)]
mod tests {
    use super::short_age;

    #[test]
    fn ages_are_short() {
        assert_eq!(short_age(100), "today");
        assert_eq!(short_age(3 * 86_400), "3 days");
        assert_eq!(short_age(21 * 86_400), "3 wk");
        assert_eq!(short_age(330 * 86_400), "11 mo");
        assert_eq!(short_age(800 * 86_400), "2 yr");
    }
}
