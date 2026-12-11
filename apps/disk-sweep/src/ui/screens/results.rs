//! The results screen around the list and the map: the summary header and the selection bar.

use crate::scan::{NodeKind, Summary, Tree};
use crate::system::volumes::Volume;
use crate::ui::theme::Palette;
use crate::ui::theme::TypeColor as _;
use crate::ui::views::View;
use crate::ui::views::colors::{ColorBy, Coloring};
use crate::ui::widgets::{self, Kind};
use crate::ui::{Action, Scan, format, theme};
use eframe::egui::{self, Align2, Color32, Rect, RichText, Sense, Ui, Vec2, pos2, vec2};
use std::time::Duration;

#[allow(clippy::too_many_arguments)]
pub fn header(
    ui: &mut Ui,
    tree: &Tree,
    summary: &Summary,
    view: &mut View,
    version: u64,
    duration: Option<Duration>,
    volume: Option<&Volume>,
    actions: &mut Vec<Action>,
) {
    let p = theme::palette(ui.ctx());
    let folder = tree.node(view.zoom);
    let is_root = view.zoom == Tree::ROOT;
    let (top, _) = ui.allocate_exact_size(vec2(ui.available_width(), 80.0), Sense::hover());
    let left = top.left() + 24.0;
    let right = top.right() - 24.0;
    let painter = ui.painter();

    // The folder's total, large, on the right.
    let (value, unit) = format::split_bytes(folder.size);
    let unit = painter.layout_no_wrap(unit.to_string(), theme::semibold(20.0), p.text_muted);
    let value = painter.layout_no_wrap(value, theme::bold(46.0), p.text);
    let baseline = top.top() + 64.0;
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

    // Its name and a line of facts on the left. A whole disk goes by the disk's name, not "/".
    let whole_disk =
        volume.filter(|v| is_root && std::path::Path::new(&v.mount_point) == summary.root_path);
    let name = if let Some(disk) = whole_disk {
        disk.name.clone()
    } else if is_root {
        crate::ui::file_name(&summary.root_path)
    } else {
        tree.name(view.zoom)
    };
    // The disk's gauge sits between the name and the total when there is room for it.
    let gauge = volume.and_then(|v| {
        let width = 280.0;
        let x = value_x - 48.0 - width;
        (x > left + 300.0 && v.total_bytes > 0).then(|| {
            (
                v,
                Rect::from_min_size(pos2(x, top.top() + 26.0), vec2(width, 14.0)),
            )
        })
    });
    let name_max = gauge.map_or(value_x, |(_, r)| r.left()) - left - 24.0;
    let name = widgets::text_line(painter, name, theme::bold(26.0), p.text, name_max);
    painter.galley(pos2(left, top.top() + 12.0), name, p.text);
    let mut meta = format::plural(folder.file_count, "file");
    // What is left on the disk, so cleaning up shows its effect: in the gauge, or here.
    if let Some((volume, bar)) = gauge {
        paint_gauge(painter, bar, volume, p);
    } else if let Some(volume) = volume {
        meta += &format!(" · {} free", format::bytes(volume.available_bytes));
        if whole_disk.is_none() {
            meta += &format!(" on {}", volume.name);
        }
    }
    let meta_rect = painter.text(
        pos2(left, top.top() + 56.0),
        Align2::LEFT_CENTER,
        meta,
        theme::regular(14.0),
        p.text_muted,
    );
    // The finer facts of the scan, for whoever wants them.
    if is_root {
        let mut details = format::plural(summary.dir_count, "folder");
        if let Some(d) = duration {
            details += &format!(" · scanned in {:.1} s", d.as_secs_f32());
        }
        ui.interact(meta_rect, ui.scope_id().with("meta"), Sense::hover())
            .on_hover_text(details);
    }
    // Unreadable folders end the same line, as a link to the explanation.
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
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, &text));
        if response.hovered() {
            ui.painter().hline(
                link_rect.x_range(),
                link_rect.bottom(),
                egui::Stroke::new(1.0, p.accent),
            );
        }
        if response.clicked() {
            actions.push(Action::ShowUnreadable);
        }
    }

    // One bar splitting the folder into its parts, and its legend: by top folder or by file type.
    let segments = segments(tree, view, version, p);
    let all: u64 = segments.iter().map(|s| s.size).sum();
    ui.add_space(14.0);
    let (bar_row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 8.0), Sense::hover());
    let bar = Rect::from_x_y_ranges(left..=right, bar_row.y_range());
    let painter = ui.painter();
    painter.rect_filled(bar, 4, p.track);
    let gaps = 2.0 * segments.len().saturating_sub(1) as f32;
    let mut x = bar.left();
    for (i, segment) in segments.iter().enumerate() {
        let w = ((bar.width() - gaps) * segment.size as f32 / all.max(1) as f32).max(2.0);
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

    // The legend flows onto more lines when the window is narrow; the switch sits on the right.
    ui.add_space(12.0);
    let switch_width = 196.0;
    let legend_right = right - switch_width - 16.0;
    let items: Vec<_> = segments
        .iter()
        .map(|segment| {
            let label =
                ui.painter()
                    .layout_no_wrap(segment.label.clone(), theme::regular(12.0), p.text);
            let size = ui.painter().layout_no_wrap(
                format::bytes(segment.size),
                theme::mono(11.0),
                p.text_muted,
            );
            let width = 14.0 + label.size().x + 6.0 + size.size().x;
            (segment, label, size, width)
        })
        .collect();
    // On a short window the legend keeps to one line; entries that don't fit are left
    // out (the bar above still shows every part).
    let one_line = compact(ui);
    let mut lines = 1;
    let mut x = left;
    for (.., width) in &items {
        if x > left && x + width > legend_right && !one_line {
            lines += 1;
            x = left;
        }
        x += width + 18.0;
    }
    let (legend, _) = ui.allocate_exact_size(
        vec2(ui.available_width(), (lines as f32 * 24.0 - 6.0).max(26.0)),
        Sense::hover(),
    );
    let (mut x, mut y) = (left, legend.top() + 4.0);
    for (i, (segment, label, size, width)) in items.into_iter().enumerate() {
        if x > left && x + width > legend_right {
            if one_line {
                break;
            }
            x = left;
            y += 24.0;
        }
        let mid = y + 9.0;
        let item = Rect::from_min_size(pos2(x, y), vec2(width, 18.0));
        ui.painter().rect_filled(
            Rect::from_min_size(pos2(x, mid - 4.0), Vec2::splat(8.0)),
            2,
            segment.color,
        );
        let label_width = label.size().x;
        ui.painter()
            .galley(pos2(x + 14.0, mid - label.size().y / 2.0), label, p.text);
        ui.painter().galley(
            pos2(x + 14.0 + label_width + 6.0, mid - size.size().y / 2.0),
            size,
            p.text_muted,
        );
        ui.interact(item, ui.scope_id().with(("segment", i)), Sense::hover())
            .on_hover_text(&segment.hover);
        x += width + 18.0;
    }
    let switch = Rect::from_min_size(
        pos2(right - switch_width, legend.top()),
        vec2(switch_width, 26.0),
    );
    let mut switch_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(switch)
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    let options = [(ColorBy::Type, "File type"), (ColorBy::Folder, "Folder")];
    if let Some(by) = widgets::segmented_small(&mut switch_ui, view.color_by, &options) {
        actions.push(Action::SetColorBy(by));
    }
    switch_ui.label(
        RichText::new("Color by")
            .font(theme::regular(12.0))
            .color(p.text_muted),
    );
    ui.add_space(18.0);
}

