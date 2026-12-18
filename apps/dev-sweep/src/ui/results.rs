//! The results screen around the list and the map: the header over the map (how much
//! there is to clear, and the age legend), the details strip under the list, and what
//! shows when there is nothing to clear.

use super::app::{Action, Scan, Selected};
use crate::report::Tab;
use crate::rules::{Kind as JunkKind, Section};
use crate::tools::How;
use eframe::egui::{self, Align2, Rect, RichText, Sense, Ui, pos2, vec2};
use kit::format;
use kit::theme::{self, AGE_STEPS};
use kit::widgets::icons::{self, Icon};
use kit::widgets::{self, Kind};
use std::time::Duration;
use sweep::scan::{NodeId, Summary, Tree};

/// How tall the header is.
pub const HEADER_HEIGHT: f32 = 92.0;
/// How tall each tab of the header is.
const TAB_HEIGHT: f32 = 58.0;

/// The header over the map: the two tabs, build folders in projects and tool caches,
/// each with its total; a line of facts under them; and the age legend on the right.
pub fn header(
    ui: &mut Ui,
    scan: &Scan,
    summary: &Summary,
    duration: Option<Duration>,
    full_disk_access: Option<bool>,
    actions: &mut Vec<Action>,
) {
    let p = scan.palette;
    let report = scan.report;
    let side = scan.side();
    let (top, _) =
        ui.allocate_exact_size(vec2(ui.available_width(), HEADER_HEIGHT), Sense::hover());

    let legend_width = (top.width() * 0.46).clamp(0.0, 440.0);
    let has_legend = legend_width >= 320.0 && !side.findings.is_empty();
    if has_legend {
        let legend = Rect::from_min_size(
            pos2(top.right() - legend_width, top.top() + 8.0),
            vec2(legend_width, widgets::LEGEND_HEIGHT),
        );
        widgets::paint_legend(ui.painter(), legend, p.age_legend, &p.age, &AGE_STEPS, p);
    }

    // The tabs: "37.6 GB in projects", "32.1 GB in tool caches".
    let mut x = top.left();
    for (tab, total, label) in [
        (Tab::Projects, report.projects.total, "in projects"),
        (Tab::Caches, report.caches.total, "in tool caches"),
    ] {
        let right = tab_card(ui, pos2(x, top.top()), scan, tab, total, label, actions);
        x = right + 10.0;
    }

    // A line of facts about the side shown, or the group open in the map.
    let folder_name = super::file_name(&summary.root_path);
    let folder_size = scan.tree.node(Tree::ROOT).size;
    let opened = scan.opened_group();
    let meta = match (scan.view.tab, opened) {
        (Tab::Projects, Some(rank)) | (Tab::Caches, Some(rank)) => {
            let group = &side.groups[rank];
            let what = group.section.map_or("folder", |s| s.item());
            format!(
                "{}: {} · {} · {}",
                scan.group_name(rank),
                format::bytes(group.size),
                format::plural(side.ids_of(rank).len() as u64, what),
                used(group.last_touched, scan.now)
            )
        }
        (Tab::Projects, None) if side.findings.is_empty() => {
            format!("{folder_name} is {}", format::bytes(folder_size))
        }
        (Tab::Projects, None) => {
            let share = side.total as f64 * 100.0 / folder_size.max(1) as f64;
            format!(
                "{} in {} · {} of {folder_name}",
                format::plural(side.findings.len() as u64, "folder"),
                format::plural(side.groups.len() as u64, "project"),
                format::percent(share).replace(".0%", "%"),
            )
        }
        (Tab::Caches, None) if side.findings.is_empty() => {
            "None found in your home folder".to_string()
        }
        (Tab::Caches, None) if side.kept > 0 => format!(
            "{} from {} · + {} kept, which Dev Sweep doesn’t clear",
            format::plural(side.findings.len() as u64, "item"),
            format::plural(side.groups.len() as u64, "tool"),
            format::bytes(side.kept),
        ),
        (Tab::Caches, None) => format!(
            "{} from {} · in your home folder, shared by all your projects",
            format::plural(side.findings.len() as u64, "item"),
            format::plural(side.groups.len() as u64, "tool"),
        ),
    };
    let painter = ui.painter();
    let meta_rect = painter.text(
        pos2(top.left() + 2.0, top.top() + TAB_HEIGHT + 16.0),
        Align2::LEFT_CENTER,
        meta,
        theme::regular(13.0),
        p.text_muted,
    );
    if let Some(d) = duration {
        ui.interact(meta_rect, ui.scope_id().with("meta"), Sense::hover())
            .on_hover_text(format!("Scanned in {:.1} s", d.as_secs_f32()));
    }
    // Folders macOS kept out of the scan, as a link to how to allow them.
    if opened.is_none() && scan.view.tab == Tab::Projects && summary.unreadable_count > 0 {
        let text = format::plural(summary.unreadable_count, "unreadable folder");
        let dot = painter.text(
            pos2(meta_rect.right(), meta_rect.center().y),
            Align2::LEFT_CENTER,
            " · ",
            theme::regular(13.0),
            p.text_muted,
        );
        let link = painter.layout_no_wrap(text.clone(), theme::regular(13.0), p.text);
        let link_rect = Rect::from_min_size(
            pos2(dot.right(), meta_rect.center().y - link.size().y / 2.0),
            link.size(),
        );
        painter.galley(link_rect.min, link, p.text);
        ui.painter().hline(
            link_rect.x_range(),
            link_rect.bottom() - 1.0,
            egui::Stroke::new(1.0, p.text),
        );
        let response = ui
            .interact(link_rect, ui.scope_id().with("unreadable"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(if full_disk_access == Some(false) {
                "macOS keeps some folders out of the scan until Dev Sweep has Full Disk Access"
            } else {
                "Some folders could not be read"
            });
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, &text));
        if response.clicked() {
            actions.push(Action::ShowFullDiskAccess);
        }
    }
}

