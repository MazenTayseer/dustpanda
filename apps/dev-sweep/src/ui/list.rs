//! The folder panel: the sort switch and "Add in Bulk…", then the scanned folder, its
//! projects (each with a tick box, how long untouched and its age color) and, under an
//! open project, its build folders. On the Tool caches side: the tools and their caches.

use super::screen::{Action, Scan, Selected, SortBy};
use crate::report::Tab;
use crate::rules::Section;
use eframe::egui::{self, Align, Align2, Layout, Rect, Sense, Ui, pos2, vec2};
use kit::theme::space;
use kit::widgets::icons::{self, Icon};
use kit::widgets::{self, Kind, ListKey, Tick, menu};
use kit::{format, theme};
use sweep::scan::NodeId;

const ROW_HEIGHT: f32 = 28.0;

/// What the tick box on each row says.
const CLEANUP_TICK: widgets::TickWords = widgets::TickWords {
    label: "In Cleanup",
    tick: "Add to Cleanup",
    untick: "Take back out of Cleanup",
};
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
    let selected = rows.iter().position(|row| match *row {
        Row::Root => scan.view.selected.is_none(),
        Row::Section(_) => false,
        Row::Project(rank) => {
            scan.view.selected == Some(Selected::Project(scan.side().groups[rank].id))
        }
        Row::Folder(index) => {
            scan.view.selected == Some(Selected::Folder(scan.side().findings[index].id))
        }
    });
    let list = widgets::List {
        id: "projects",
        row_height: ROW_HEIGHT,
        count: rows.len(),
        selected,
        reveal: false,
    };
    let selectable = |i: usize| !matches!(rows[i], Row::Section(_));
    let key = list.show(ui, selectable, |ui, index| match rows[index] {
        Row::Root => root_row(ui, scan, actions),
        Row::Section(section) => section_row(ui, scan, section, actions),
        Row::Project(rank) => project_row(ui, scan, rank, actions),
        Row::Folder(index) => folder_row(ui, scan, index, actions),
    });
    if let Some(key) = key {
        on_key(key, scan, &rows, selected, actions);
    }
}

/// Does what a key asked of the list.
fn on_key(
    key: ListKey,
    scan: &Scan,
    rows: &[Row],
    selected: Option<usize>,
    actions: &mut Vec<Action>,
) {
    let side = scan.side();
    let select = |index: usize| match rows.get(index)? {
        Row::Root => Some(Action::SelectRoot),
        Row::Section(_) => None,
        Row::Project(rank) => Some(Action::Select(Selected::Project(side.groups[*rank].id))),
        Row::Folder(i) => Some(Action::Select(Selected::Folder(side.findings[*i].id))),
    };
    if let ListKey::Select(index) = key {
        actions.extend(select(index));
        return;
    }
    let Some(index) = selected else { return };
    match rows[index] {
        Row::Project(rank) => {
            let id = side.groups[rank].id;
            let open = scan.view.expanded.contains(&id);
            match key {
                ListKey::Open if open => actions.extend(select(index + 1)),
                ListKey::Close if !open => actions.push(Action::SelectRoot),
                ListKey::Open | ListKey::Close => actions.push(Action::ToggleExpand(id)),
                ListKey::Show => actions.push(Action::Open(Some(id))),
                // Nothing to tick in a tool that only keeps what is yours.
                ListKey::Tick if !side.ids_of(rank).is_empty() => {
                    actions.push(Action::ToggleCleanup(Selected::Project(id)));
                }
                ListKey::Tick | ListKey::Select(_) => {}
            }
        }
        Row::Folder(i) => {
            let finding = &side.findings[i];
            match key {
                ListKey::Close => {
                    let owner = rows[..index]
                        .iter()
                        .rposition(|row| matches!(row, Row::Project(_)));
                    actions.extend(owner.and_then(select));
                }
                ListKey::Tick if !finding.kept => {
                    actions.push(Action::ToggleCleanup(Selected::Folder(finding.id)));
                }
                _ => {}
            }
        }
        Row::Root | Row::Section(_) => {}
    }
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
        ui.add_space(space::INSET);
        let options = [(SortBy::Age, "Oldest"), (SortBy::Size, "Biggest")];
        if let Some(sort) = widgets::segmented_small(ui, scan.view.sort, &options) {
            actions.push(Action::SetSort(sort));
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_space(space::INSET);
            let enabled = !scan.scanning && !scan.side().findings.is_empty();
            let hint = match scan.view.tab {
                Tab::Projects => "Add the build folders of old projects, or of one kind",
                Tab::Caches => "Add the caches of tools you have not used for a while",
            };
            let button = widgets::button_sized(ui, "Add in Bulk…", Kind::Normal, enabled, 30.0)
                .on_hover_text(hint);
            menu::dropdown(&button, egui::RectAlign::BOTTOM_END, 300.0, |ui| {
                bulk_menu(ui, scan, actions)
            });
        });
    });
}