/// One part of the summary bar and its legend entry.
struct Segment {
    label: String,
    color: Color32,
    size: u64,
    /// More detail when the legend entry is hovered.
    hover: String,
}

/// The disk as a gauge: used space filled, free space hatched, with both figures below.
fn paint_gauge(painter: &egui::Painter, bar: Rect, volume: &Volume, p: &Palette) {
    let used = volume.total_bytes.saturating_sub(volume.available_bytes);
    widgets::paint_gauge(
        painter,
        bar,
        used as f32 / volume.total_bytes.max(1) as f32,
        &format!("{} · {} used", volume.name, format::bytes(used)),
        &format!("{} free", format::bytes(volume.available_bytes)),
        p,
    );
}

/// The parts of the shown folder: its biggest folders, or its file types.
fn segments(tree: &Tree, view: &mut View, version: u64, p: &'static Palette) -> Vec<Segment> {
    // Both lists come largest first.
    let parts: Vec<Segment> = if view.color_by == ColorBy::Type {
        view.type_totals(tree, version)
            .iter()
            .map(|t| Segment {
                label: theme::type_label(t.file_type).into(),
                color: p.type_color(t.file_type),
                size: t.size,
                hover: format::plural(t.file_count, "file"),
            })
            .collect()
    } else {
        // Folders get the same colors as in the maps.
        let coloring = Coloring::new(p, tree, view.zoom, ColorBy::Folder);
        tree.node(view.zoom)
            .children
            .iter()
            .copied()
            .filter(|&c| tree.node(c).size > 0)
            .enumerate()
            .map(|(i, id)| Segment {
                label: tree.name(id),
                color: coloring.branch_color(i, 1),
                size: tree.node(id).size,
                hover: format::plural(tree.node(id).file_count, "file"),
            })
            .collect()
    };
    let named = named_count(&parts, p.data.len());
    merge_rest(parts, named, p.other)
}

