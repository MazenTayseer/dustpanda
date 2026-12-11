//! The header of a finished scan: the scanned folder, how much of it is build junk, and a
//! bar splitting the junk by ecosystem or by project, with its legend and the color switch.

use super::app::{Action, ColorBy, Scan};
use eframe::egui::{self, Align2, Color32, Rect, Sense, Ui, pos2, vec2};
use kit::{format, theme, widgets};
use std::time::Duration;
use sweep::scan::{Summary, Tree};

/// One part of the bar: a bin's color, its label and size.
struct Segment {
    bin: Option<usize>,
    color: Color32,
    label: String,
    size: u64,
}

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
    let (top, _) = ui.allocate_exact_size(vec2(ui.available_width(), 80.0), Sense::hover());
    let left = top.left() + 24.0;
    let right = top.right() - 24.0;
    let painter = ui.painter();

    // The junk total, large, on the right, with what it is under it.
    let (value, unit) = format::split_bytes(report.total);
    let unit = painter.layout_no_wrap(unit.to_string(), theme::semibold(20.0), p.text_muted);
    let value = painter.layout_no_wrap(value, theme::bold(46.0), p.text);
    let baseline = top.top() + 58.0;
    let unit_x = right - unit.size().x;
    let value_x = unit_x - 5.0 - value.size().x;
    painter.galley(
        pos2(unit_x, baseline - unit.size().y + 3.0),
        unit,
        p.text_muted,
    );
    painter.galley(
        pos2(value_x, baseline - value.size().y + 8.0),
        value,
        p.text,
    );
    let folder_size = scan.tree.node(Tree::ROOT).size;
    let share = report.total as f64 * 100.0 / folder_size.max(1) as f64;
    painter.text(
        pos2(right, top.top() + 72.0),
        Align2::RIGHT_CENTER,
        format!("BUILD JUNK · {} OF THE FOLDER", format::percent(share)),
        theme::condensed(12.0),
        p.text_muted,
    );

    // The folder's name and what was found in it.
    let name = super::file_name(&summary.root_path);
    let name = widgets::text_line(
        painter,
        &name,
        theme::bold(26.0),
        p.text,
        value_x - left - 32.0,
    );
    painter.galley(pos2(left, top.top() + 12.0), name, p.text);
    let mut meta = if report.findings.is_empty() {
        format!("Nothing to clear in {}", format::bytes(folder_size))
    } else {
        format!(
            "{} in {}",
            format::plural(report.findings.len() as u64, "junk folder"),
            format::plural(report.projects.len() as u64, "project")
        )
    };
    if let Some(d) = duration {
        meta += &format!(" · scanned in {:.1} s", d.as_secs_f32());
    }
    let meta_rect = painter.text(
        pos2(left, top.top() + 56.0),
        Align2::LEFT_CENTER,
        meta,
        theme::regular(14.0),
        p.text_muted,
    );
    // Folders macOS kept out of the scan, as a link to how to allow them.
    if summary.unreadable_count > 0 {
        let text = format::plural(summary.unreadable_count, "unreadable folder");
        let dot = painter.text(
            pos2(meta_rect.right(), meta_rect.center().y),
            Align2::LEFT_CENTER,
            " · ",
            theme::regular(13.0),
            p.text_muted,
        );
        let link = painter.layout_no_wrap(text.clone(), theme::regular(13.0), p.accent);
        let link_rect = Rect::from_min_size(
            pos2(dot.right(), meta_rect.center().y - link.size().y / 2.0),
            link.size(),
        );
        painter.galley(link_rect.min, link, p.accent);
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
    if report.findings.is_empty() {
        return;
    }

    // One bar splitting the junk into its parts.
    let segments = segments(scan);
    ui.add_space(14.0);
    let (bar_row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 8.0), Sense::hover());
    let bar = Rect::from_x_y_ranges(left..=right, bar_row.y_range());
    let painter = ui.painter();
    painter.rect_filled(bar, 4, p.track);
    let gaps = 2.0 * segments.len().saturating_sub(1) as f32;
    let mut x = bar.left();
    for (i, segment) in segments.iter().enumerate() {
        let w = ((bar.width() - gaps) * segment.size as f32 / report.total.max(1) as f32).max(2.0);
        let first = if i == 0 { 4 } else { 0 };
        let last = if i == segments.len() - 1 { 4 } else { 0 };
        let radius = egui::CornerRadius {
            nw: first,
            sw: first,
            ne: last,
            se: last,
        };
        painter.rect_filled(
            Rect::from_min_size(pos2(x, bar.top()), vec2(w, bar.height())),
            radius,
            segment.color,
        );
        x += w + 2.0;
    }

    // The legend on one line (the bar shows every part); the switch on the right.
    ui.add_space(12.0);
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
    let switch_width = 220.0;
    let legend_right = right - switch_width - 16.0;
    let mut x = left;
    for segment in &segments {
        let painter = ui.painter();
        let label = painter.layout_no_wrap(segment.label.clone(), theme::regular(12.0), p.text);
        let size =
            painter.layout_no_wrap(format::bytes(segment.size), theme::mono(11.0), p.text_muted);
        let mark = if segment.bin.is_some() { 18.0 } else { 14.0 };
        let width = mark + label.size().x + 6.0 + size.size().x;
        if x + width > legend_right {
            break;
        }
        let y = row.center().y;
        match segment.bin {
            Some(bin) => widgets::paint_plate(
                painter,
                Rect::from_min_size(pos2(x, y - 7.0), vec2(14.0, 14.0)),
                bin,
                segment.color,
                p,
            ),
            None => {
                painter.rect_filled(
                    Rect::from_center_size(pos2(x + 4.0, y), vec2(8.0, 8.0)),
                    2,
                    segment.color,
                );
            }
        }
        painter.galley(
            pos2(x + mark, y - label.size().y / 2.0),
            label.clone(),
            p.text,
        );
        painter.galley(
            pos2(
                x + mark + label.size().x + 6.0,
                y - size.size().y / 2.0 + 1.0,
            ),
            size,
            p.text_muted,
        );
        x += width + 18.0;
    }
    let switch = Rect::from_min_max(
        pos2(right - switch_width, row.top()),
        pos2(right, row.bottom()),
    );
    ui.scope_builder(egui::UiBuilder::new().max_rect(switch), |ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let options = [
                (ColorBy::Ecosystem, "Ecosystem"),
                (ColorBy::Project, "Project"),
            ];
            if let Some(by) = widgets::segmented_small(ui, scan.view.color_by, &options) {
                actions.push(Action::SetColorBy(by));
            }
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new("Color by")
                    .font(theme::regular(12.0))
                    .color(p.text_muted),
            );
        });
    });
    ui.add_space(10.0);
}

/// The parts of the bar: each ecosystem, or the seven biggest projects and the rest.
fn segments(scan: &Scan) -> Vec<Segment> {
    let p = scan.palette;
    let report = scan.report;
    match scan.view.color_by {
        ColorBy::Ecosystem => report
            .ecosystems
            .iter()
            .map(|&(kind, size, _)| Segment {
                bin: Some(kind.bin()),
                color: p.data_color(kind.bin()),
                label: kind.label().into(),
                size,
            })
            .collect(),
        ColorBy::Project => {
            let mut parts: Vec<Segment> = report
                .projects
                .iter()
                .take(7)
                .enumerate()
                .map(|(rank, project)| Segment {
                    bin: Some(rank),
                    color: p.data_color(rank),
                    label: scan.project_name(project.id),
                    size: project.size,
                })
                .collect();
            let rest: Vec<_> = report.projects.iter().skip(7).collect();
            if !rest.is_empty() {
                parts.push(Segment {
                    bin: Some(7),
                    color: p.data_color(7),
                    label: format!("{} more", rest.len()),
                    size: rest.iter().map(|p| p.size).sum(),
                });
            }
            parts
        }
    }
}
