//! The treemap: each project is a block sized by its junk, with its junk folders inside as
//! tiles in their bin colors. Gathered folders are struck through with stripes.

use super::app::{Action, Scan, Selected};
use eframe::egui::{self, Align2, Color32, Rect, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
use kit::{format, theme, widgets};
use sweep::layout::treemap::{self, squarify};
use sweep::scan::NodeId;

/// The strip with a project's name at the top of its block.
const HEADER: f32 = 20.0;

pub fn map(ui: &mut Ui, scan: &Scan, actions: &mut Vec<Action>) {
    let p = scan.palette;
    let report = scan.report;
    let area = ui.max_rect();
    let response = ui.interact(area, ui.scope_id().with("treemap"), Sense::click());
    let pointer = response.hover_pos();
    let painter = ui.painter_at(area);

    let sizes: Vec<u64> = report.projects.iter().map(|p| p.size).collect();
    let blocks = squarify(&sizes, to_layout(area));
    let mut hovered: Option<Selected> = None;
    let mut selected_rect: Option<Rect> = None;

    for (rank, (project, block)) in report.projects.iter().zip(&blocks).enumerate() {
        let block = from_layout(block).shrink(1.5);
        if block.width() < 2.0 || block.height() < 2.0 {
            continue;
        }
        painter.rect_filled(block, 3, p.tm_folder);
        let labeled = block.width() >= 60.0 && block.height() >= HEADER + 24.0;
        let inner = if labeled {
            let header = Rect::from_min_size(block.min, vec2(block.width(), HEADER));
            let name = widgets::text_line(
                &painter,
                format!(
                    "{} · {}",
                    scan.project_name(project.id),
                    format::bytes(project.size)
                ),
                theme::medium(12.0),
                p.text,
                header.width() - 12.0,
            );
            painter.galley(
                pos2(header.left() + 6.0, header.center().y - name.size().y / 2.0),
                name,
                p.text,
            );
            if pointer.is_some_and(|at| header.contains(at)) {
                hovered = Some(Selected::Project(project.id));
            }
            Rect::from_min_max(
                pos2(block.left() + 2.0, header.bottom()),
                block.max - vec2(2.0, 2.0),
            )
        } else {
            block.shrink(1.0)
        };
        if scan.view.selected == Some(Selected::Project(project.id)) {
            selected_rect = Some(block);
        }

        let folders: Vec<NodeId> = project
            .findings
            .iter()
            .map(|&i| report.findings[i].id)
            .collect();
        let sizes: Vec<u64> = project
            .findings
            .iter()
            .map(|&i| report.findings[i].size)
            .collect();
        let tiles = squarify(&sizes, to_layout(inner));
        for (&id, tile) in folders.iter().zip(&tiles) {
            let tile = from_layout(tile).shrink(0.75);
            if tile.width() < 1.0 || tile.height() < 1.0 {
                continue;
            }
            let bin = scan.folder_bin(id).unwrap_or(rank.min(7));
            let fill = p.data_color(bin);
            painter.rect_filled(tile, 2, fill);
            let is_hovered = pointer.is_some_and(|at| tile.contains(at)) && hovered.is_none();
            if is_hovered {
                hovered = Some(Selected::Folder(id));
                painter.rect_filled(tile, 2, p.tm_hover);
            }
            if scan.collected.contains(&id) {
                stripes(&painter, tile, p.ink_on(fill).gamma_multiply(0.45));
            }
            if tile.width() >= 56.0 && tile.height() >= 18.0 {
                let ink = p.ink_on(fill);
                let name = widgets::text_line(
                    &painter,
                    scan.folder_name(id),
                    theme::medium(11.0),
                    ink,
                    tile.width() - 10.0,
                );
                painter.galley(pos2(tile.left() + 5.0, tile.top() + 4.0), name, ink);
                if tile.height() >= 34.0 {
                    let size = report.finding(id).map_or(0, |f| f.size);
                    painter.text(
                        pos2(tile.left() + 5.0, tile.top() + 19.0),
                        Align2::LEFT_TOP,
                        format::bytes(size),
                        theme::mono(10.0),
                        ink.gamma_multiply(0.8),
                    );
                }
            }
            if scan.view.selected == Some(Selected::Folder(id)) {
                selected_rect = Some(tile);
            }
        }
    }
    if let Some(rect) = selected_rect {
        painter.rect_stroke(rect, 2, Stroke::new(2.0, p.text), StrokeKind::Outside);
    }

    // Hovering explains the tile; clicking selects it.
    let Some(target) = hovered else { return };
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    let response = match target {
        Selected::Folder(id) => {
            let finding = report.finding(id);
            response.on_hover_ui(|ui| {
                ui.label(egui::RichText::new(scan.folder_name(id)).font(theme::semibold(13.0)));
                if let Some(f) = finding {
                    ui.label(format!(
                        "{} · {}",
                        format::bytes(f.size),
                        f.rule.ecosystem.label()
                    ));
                    ui.label(
                        egui::RichText::new(format!("Comes back with: {}", f.rule.regenerate))
                            .color(p.text_muted),
                    );
                }
                if scan.collected.contains(&id) {
                    ui.label(egui::RichText::new("In Cleanup").color(p.accent));
                }
            })
        }
        Selected::Project(id) => response.on_hover_text(scan.tree.path(id).display().to_string()),
    };
    if response.clicked() {
        actions.push(Action::Select(target));
    }
    if response.double_clicked() {
        actions.push(Action::ToggleCleanup(target));
    }
}

/// Diagonal stripes across a gathered tile.
fn stripes(painter: &egui::Painter, rect: Rect, color: Color32) {
    let painter = painter.with_clip_rect(rect);
    let step = 7.0;
    let mut x = rect.left() - rect.height();
    while x < rect.right() {
        painter.add(Shape::line_segment(
            [pos2(x, rect.bottom()), pos2(x + rect.height(), rect.top())],
            Stroke::new(1.5, color),
        ));
        x += step;
    }
}

fn to_layout(r: Rect) -> treemap::Rect {
    treemap::Rect {
        x: r.left() as f64,
        y: r.top() as f64,
        w: r.width() as f64,
        h: r.height() as f64,
    }
}

fn from_layout(r: &treemap::Rect) -> Rect {
    Rect::from_min_size(pos2(r.x as f32, r.y as f32), vec2(r.w as f32, r.h as f32))
}