/// Parts below this share of the whole (1 in 100) are too thin to see on the bar.
const MIN_SHARE: u64 = 100;
/// The biggest parts are named even when thin, so a folder of many small items still shows some.
const ALWAYS_NAMED: usize = 3;

/// How many of the biggest parts get their own legend entry: at most `max`, and
/// only those big enough to see. A single leftover is named rather than called "1 more".
fn named_count(parts: &[Segment], max: usize) -> usize {
    let total: u64 = parts.iter().map(|s| s.size).sum();
    let named = parts
        .iter()
        .take(max)
        .enumerate()
        .take_while(|(i, s)| *i < ALWAYS_NAMED || s.size.saturating_mul(MIN_SHARE) >= total)
        .count();
    if parts.len() == named + 1 && named < max {
        named + 1
    } else {
        named
    }
}

/// Keeps the first `named` parts and merges the rest into one "N more" part.
fn merge_rest(mut parts: Vec<Segment>, named: usize, color: Color32) -> Vec<Segment> {
    if parts.len() <= named {
        return parts;
    }
    let rest = parts.split_off(named);
    // List what is inside, biggest first, so nothing is hidden behind "more".
    const LISTED: usize = 8;
    let mut hover: Vec<String> = rest
        .iter()
        .take(LISTED)
        .map(|s| format!("{}  {}", s.label, format::bytes(s.size)))
        .collect();
    if rest.len() > LISTED {
        hover.push(format!(
            "and {} more",
            format::count((rest.len() - LISTED) as u64)
        ));
    }
    parts.push(Segment {
        label: format!("{} more", format::count(rest.len() as u64)),
        color,
        size: rest.iter().map(|s| s.size).sum(),
        hover: hover.join("\n"),
    });
    parts
}

/// Below this window height the results screen packs tighter (a one-line legend, a
/// one-line selection bar), so the folder list keeps room for several rows.
const COMPACT_HEIGHT: f32 = 700.0;

fn compact(ui: &Ui) -> bool {
    ui.ctx().content_rect().height() < COMPACT_HEIGHT
}

/// The strip under the folder list: the selected item (name, size, kind and where it is)
/// and what can be done with it. On a short window it is a single line.
pub fn selection_bar(ui: &mut Ui, scan: Scan, view: &View, actions: &mut Vec<Action>) {
    let Scan {
        tree, collected, ..
    } = scan;
    let p = theme::palette(ui.ctx());
    let compact = compact(ui);
    ui.add_space(if compact { 8.0 } else { 12.0 });
    let Some(id) = view.selected.filter(|&id| tree.contains(id)) else {
        ui.horizontal(|ui| {
            ui.set_min_height(if compact { 28.0 } else { 58.0 });
            ui.add_space(16.0);
            ui.label(
                RichText::new("Select an item to act on it. Right-click for more.")
                    .color(p.text_muted),
            );
        });
        ui.add_space(if compact { 8.0 } else { 12.0 });
        return;
    };
    let node = tree.node(id);
    let kind_label = if node.kind == NodeKind::Dir {
        "Folder"
    } else {
        theme::type_label(node.file_type)
    };
    if !compact {
        // The name, size and kind, then where it is.
        ui.horizontal(|ui| {
            ui.spacing_mut().interact_size.y = 18.0;
            ui.add_space(16.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(16.0);
                ui.label(
                    RichText::new(kind_label)
                        .font(theme::regular(12.0))
                        .color(p.text_faint),
                );
                ui.add_space(8.0);
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add(
                        egui::Label::new(RichText::new(tree.name(id)).font(theme::semibold(14.0)))
                            .truncate(),
                    );
                    ui.label(
                        RichText::new(format::bytes(node.size))
                            .font(theme::mono(12.0))
                            .color(p.text_muted),
                    );
                });
            });
        });
        egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(16, 0))
            .show(ui, |ui| {
                let path = tree.path(id).display().to_string();
                ui.add(
                    egui::Label::new(
                        RichText::new(path)
                            .font(theme::mono(11.0))
                            .color(p.text_faint),
                    )
                    .truncate(),
                );
            });
        ui.add_space(8.0);
    }
    ui.horizontal(|ui| {
        ui.add_space(16.0);
        ui.spacing_mut().item_spacing.x = 6.0;
        if !compact {
            buttons_left(ui, id, actions);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(16.0);
            let in_cleanup = collected.contains(&id);
            let (label, kind) = if in_cleanup {
                ("Remove from Cleanup", Kind::AccentOutline)
            } else {
                ("Add to Cleanup", Kind::Accent)
            };
            let response = widgets::button_sized(ui, label, kind, id != Tree::ROOT, 28.0);
            if response.clicked() {
                actions.push(Action::ToggleCleanup(id));
            }
            if id == Tree::ROOT {
                response.on_hover_text("The scanned folder itself can't be cleaned up");
            }
            if compact {
                // One line: the item on the left, everything to do with it on the right.
                ui.add_space(2.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    buttons_left_reversed(ui, id, actions);
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(tree.name(id)).font(theme::semibold(14.0)),
                            )
                            .truncate(),
                        )
                        .on_hover_text(format!(
                            "{} · {} · {}",
                            format::bytes(node.size),
                            kind_label,
                            tree.path(id).display()
                        ));
                    });
                });
            }
        });
    });
    ui.add_space(if compact { 8.0 } else { 12.0 });
}

