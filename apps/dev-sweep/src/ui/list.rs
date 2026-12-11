//! The projects and their junk folders as a list, with ways to add many at once, and the
//! strip under it about what is selected.

use super::app::{Action, ColorBy, Scan, Selected, SortBy};
use eframe::egui::{
    self, Align, Align2, Color32, Layout, Rect, RichText, Sense, Stroke, Ui, pos2, vec2,
};
use kit::widgets::icons::{self, Icon};
use kit::widgets::{self, Kind, menu};
use kit::{format, theme};
use sweep::scan::NodeId;

const ROW_HEIGHT: f32 = 30.0;
const SIZE_WIDTH: f32 = 76.0;
const AGE_WIDTH: f32 = 112.0;
const MONTH: u64 = 30 * 86_400;

/// One line of the list.
enum Row {
    /// A project, by rank.
    Project(usize),
    /// A junk folder, by its index into the report's findings.
    Folder(usize),
}

pub fn list(ui: &mut Ui, scan: &Scan, actions: &mut Vec<Action>) {
    let p = scan.palette;
    toolbar(ui, scan, actions);

    // The column headings.
    let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
    let painter = ui.painter();
    let y = head.center().y;
    let heading = |x: f32, align: Align2, text: &str| {
        painter.text(
            pos2(x, y),
            align,
            text,
            theme::condensed(12.0),
            p.text_muted,
        );
    };
    heading(head.left() + 16.0, Align2::LEFT_CENTER, "PROJECT");
    heading(head.right() - 12.0, Align2::RIGHT_CENTER, "SIZE");
    heading(
        head.right() - 12.0 - SIZE_WIDTH - 16.0,
        Align2::RIGHT_CENTER,
        "LAST TOUCHED",
    );
    painter.hline(head.x_range(), head.bottom(), Stroke::new(1.0, p.border));

    let rows = rows(scan);
    egui::ScrollArea::vertical().auto_shrink(false).show_rows(
        ui,
        ROW_HEIGHT,
        rows.len(),
        |ui, range| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for row in &rows[range] {
                match *row {
                    Row::Project(rank) => project_row(ui, scan, rank, actions),
                    Row::Folder(index) => folder_row(ui, scan, index, actions),
                }
            }
        },
    );
}

/// The projects in the chosen order, each followed by its junk folders when it is open.
fn rows(scan: &Scan) -> Vec<Row> {
    let report = scan.report;
    let mut order: Vec<usize> = (0..report.projects.len()).collect();
    if scan.view.sort == SortBy::Age {
        order.sort_by_key(|&r| report.projects[r].last_touched);
    }
    let mut rows = Vec::new();
    for rank in order {
        rows.push(Row::Project(rank));
        let project = &report.projects[rank];
        if scan.view.expanded.contains(&project.id) {
            rows.extend(project.findings.iter().map(|&i| Row::Folder(i)));
        }
    }
    rows
}

