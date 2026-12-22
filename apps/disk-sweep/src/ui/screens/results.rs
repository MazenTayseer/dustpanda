//! The results screen around the list and the map: the summary header above the map,
//! and the details strip under the folder list.

use crate::ui::views::View;
use crate::ui::widgets::{self, Kind};
use crate::ui::{Action, Scan, format, theme};
use eframe::egui::{self, Align2, Rect, RichText, Sense, Ui, pos2, vec2};
use kit::theme::space;
use std::time::Duration;
use sweep::scan::{NodeKind, Summary, Tree};
use sweep::system::protection::Protection;
use sweep::system::volumes::Volume;

/// How tall the header is.
pub const HEADER_HEIGHT: f32 = 78.0;

/// The header over the map: the shown folder's total, large, a line of facts, and the
/// size legend on the right.
#[allow(clippy::too_many_arguments)]
pub fn header(
    ui: &mut Ui,
    scan: Scan,
    summary: &Summary,
    view: &View,
    duration: Option<Duration>,
    volume: Option<&Volume>,
    actions: &mut Vec<Action>,
) {
    let tree = scan.tree;
    let p = theme::palette(ui.ctx());
    let folder = tree.node(view.zoom);
    let is_root = view.zoom == Tree::ROOT;
    let (top, _) =
        ui.allocate_exact_size(vec2(ui.available_width(), HEADER_HEIGHT), Sense::hover());
    let painter = ui.painter();

    // The legend takes the right side when there is room for it.
    let legend_width = (top.width() * 0.46).clamp(0.0, 440.0);
    let has_legend = legend_width >= 320.0;
    let text_right = if has_legend {
        top.right() - legend_width - 28.0
    } else {
        top.right()
    };
    if has_legend {
        let legend = Rect::from_min_size(
            pos2(top.right() - legend_width, top.top() + 8.0),
            vec2(legend_width, widgets::LEGEND_HEIGHT),
        );
        widgets::paint_legend(
            painter,
            legend,
            p.size_legend,
            &p.size,
            scan.coloring.ramp.labels(),
            p,
        );
    }

    // "306 GB in sam": the total, then where.
    let (value, unit) = format::split_bytes(folder.size);
    let total = painter.layout_no_wrap(format!("{value} {unit}"), theme::text::display(), p.text);
    let total_rect = Rect::from_min_size(pos2(top.left(), top.top() + 2.0), total.size());
    let total_width = total.size().x;
    painter.galley(total_rect.min, total, p.text);
    let whole_disk =
        volume.filter(|v| is_root && std::path::Path::new(&v.mount_point) == summary.root_path);
    let name = if let Some(disk) = whole_disk {
        disk.name.clone()
    } else if is_root {
        crate::ui::file_name(&summary.root_path)
    } else {
        tree.name(view.zoom)
    };
    let where_ = widgets::text_line(
        painter,
        format!("in {name}"),
        theme::text::display_place(),
        p.text,
        (text_right - top.left() - total_width - 10.0).max(10.0),
    );
    painter.galley(
        pos2(
            top.left() + total_width + 10.0,
            total_rect.bottom() - where_.size().y - 5.0,
        ),
        where_,
        p.text,
    );

    // The facts: files and free space for the scan; the share of it for a folder inside.
    let meta = if is_root {
        let mut meta = format::plural(folder.file_count, "file");
        if let Some(volume) = volume {
            meta += &format!(" · {} free", format::bytes(volume.available_bytes));
        }
        meta
    } else {
        let share = folder.size as f64 * 100.0 / tree.node(Tree::ROOT).size.max(1) as f64;
        format!(
            "{} of {} · {}",
            format::percent(share).replace(".0%", "%"),
            crate::ui::file_name(&summary.root_path),
            format::plural(folder.file_count, "file")
        )
    };
    let meta_rect = painter.text(
        pos2(top.left(), total_rect.bottom() + 12.0),
        Align2::LEFT_CENTER,
        meta,
        theme::text::body(),
        p.text_muted,
    );
    if is_root {
        let mut details = format::plural(summary.dir_count, "folder");
        if let Some(d) = duration {
            details += &format!(" · scanned in {:.1} s", d.as_secs_f32());
        }
        ui.interact(meta_rect, ui.scope_id().with("meta"), Sense::hover())
            .on_hover_text(details);
    }
    // What the folders don't show ends the same line, as a link to the explanation: the
    // hidden space of a whole disk, or the locked folders.
    let missing = match summary.hidden {
        Some(space) => Some((
            format!("{} hidden", format::bytes(space.hidden)),
            Action::ShowHiddenSpace,
        )),
        None if summary.unreadable_count > 0 => Some((
            format::plural(summary.unreadable_count, "locked folder"),
            Action::ShowLocked,
        )),
        None => None,
    };
    if let Some((text, action)) = missing.filter(|_| is_root) {
        let dot = painter.text(
            pos2(meta_rect.right(), meta_rect.center().y),
            Align2::LEFT_CENTER,
            " · ",
            theme::text::body(),
            p.text_muted,
        );
        let link = painter.layout_no_wrap(text.clone(), theme::text::body(), p.text);
        let link_rect = Rect::from_min_size(
            pos2(dot.right(), meta_rect.center().y - link.size().y / 2.0),
            link.size(),
        );
        painter.galley(link_rect.min, link, p.text);
        let response = ui
            .interact(link_rect, ui.scope_id().with("missing"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, &text));
        ui.painter().hline(
            link_rect.x_range(),
            link_rect.bottom(),
            egui::Stroke::new(if response.hovered() { 1.5 } else { 1.0 }, p.text),
        );
        if response.clicked() {
            actions.push(action);
        }
    }
}