/// Reveal and Copy Path, left to right.
fn buttons_left(ui: &mut Ui, id: crate::scan::NodeId, actions: &mut Vec<Action>) {
    let reveal = if ui.available_width() < 380.0 {
        "Reveal"
    } else {
        crate::ui::REVEAL_LABEL
    };
    if widgets::button_sized(ui, reveal, Kind::Normal, true, 28.0)
        .on_hover_text(crate::ui::REVEAL_LABEL)
        .clicked()
    {
        actions.push(Action::Reveal(id));
    }
    if widgets::button_sized(ui, "Copy Path", Kind::Normal, true, 28.0).clicked() {
        actions.push(Action::CopyPath(id));
    }
}

/// Reveal and Copy Path in a right-to-left layout (so Reveal still comes first).
fn buttons_left_reversed(ui: &mut Ui, id: crate::scan::NodeId, actions: &mut Vec<Action>) {
    if widgets::button_sized(ui, "Copy Path", Kind::Normal, true, 28.0).clicked() {
        actions.push(Action::CopyPath(id));
    }
    if widgets::button_sized(ui, "Reveal", Kind::Normal, true, 28.0)
        .on_hover_text(crate::ui::REVEAL_LABEL)
        .clicked()
    {
        actions.push(Action::Reveal(id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(sizes: &[u64]) -> Vec<Segment> {
        sizes
            .iter()
            .enumerate()
            .map(|(i, &size)| Segment {
                label: format!("part{i}"),
                color: Color32::WHITE,
                size,
                hover: String::new(),
            })
            .collect()
    }

    #[test]
    fn thin_parts_are_merged_into_one_entry() {
        // The shape of a whole Mac disk: a few big folders, then slivers.
        let sizes = [128_000, 16_900, 13_200, 10_600, 6_300, 3_500, 770, 4, 2];
        let merged = merge_rest(parts(&sizes), named_count(&parts(&sizes), 8), Color32::GRAY);
        let labels: Vec<_> = merged.iter().map(|s| s.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "part0", "part1", "part2", "part3", "part4", "part5", "3 more"
            ]
        );
        assert_eq!(merged.last().unwrap().size, 776);
        assert!(merged.last().unwrap().hover.starts_with("part6"));
    }

    #[test]
    fn the_biggest_parts_are_named_even_when_all_are_thin() {
        let sizes = [1; 200];
        assert_eq!(named_count(&parts(&sizes), 8), ALWAYS_NAMED);
    }

    #[test]
    fn a_single_leftover_keeps_its_name() {
        let sizes = [1_000, 1];
        assert_eq!(named_count(&parts(&sizes), 8), 2);
        // ...but never past the colors there are.
        let sizes = [10; 9];
        assert_eq!(named_count(&parts(&sizes), 8), 8);
    }
}