/// The sort switch, and the menu that adds many folders at once.
fn toolbar(ui: &mut Ui, scan: &Scan, actions: &mut Vec<Action>) {
    let p = scan.palette;
    ui.horizontal(|ui| {
        ui.set_height(44.0);
        ui.add_space(12.0);
        ui.label(
            RichText::new("Sort")
                .font(theme::regular(12.0))
                .color(p.text_muted),
        );
        let options = [(SortBy::Size, "Biggest"), (SortBy::Age, "Oldest")];
        if let Some(sort) = widgets::segmented_small(ui, scan.view.sort, &options) {
            actions.push(Action::SetSort(sort));
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_space(10.0);
            let button =
                widgets::button_sized(ui, "Add in Bulk…", Kind::Normal, !scan.scanning, 28.0)
                    .on_hover_text("Add every junk folder of old projects, or of one ecosystem");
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
    let report = scan.report;
    let mut offer = |ui: &mut Ui, plate: Option<usize>, label: &str, ids: Vec<NodeId>| {
        let value = if ids.is_empty() {
            "none".to_string()
        } else {
            format!("{} · {}", ids.len(), format::bytes(report.size_of(&ids)))
        };
        if bulk_row(ui, scan, plate, label, &value, !ids.is_empty()).clicked() {
            actions.push(Action::Add(ids));
            ui.close();
        }
    };

    menu::heading(ui, "Projects untouched for");
    for (months, label) in [
        (1, "A month or more"),
        (3, "3 months or more"),
        (6, "6 months or more"),
        (12, "A year or more"),
    ] {
        let ids = report.untouched_for(months * MONTH, scan.now);
        offer(ui, None, label, ids);
    }
    ui.add_space(6.0);
    ui.separator();
    ui.add_space(2.0);
    menu::heading(ui, "Everything of one kind");
    for &(kind, ..) in &report.ecosystems {
        let plate = (scan.view.color_by == ColorBy::Ecosystem).then_some(kind.bin());
        offer(
            ui,
            plate,
            &format!("All {}", kind.label()),
            report.of_ecosystem(kind),
        );
    }
}

/// A menu item: an optional bin plate, the label, and what it adds on the right.
fn bulk_row(
    ui: &mut Ui,
    scan: &Scan,
    plate: Option<usize>,
    label: &str,
    value: &str,
    enabled: bool,
) -> egui::Response {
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
        painter.rect_filled(rect, theme::RADIUS_CONTROL, p.hover);
    }
    let y = rect.center().y;
    let mut x = rect.left() + 8.0;
    if let Some(bin) = plate {
        let r = Rect::from_min_size(pos2(x, y - 8.0), vec2(16.0, 16.0));
        widgets::paint_plate(painter, r, bin, p.data_color(bin), p);
        x += 24.0;
    }
    let ink = if enabled { p.text } else { p.text_faint };
    painter.text(
        pos2(x, y),
        Align2::LEFT_CENTER,
        label,
        theme::medium(13.0),
        ink,
    );
    painter.text(
        pos2(rect.right() - 8.0, y),
        Align2::RIGHT_CENTER,
        value,
        theme::mono(11.0),
        if enabled { p.text_muted } else { p.text_faint },
    );
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

/// How much of a set of folders is gathered: none, some, or all.
#[derive(PartialEq)]
enum Gathered {
    None,
    Some,
    All,
}

fn project_row(ui: &mut Ui, scan: &Scan, rank: usize, actions: &mut Vec<Action>) {
    let p = scan.palette;
    let report = scan.report;
    let project = &report.projects[rank];
    let open = scan.view.expanded.contains(&project.id);
    let gathered = project
        .findings
        .iter()
        .filter(|&&i| scan.collected.contains(&report.findings[i].id))
        .count();
    let gathered = match gathered {
        0 => Gathered::None,
        n if n == project.findings.len() => Gathered::All,
        _ => Gathered::Some,
    };
    let name = scan.project_name(project.id);
    let selected = scan.view.selected == Some(Selected::Project(project.id));
    let (rect, response) = row_frame(ui, selected, &name);
    let painter = ui.painter();
    let y = rect.center().y;

    if checkbox(
        ui,
        rect,
        ui.scope_id().with(("project", project.id)),
        &gathered,
        p,
    ) {
        actions.push(Action::ToggleCleanup(Selected::Project(project.id)));
    }
    let chevron = Rect::from_center_size(pos2(rect.left() + 44.0, y), vec2(18.0, 18.0));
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
    let plate = Rect::from_min_size(pos2(rect.left() + 58.0, y - 8.0), vec2(16.0, 16.0));
    let bin = scan.project_bin(rank);
    widgets::paint_plate(painter, plate, bin, p.data_color(bin), p);

    let size_x = rect.right() - 12.0;
    let age_x = size_x - SIZE_WIDTH - 16.0;
    painter.text(
        pos2(size_x, y),
        Align2::RIGHT_CENTER,
        format::bytes(project.size),
        theme::mono(12.0),
        p.text,
    );
    let age = if project.last_touched == 0 {
        "unknown".to_string()
    } else {
        format::ago(scan.now.saturating_sub(project.last_touched))
    };
    let old = scan.now.saturating_sub(project.last_touched) >= 3 * MONTH;
    painter.text(
        pos2(age_x, y),
        Align2::RIGHT_CENTER,
        age,
        theme::regular(12.0),
        if old { p.text } else { p.text_muted },
    );
    let text_left = plate.right() + 10.0;
    let room = age_x - AGE_WIDTH - text_left;
    let name = widgets::text_line(painter, &name, theme::semibold(13.0), p.text, room);
    let name_width = name.size().x;
    painter.galley(pos2(text_left, y - name.size().y / 2.0), name, p.text);
    // Its kinds of junk, faint, after the name.
    let kinds: Vec<&str> = project.ecosystems.iter().map(|k| k.label()).collect();
    let kinds = widgets::text_line(
        painter,
        kinds.join(" · "),
        theme::regular(12.0),
        p.text_faint,
        room - name_width - 10.0,
    );
    if room - name_width - 10.0 > 40.0 {
        painter.galley(
            pos2(text_left + name_width + 10.0, y - kinds.size().y / 2.0),
            kinds,
            p.text_faint,
        );
    }

    // The chevron opens and closes; clicking the row selects the project and opens it.
    if chevron_hit.clicked() {
        actions.push(Action::ToggleExpand(project.id));
    } else if response.clicked() {
        actions.push(Action::Select(Selected::Project(project.id)));
        if !open {
            actions.push(Action::ToggleExpand(project.id));
        }
    }
}

fn folder_row(ui: &mut Ui, scan: &Scan, index: usize, actions: &mut Vec<Action>) {
    let p = scan.palette;
    let finding = &scan.report.findings[index];
    let name = scan.folder_name(finding.id);
    let selected = scan.view.selected == Some(Selected::Folder(finding.id));
    let (rect, response) = row_frame(ui, selected, &name);
    let painter = ui.painter();
    let y = rect.center().y;
    let gathered = if scan.collected.contains(&finding.id) {
        Gathered::All
    } else {
        Gathered::None
    };
    if checkbox(
        ui,
        rect,
        ui.scope_id().with(("folder", finding.id)),
        &gathered,
        p,
    ) {
        actions.push(Action::ToggleCleanup(Selected::Folder(finding.id)));
    }
    let plate = Rect::from_min_size(pos2(rect.left() + 74.0, y - 7.0), vec2(14.0, 14.0));
    if let Some(bin) = scan.folder_bin(finding.id) {
        widgets::paint_plate(painter, plate, bin, p.data_color(bin), p);
    }
    let size_x = rect.right() - 12.0;
    painter.text(
        pos2(size_x, y),
        Align2::RIGHT_CENTER,
        format::bytes(finding.size),
        theme::mono(12.0),
        p.text_muted,
    );
    let kind_x = size_x - SIZE_WIDTH - 16.0;
    let kind = painter.text(
        pos2(kind_x, y),
        Align2::RIGHT_CENTER,
        finding.rule.ecosystem.label(),
        theme::regular(12.0),
        p.text_faint,
    );
    let text_left = plate.right() + 10.0;
    let name = widgets::text_line(
        painter,
        &name,
        theme::mono(12.0),
        p.text,
        kind.left() - 16.0 - text_left,
    );
    painter.galley(pos2(text_left, y - name.size().y / 2.0), name, p.text);
    if response.clicked() {
        actions.push(Action::Select(Selected::Folder(finding.id)));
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
        .rect_filled(rect.shrink2(vec2(6.0, 1.0)), theme::RADIUS_CONTROL, fill);
    (rect, response)
}

/// The cleanup box at the start of a row. Returns whether it was clicked.
fn checkbox(ui: &Ui, row: Rect, id: egui::Id, state: &Gathered, p: &theme::Palette) -> bool {
    let rect = Rect::from_center_size(pos2(row.left() + 22.0, row.center().y), vec2(16.0, 16.0));
    let response = ui
        .interact(rect.expand(4.0), id, Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(match state {
            Gathered::All => "Take back out of Cleanup",
            _ => "Add to Cleanup",
        });
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::Role::CheckBox,
            true,
            *state == Gathered::All,
            "In Cleanup",
        )
    });
    let painter = ui.painter();
    match state {
        Gathered::None => {
            let border = if response.hovered() {
                p.text_muted
            } else {
                p.border_strong
            };
            painter.rect_stroke(rect, 3, Stroke::new(1.5, border), egui::StrokeKind::Inside);
        }
        Gathered::Some | Gathered::All => {
            painter.rect_filled(rect, 3, p.accent_fill);
            let ink = Stroke::new(2.0, p.accent_fill_text);
            if *state == Gathered::All {
                painter.line(
                    vec![
                        pos2(rect.left() + 3.5, rect.center().y),
                        pos2(rect.left() + 6.8, rect.bottom() - 4.0),
                        pos2(rect.right() - 3.5, rect.top() + 4.5),
                    ],
                    ink,
                );
            } else {
                painter.hline(rect.left() + 4.0..=rect.right() - 4.0, rect.center().y, ink);
            }
        }
    }
    response.clicked()
}

/// The strip under the list: what is selected, where it is, how it comes back, and buttons.
pub fn selection_strip(ui: &mut Ui, scan: &Scan, actions: &mut Vec<Action>) {
    let p = scan.palette;
    let report = scan.report;
    ui.add_space(12.0);
    let selected = scan.view.selected.filter(|s| match *s {
        Selected::Project(id) => report.project_rank(id).is_some(),
        Selected::Folder(id) => report.finding(id).is_some(),
    });
    let Some(selected) = selected else {
        egui::Frame::new().inner_margin(egui::Margin::symmetric(16, 8)).show(ui, |ui| {
            ui.set_min_height(42.0);
            ui.add(
                egui::Label::new(
                    RichText::new("Select a project or folder to see what it is. Everything here comes back when you build again.")
                        .color(p.text_muted),
                )
                .wrap(),
            );
        });
        ui.add_space(12.0);
        return;
    };
    let (id, name, size, facts, ids) = match selected {
        Selected::Project(id) => {
            let project = &report.projects[report.project_rank(id).unwrap_or(0)];
            let facts = format!(
                "{} · last touched {}",
                format::plural(project.findings.len() as u64, "junk folder"),
                if project.last_touched == 0 {
                    "at an unknown time".into()
                } else {
                    format::ago(scan.now.saturating_sub(project.last_touched))
                }
            );
            let ids: Vec<NodeId> = project
                .findings
                .iter()
                .map(|&i| report.findings[i].id)
                .collect();
            (id, scan.project_name(id), project.size, facts, ids)
        }
        Selected::Folder(id) => {
            let finding = report.finding(id).expect("checked above");
            let facts = format!("Comes back with: {}", finding.rule.regenerate);
            (id, scan.folder_name(id), finding.size, facts, vec![id])
        }
    };
    ui.horizontal(|ui| {
        ui.add_space(16.0);
        ui.add(egui::Label::new(RichText::new(name).font(theme::semibold(14.0))).truncate());
        ui.label(
            RichText::new(format::bytes(size))
                .font(theme::mono(12.0))
                .color(p.text_muted),
        );
    });
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(16, 0))
        .show(ui, |ui| {
            ui.add(
                egui::Label::new(
                    RichText::new(facts)
                        .font(theme::regular(12.0))
                        .color(p.text_muted),
                )
                .truncate(),
            );
            ui.add(
                egui::Label::new(
                    RichText::new(scan.tree.path(id).display().to_string())
                        .font(theme::mono(11.0))
                        .color(p.text_faint),
                )
                .truncate(),
            );
        });
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.add_space(16.0);
        ui.spacing_mut().item_spacing.x = 6.0;
        if widgets::button_sized(ui, kit::frame::REVEAL_LABEL, Kind::Normal, true, 28.0).clicked() {
            actions.push(Action::Reveal(id));
        }
        if widgets::button_sized(ui, "Copy Path", Kind::Normal, true, 28.0).clicked() {
            actions.push(Action::CopyPath(id));
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_space(16.0);
            let all_in = !ids.is_empty() && ids.iter().all(|i| scan.collected.contains(i));
            let (label, kind) = match (all_in, selected) {
                (true, _) => ("Remove from Cleanup", Kind::AccentOutline),
                (false, Selected::Project(_)) => ("Add Project to Cleanup", Kind::Accent),
                (false, Selected::Folder(_)) => ("Add to Cleanup", Kind::Accent),
            };
            if widgets::button_sized(ui, label, kind, true, 28.0).clicked() {
                actions.push(Action::ToggleCleanup(selected));
            }
        });
    });
    ui.add_space(12.0);
}