/// Below this window height the folder panel packs tighter: the details strip leaves
/// out the path, so the list keeps room for several rows.
const COMPACT_HEIGHT: f32 = 700.0;

fn compact(ui: &Ui) -> bool {
    ui.ctx().content_rect().height() < COMPACT_HEIGHT
}

/// The strip under the folder list: the selected item (name, size, and where it is, or
/// why it has to stay) and what can be done with it.
pub fn selection_bar(
    ui: &mut Ui,
    scan: Scan,
    view: &View,
    protection: Option<&Protection>,
    actions: &mut Vec<Action>,
) {
    let Scan {
        tree, collected, ..
    } = scan;
    let p = theme::palette(ui.ctx());
    let compact = compact(ui);
    let side = space::INSET;
    ui.painter().hline(
        ui.max_rect().x_range(),
        ui.max_rect().top(),
        egui::Stroke::new(1.0, p.border),
    );
    ui.add_space(space::INSET);
    let Some(id) = view.selected.filter(|&id| tree.contains(id)) else {
        egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(side as i8, 0))
            .show(ui, |ui| {
                ui.label(
                    RichText::new("Select an item to act on it. Right-click for more.")
                        .color(p.text_muted),
                );
            });
        ui.add_space(space::INSET);
        return;
    };
    let node = tree.node(id);
    if node.flags.hidden_space {
        hidden_space(ui, tree.name(id), node.size, actions);
        return;
    }
    let name = if id == Tree::ROOT {
        crate::ui::file_name(&tree.root_path)
    } else {
        tree.name(id)
    };

    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(side as i8, 0))
        .show(ui, |ui| {
            let width = ui.available_width();
            widgets::name_and_size(ui, name, node.size, width);
        });
    // Why it has to stay, or where it is.
    let blocked = match protection {
        Some(Protection::Blocked(why)) => Some(why.as_str()),
        _ if id == Tree::ROOT => {
            Some("This is the folder you scanned. You can remove what is inside it.")
        }
        _ => None,
    };
    if !compact || blocked.is_some() {
        egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(side as i8, 0))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                if let Some(why) = blocked {
                    ui.label(
                        RichText::new(why)
                            .font(theme::regular(12.5))
                            .color(p.text_muted),
                    );
                }
                if !compact {
                    let path = tree.path(id).display().to_string();
                    let shown = match node.kind {
                        NodeKind::Dir => path,
                        _ => tree
                            .path(id)
                            .parent()
                            .map_or(path, |parent| parent.display().to_string()),
                    };
                    ui.add(
                        egui::Label::new(
                            RichText::new(shown)
                                .font(theme::regular(12.5))
                                .color(p.text_muted),
                        )
                        .truncate(),
                    );
                }
            });
    }
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.add_space(side);
        ui.spacing_mut().item_spacing.x = 8.0;
        let reveal = if ui.available_width() < 300.0 {
            "Reveal"
        } else {
            crate::ui::REVEAL_LABEL
        };
        if widgets::button_sized(ui, reveal, Kind::Normal, true, 32.0)
            .on_hover_text(crate::ui::REVEAL_LABEL)
            .clicked()
        {
            actions.push(Action::Reveal(id));
        }
        if widgets::button_sized(ui, "Copy Path", Kind::Normal, true, 32.0).clicked() {
            actions.push(Action::CopyPath(id));
        }
    });
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.add_space(side);
        let in_cleanup = collected.contains(&id);
        let (label, kind) = if in_cleanup {
            ("Remove from Cleanup", Kind::AccentOutline)
        } else {
            ("Add to Cleanup", Kind::Primary)
        };
        let width = ui.available_width() - side;
        ui.scope(|ui| {
            ui.set_width(width);
            let enabled = blocked.is_none() || in_cleanup;
            let response = widgets::button_wide(ui, label, kind, enabled, width);
            if response.clicked() {
                actions.push(Action::ToggleCleanup(id));
            }
            if let Some(why) = blocked.filter(|_| !enabled) {
                response.on_disabled_hover_text(why);
            }
        });
    });
    ui.add_space(space::INSET);
}

/// The strip for the hidden space: there is nothing to gather or show in Finder, only to
/// explain.
fn hidden_space(ui: &mut Ui, name: String, size: u64, actions: &mut Vec<Action>) {
    let p = theme::palette(ui.ctx());
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(space::INSET as i8, 0))
        .show(ui, |ui| {
            let width = ui.available_width();
            widgets::name_and_size(ui, name, size, width);
            ui.label(
                RichText::new("In use on this disk, but not in any folder Tidybara could read.")
                    .font(theme::text::small())
                    .color(p.text_muted),
            );
            ui.add_space(4.0);
            let see = widgets::button_wide(ui, "See What’s in It", Kind::Normal, true, width);
            if see.clicked() {
                actions.push(Action::ShowHiddenSpace);
            }
        });
    ui.add_space(space::INSET);
}