/// One tab of the header, at `at`: a card with the side's total and what it is. The tab
/// shown is filled and ringed; the other is dimmed with an arrow, and pressing it
/// switches. Returns the card's right edge.
fn tab_card(
    ui: &mut Ui,
    at: egui::Pos2,
    scan: &Scan,
    tab: Tab,
    total: u64,
    label: &str,
    actions: &mut Vec<Action>,
) -> f32 {
    let p = scan.palette;
    let on = scan.view.tab == tab;
    let (value, unit) = format::split_bytes(total);
    let ink = if on { p.text } else { p.text_muted };
    let size = ui
        .painter()
        .layout_no_wrap(format!("{value} {unit}"), theme::heavy(28.0), ink);
    let words = ui
        .painter()
        .layout_no_wrap(label.to_string(), theme::semibold(13.0), ink);
    let arrow = if on { 0.0 } else { 14.0 };
    let width = size.size().x.max(words.size().x + arrow) + 34.0;
    let rect = Rect::from_min_size(at, vec2(width, TAB_HEIGHT));
    let response = ui
        .interact(rect, ui.scope_id().with(("tab", tab as u8)), Sense::click())
        .on_hover_cursor(if on {
            egui::CursorIcon::Default
        } else {
            egui::CursorIcon::PointingHand
        });
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Tab, true, on, format!("{value} {unit} {label}"))
    });
    let hovered = response.hovered() && !on;
    // The shown tab: the panel color ringed in ink (Daylight) or the accent (Ember).
    // The other: a lighter fill with a thin outline that darkens under the pointer.
    let (fill, stroke) = if on {
        let fill = if p.dark { p.hover } else { p.bg };
        let line = if p.dark { p.accent } else { p.text };
        (fill, egui::Stroke::new(2.0, line))
    } else {
        let fill = if hovered {
            p.hover
        } else if p.dark {
            p.bg
        } else {
            p.bg.gamma_multiply(0.5)
        };
        let line = if hovered {
            p.text_muted
        } else {
            p.border_strong
        };
        (fill, egui::Stroke::new(1.0, line))
    };
    let painter = ui.painter();
    painter.rect(
        rect,
        p.r_control + 2,
        fill,
        stroke,
        egui::StrokeKind::Inside,
    );
    let left = rect.left() + 17.0;
    let size_height = size.size().y;
    painter.galley(pos2(left, rect.top() + 6.0), size, ink);
    let words_top = rect.top() + 6.0 + size_height - 2.0;
    let words_width = words.size().x;
    let words_height = words.size().y;
    painter.galley(pos2(left, words_top), words, ink);
    if !on {
        let chevron = Rect::from_center_size(
            pos2(left + words_width + 9.0, words_top + words_height / 2.0),
            vec2(10.0, 10.0),
        );
        icons::paint(painter, chevron, Icon::Chevron, ink);
    }
    if response.clicked() && !on {
        actions.push(Action::SetTab(tab));
    }
    rect.right()
}

/// "used today", "last used 3 months ago".
pub fn used(last_touched: u64, now: u64) -> String {
    match last_touched {
        0 => "last used at an unknown time".into(),
        t if now.saturating_sub(t) < 86_400 => "used today".into(),
        t => format!("last used {}", format::ago(now.saturating_sub(t))),
    }
}