fn bulk_menu(ui: &mut Ui, scan: &Scan, actions: &mut Vec<Action>) {
    let side = scan.side();
    let mut offer = |ui: &mut Ui, icon: Icon, label: &str, ids: Vec<NodeId>| {
        let value = if ids.is_empty() {
            "none".to_string()
        } else {
            format!("{} · {}", ids.len(), format::bytes(side.size_of(&ids)))
        };
        let item = menu::Item::new(icon, label)
            .value(&value)
            .enabled(!ids.is_empty());
        if item.show(ui).clicked() {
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
        offer(ui, Icon::Clock, label, ids);
    }
    if scan.view.tab == Tab::Caches {
        menu::separator(ui);
        // Not the AI models: they come back only by downloading them again, so each is picked
        // by hand (or by age, above).
        offer(
            ui,
            Icon::Disk,
            "Every cache but AI models",
            side.rebuildable(),
        );
        return;
    }
    let report = scan.report;
    menu::separator(ui);
    menu::heading(ui, "Everything of one kind");
    let mut kinds = report.ecosystems.clone();
    kinds.sort_by_key(|kind| std::cmp::Reverse(kind.1));
    for (kind, ..) in kinds {
        offer(
            ui,
            Icon::Folder,
            &format!("All {}", kind.label()),
            report.projects.of_ecosystem(kind),
        );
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
        Tab::Projects => scan.root_name.to_string(),
        Tab::Caches => "Tool caches".to_string(),
    };
    let selected = scan.view.selected.is_none();
    let (rect, response) = widgets::list_row(ui, ROW_HEIGHT, selected, &name);
    let painter = ui.painter();
    let y = rect.center().y;
    let x = rect.left() + space::INSET;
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
        pos2(rect.right() - space::INSET, y),
        Align2::RIGHT_CENTER,
        format::bytes(scan.side().total),
        theme::text::small_strong(),
        p.text,
    );
    let name = widgets::text_line(
        painter,
        &name,
        theme::text::strong(),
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
    let x = rect.left() + space::INSET + INDENT;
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
        pos2(rect.right() - space::INSET, y),
        Align2::RIGHT_CENTER,
        format::bytes(scan.side().section_size(section)),
        theme::text::caption_strong(),
        ink,
    );
    let name = widgets::text_line(
        painter,
        label,
        theme::text::caption_strong(),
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
    let (rect, response) = widgets::list_row(ui, ROW_HEIGHT, selected, &name);
    let painter = ui.painter();
    let y = rect.center().y;
    let x = rect.left() + space::INSET + INDENT;

    let toggled = widgets::disclosure(ui, pos2(x + 6.0, y), project.id, open, &name);
    if all_kept {
        lock(painter, pos2(x + 26.0, y), p);
    } else if widgets::tick_box(
        ui,
        pos2(x + 26.0, y),
        ("project", project.id),
        tick,
        &CLEANUP_TICK,
    ) {
        actions.push(Action::ToggleCleanup(Selected::Project(project.id)));
    }

    // The size, the age color and how long untouched on the right.
    let size = painter.text(
        pos2(rect.right() - space::INSET, y),
        Align2::RIGHT_CENTER,
        format::bytes(if all_kept { project.kept } else { project.size }),
        theme::text::small_strong(),
        if all_kept { p.text_muted } else { p.text },
    );
    let swatch = Rect::from_center_size(pos2(size.left() - 17.0, y), vec2(10.0, 10.0));
    widgets::paint_swatch(painter, swatch, scan.group_color(rank), p);
    let mut swatch = swatch;
    if clearable.iter().any(|id| scan.suggested.contains(id)) {
        swatch = flows::paint_suggested_mark(painter, pos2(swatch.left() - 14.0, y), p);
    }
    let age = match project.last_touched {
        0 => "?".to_string(),
        t => short_age(scan.now.saturating_sub(t)),
    };
    let age = painter.text(
        pos2(swatch.left() - 8.0, y),
        Align2::RIGHT_CENTER,
        age,
        theme::text::small(),
        p.text_muted,
    );
    let text_left = x + 40.0;
    let name = widgets::text_line(
        painter,
        &name,
        theme::text::strong(),
        p.text,
        age.left() - 10.0 - text_left,
    );
    painter.galley(pos2(text_left, y - name.size().y / 2.0), name, p.text);

    flows::helper::ask_menu(&response, || scan.tree.path(project.id));
    if toggled {
        actions.push(Action::ToggleExpand(project.id));
    } else if widgets::command_clicked(&response) && !all_kept {
        actions.push(Action::ToggleCleanup(Selected::Project(project.id)));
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
    let (rect, response) = widgets::list_row(ui, ROW_HEIGHT, selected, &name);
    let painter = ui.painter();
    let y = rect.center().y;
    let x = rect.left() + space::INSET + 2.0 * INDENT;
    let tick = if scan.collected.contains(&finding.id) {
        Tick::On
    } else {
        Tick::Off
    };
    // What is kept shows a lock, and can't be ticked.
    let ink = if finding.kept { p.text_muted } else { p.text };
    if finding.kept {
        lock(painter, pos2(x + 26.0, y), p);
    } else if widgets::tick_box(
        ui,
        pos2(x + 26.0, y),
        ("folder", finding.id),
        tick,
        &CLEANUP_TICK,
    ) {
        actions.push(Action::ToggleCleanup(Selected::Folder(finding.id)));
    }
    let size = painter.text(
        pos2(rect.right() - space::INSET, y),
        Align2::RIGHT_CENTER,
        format::bytes(finding.size),
        theme::text::label(),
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
                theme::text::small(),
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
    if scan.suggested.contains(&finding.id) {
        right = flows::paint_suggested_mark(painter, pos2(right - 18.0, y), p).left();
    }
    let text_left = x + 40.0;
    let name = widgets::text_line(
        painter,
        &name,
        theme::text::row(),
        ink,
        right - 10.0 - text_left,
    );
    painter.galley(pos2(text_left, y - name.size().y / 2.0), name, ink);
    flows::helper::ask_menu(&response, || scan.tree.path(finding.id));
    if widgets::command_clicked(&response) && !finding.kept {
        actions.push(Action::ToggleCleanup(Selected::Folder(finding.id)));
    } else if response.clicked() {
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