/// The map's place when the side shown has nothing to clear.
pub fn nothing(ui: &mut Ui, scan: &Scan, actions: &mut Vec<Action>) {
    let p = scan.palette;
    let name = super::file_name(&scan.tree.root_path);
    let (title, text) = match scan.view.tab {
        Tab::Projects => (
            "Nothing to clear",
            format!(
                "Dev Sweep found no build folders in {name}. They show up here after you install packages or build a project."
            ),
        ),
        Tab::Caches => (
            "No tool caches",
            "Dev Sweep looked in your home folder for the caches of Xcode, Gradle, npm, Yarn, Cargo, pip, Homebrew, CocoaPods and Go, and found none.".to_string(),
        ),
    };
    ui.vertical_centered(|ui| {
        ui.add_space((ui.available_height() / 2.0 - 120.0).max(16.0));
        let (badge, _) = ui.allocate_exact_size(vec2(64.0, 64.0), Sense::hover());
        ui.painter().rect_filled(badge, p.r_panel, p.accent_fill);
        icons::paint(
            ui.painter(),
            badge.shrink(14.0),
            Icon::Check,
            p.accent_fill_text,
        );
        ui.add_space(14.0);
        ui.label(RichText::new(title).font(theme::bold(20.0)));
        ui.add_space(4.0);
        ui.set_max_width(400.0);
        ui.label(RichText::new(text).color(p.text_muted));
        if scan.view.tab == Tab::Projects {
            ui.add_space(14.0);
            if widgets::button(ui, "Scan Folder…", Kind::Primary, true).clicked() {
                actions.push(Action::ChooseFolder);
            }
        }
    });
}

/// The strip under the list: what is selected, how it comes back, where it is, and what
/// can be done with it.
pub fn selection_bar(ui: &mut Ui, scan: &Scan, actions: &mut Vec<Action>) {
    let p = scan.palette;
    let shown = scan.side();
    let side = 14.0;
    let width = ui.available_width() - 2.0 * side;
    let (rule, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(
        rule.x_range(),
        rule.center().y,
        egui::Stroke::new(1.0, p.border),
    );
    ui.add_space(12.0);

    let selected = scan.view.selected.filter(|s| match *s {
        Selected::Project(id) => shown.group_rank(id).is_some(),
        Selected::Folder(id) => shown.finding(id).is_some(),
    });
    // (the folder, its name, size, the lines under it, the folders it adds)
    // A line said with care: an AI model comes back only by downloading it again.
    let mut warm: Option<String> = None;
    // The command that clears it, with whose command it is ("Docker", "Xcode").
    let mut command: Option<(String, &'static str)> = None;
    // Kept: shown, never added to Cleanup.
    let mut kept = false;
    let (id, name, size, lines, ids): (NodeId, String, u64, Vec<String>, Vec<NodeId>) =
        match selected {
            Some(Selected::Project(id)) => {
                let rank = shown.group_rank(id).unwrap_or(0);
                let group = &shown.groups[rank];
                let path = scan.group_path(rank);
                let mut lines = Vec::new();
                if path.is_absolute() {
                    lines.push(scan.short_path(&path));
                }
                match (group.tool, group.section) {
                    (Some(tool), Some(Section::Caches)) => lines.push(format!(
                        "Shared by every project that uses {tool}. Clearing it changes none of them: {tool} downloads or rebuilds what it needs again."
                    )),
                    (Some(_), Some(Section::Models)) => lines.push(
                        "Local AI models. Each comes back only by downloading it again, often several gigabytes."
                            .into(),
                    ),
                    (Some(tool), _) => lines.push(format!(
                        "What {tool} keeps. Each row says how it comes back; what is locked holds your data, and Dev Sweep leaves it alone."
                    )),
                    (None, _) => {}
                }
                if group.kept > 0 {
                    lines.push(format!("+ {} kept", format::bytes(group.kept)));
                }
                (id, scan.group_name(rank), group.size, lines, shown.ids_of(rank))
            }
            Some(Selected::Folder(id)) => {
                let finding = shown.finding(id).expect("checked above");
                let path = scan.tree.path(id);
                let how = scan.how_back(finding);
                if finding.download() {
                    warm = Some(how.clone());
                }
                kept = finding.kept;
                let mut lines = vec![how];
                match finding.kind {
                    // A tool cache: its own place ("~/.gradle/caches").
                    JunkKind::Cache(_) => lines.push(scan.short_path(&path)),
                    JunkKind::Project(_) => lines.push(
                        path.parent()
                            .map(|p| scan.short_path(p))
                            .unwrap_or_default(),
                    ),
                    JunkKind::Tool(kind, _) => {
                        if let Some(How::Command(args)) =
                            scan.report.tool_item(finding).map(|i| &i.how)
                        {
                            command = Some((command_line(args), crate::tools::owner(kind)));
                        }
                    }
                }
                let ids = if kept { Vec::new() } else { vec![id] };
                (id, scan.folder_name(id), finding.size, lines, ids)
            }
            None => match scan.view.tab {
                Tab::Projects => (
                    Tree::ROOT,
                    super::file_name(&scan.tree.root_path),
                    shown.total,
                    vec!["Everything here comes back when you build again.".into()],
                    Vec::new(),
                ),
                Tab::Caches => (
                    Tree::ROOT,
                    "Tool caches".to_string(),
                    shown.total,
                    vec!["Your tools keep these for all your projects. Clearing them changes nothing you have built: caches come back on their own, AI models only by downloading them again.".into()],
                    Vec::new(),
                ),
            },
        };
    // Only a real folder can be shown in the Finder or copied as a path.
    let one_place = match selected {
        Some(Selected::Folder(id)) => scan.tree.path(id).is_absolute(),
        Some(Selected::Project(id)) => shown
            .group_rank(id)
            .is_some_and(|rank| scan.group_path(rank).is_absolute()),
        // All the tool caches are in no one folder to show.
        None => scan.view.tab == Tab::Projects,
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
                let (font, color) = if warm.as_ref() == Some(&line) {
                    (theme::semibold(13.0), p.caution)
                } else {
                    (theme::regular(13.0), p.text_muted)
                };
                let label = egui::Label::new(RichText::new(line).font(font).color(color));
                // Sentences wrap; paths are cut.
                ui.add(if is_path {
                    label.truncate()
                } else {
                    label.wrap()
                });
            }
            if let Some((line, owner)) = &command {
                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!("CLEARED WITH {}’S COMMAND", owner.to_uppercase()))
                        .font(theme::bold(11.0))
                        .color(p.text_muted),
                );
                command_box(ui, line, width, p);
            }
            ui.add_space(10.0);
            if one_place {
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
            if let Some(selected) = selected.filter(|_| !kept && !ids.is_empty()) {
                ui.add_space(8.0);
                let all_in = !ids.is_empty() && ids.iter().all(|i| scan.collected.contains(i));
                let (label, kind) = match (all_in, selected) {
                    (true, _) => ("Remove from Cleanup", Kind::AccentOutline),
                    (false, Selected::Project(id)) if scan.view.tab == Tab::Caches => {
                        let section = shown.group_rank(id).and_then(|r| shown.groups[r].section);
                        let label = match section {
                            Some(Section::Models) => "Add Models to Cleanup",
                            Some(Section::Containers) => "Add All to Cleanup",
                            _ => "Add Caches to Cleanup",
                        };
                        (label, Kind::Primary)
                    }
                    (false, Selected::Project(_)) => ("Add Project to Cleanup", Kind::Primary),
                    (false, Selected::Folder(_)) => ("Add to Cleanup", Kind::Primary),
                };
                if widgets::button_wide(ui, label, kind, !scan.scanning, width).clicked() {
                    actions.push(Action::ToggleCleanup(selected));
                }
            }
        });
    ui.add_space(14.0);
}

/// A command as it reads in a terminal: the program by its name, then its arguments
/// ("docker image prune -a -f").
pub fn command_line(args: &[String]) -> String {
    let mut parts = args.iter();
    let program = parts
        .next()
        .map(|p| {
            std::path::Path::new(p)
                .file_name()
                .map_or(p.clone(), |n| n.to_string_lossy().into_owned())
        })
        .unwrap_or_default();
    std::iter::once(program)
        .chain(parts.cloned())
        .collect::<Vec<_>>()
        .join(" ")
}

/// A command in a sunken box with a terminal icon.
fn command_box(ui: &mut Ui, line: &str, width: f32, p: &theme::Palette) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 28.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, p.r_control, p.sunk);
    icons::paint(
        painter,
        Rect::from_center_size(pos2(rect.left() + 16.0, rect.center().y), vec2(14.0, 14.0)),
        Icon::Terminal,
        p.text_muted,
    );
    let text = widgets::text_line(painter, line, theme::mono(12.0), p.text, width - 40.0);
    painter.galley(
        pos2(rect.left() + 30.0, rect.center().y - text.size().y / 2.0),
        text,
        p.text,
    );
}
