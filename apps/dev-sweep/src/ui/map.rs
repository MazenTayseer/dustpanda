//! The map: each project (or, on the Tool caches side, each tool) as a tile sized by its
//! junk and colored by how long it has been unused; with one open, its folders. Tiles in
//! Cleanup carry a tick; the selected one is ringed.

use super::screen::{Action, Scan, Selected};
use crate::report::Tab;
use crate::rules::Section;
use eframe::egui::{self, Align2, Color32, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use kit::widgets::icons::{self, Icon};
use kit::{format, theme, widgets};
use sweep::layout::treemap::{self, squarify};
use sweep::scan::NodeId;

/// The space between tiles.
const GAP: f32 = 2.0;
/// The height of a section's name over its band, on the Tool caches side.
const BAND_LABEL: f32 = 22.0;
/// The space between two bands.
const BAND_GAP: f32 = 8.0;

/// One tile: what it stands for, its color, and its three lines.
struct Item {
    target: Selected,
    size: u64,
    color: Color32,
    name: String,
    under: String,
    in_cleanup: bool,
    /// The section of the Tool caches side it shows in, when the map is in bands.
    section: Option<Section>,
    /// Kept: drawn hatched, with a lock.
    kept: bool,
}

pub fn map(ui: &mut Ui, scan: &Scan, actions: &mut Vec<Action>) {
    let p = scan.palette;
    let side = scan.side();
    let (area, response) = ui.allocate_exact_size(ui.available_size(), Sense::CLICK);
    let pointer = response.hover_pos();
    let painter = ui.painter_at(area);

    let items: Vec<Item> = match scan.opened_group() {
        Some(rank) => side.groups[rank]
            .findings
            .iter()
            .map(|&i| {
                let finding = &side.findings[i];
                Item {
                    target: Selected::Folder(finding.id),
                    size: finding.size,
                    color: if finding.kept {
                        p.sunk
                    } else {
                        scan.group_color(rank)
                    },
                    name: scan.folder_name(finding.id),
                    under: finding.regenerate().to_string(),
                    in_cleanup: scan.collected.contains(&finding.id),
                    section: None,
                    kept: finding.kept,
                }
            })
            .collect(),
        None => {
            let mut items = Vec::new();
            for (rank, group) in side.groups.iter().enumerate() {
                let ids: Vec<NodeId> = side.ids_of(rank);
                let used = match group.last_touched {
                    0 => "Last used: unknown".into(),
                    t if scan.now.saturating_sub(t) < 86_400 => "Used today".into(),
                    t => format::ago(scan.now.saturating_sub(t)),
                };
                let rows = group
                    .findings
                    .iter()
                    .filter(|&&i| !side.findings[i].kept)
                    .count();
                if group.size > 0 {
                    items.push(Item {
                        target: Selected::Project(group.id),
                        size: group.size,
                        color: scan.group_color(rank),
                        name: scan.group_name(rank),
                        under: match (group.section, rows) {
                            (Some(section), n) if n > 1 => {
                                format!("{n} {}s · {used}", section.item())
                            }
                            _ => used,
                        },
                        in_cleanup: !ids.is_empty()
                            && ids.iter().all(|id| scan.collected.contains(id)),
                        section: group.section,
                        kept: false,
                    });
                }
                // What a tool keeps is a hatched tile of its own beside it.
                for &i in &group.findings {
                    let finding = &side.findings[i];
                    if !finding.kept {
                        continue;
                    }
                    let name = scan.folder_name(finding.id);
                    let tool = scan.group_name(rank);
                    items.push(Item {
                        target: Selected::Folder(finding.id),
                        size: finding.size,
                        color: p.sunk,
                        name: if name.to_lowercase().contains(&tool.to_lowercase()) {
                            name
                        } else {
                            format!("{tool} {}", name.to_lowercase())
                        },
                        under: "Kept: holds your data".into(),
                        in_cleanup: false,
                        section: group.section,
                        kept: true,
                    });
                }
            }
            items
        }
    };

    let largest = items.iter().map(|i| (i.name.clone(), i.size));
    let what = match (scan.opened_group(), scan.view.tab) {
        (Some(rank), _) => format!("Map of {}", scan.group_name(rank)),
        (None, Tab::Projects) => "Map of build folders by project".to_string(),
        (None, Tab::Caches) => "Map of tool caches by tool".to_string(),
    };
    let largest = kit::a11y::largest(largest, items.len());
    kit::a11y::name_chart(&response, format!("{what}: {largest}"));

    // On the Tool caches side, each section is a band of its own, as tall as its share,
    // with its name and total over it.
    let banded = scan.view.tab == Tab::Caches && scan.opened_group().is_none();
    let mut tiles = vec![Rect::NOTHING; items.len()];
    if banded {
        let sections: Vec<(Section, u64)> = Section::ALL
            .iter()
            .map(|&s| {
                (
                    s,
                    items
                        .iter()
                        .filter(|i| i.section == Some(s))
                        .map(|i| i.size)
                        .sum(),
                )
            })
            .filter(|&(_, size)| size > 0)
            .collect();
        let n = sections.len() as f32;
        let room = (area.height() - n * BAND_LABEL - (n - 1.0) * BAND_GAP).max(0.0);
        // Every band is at least tall enough to show a row of names.
        let heights = band_heights(&sections.iter().map(|s| s.1).collect::<Vec<_>>(), room);
        let mut y = area.top();
        for ((section, _), height) in sections.into_iter().zip(heights) {
            let label = Rect::from_min_size(pos2(area.left(), y), vec2(area.width(), BAND_LABEL));
            band_label(
                &painter,
                label,
                section,
                side.section_size(section),
                side.section_kept(section),
                p,
            );
            y += BAND_LABEL;
            let band = Rect::from_min_size(pos2(area.left(), y), vec2(area.width(), height));
            let members: Vec<usize> = (0..items.len())
                .filter(|&i| items[i].section == Some(section))
                .collect();
            let sizes: Vec<u64> = members.iter().map(|&i| items[i].size).collect();
            let outer = Rect::from_min_max(band.min, band.max + vec2(GAP, GAP));
            for (&i, tile) in members.iter().zip(squarify(&sizes, to_layout(outer))) {
                tiles[i] = from_layout(&tile);
            }
            y += height + BAND_GAP;
        }
    } else {
        let sizes: Vec<u64> = items.iter().map(|i| i.size).collect();
        let outer = Rect::from_min_max(area.min, area.max + vec2(GAP, GAP));
        for (i, tile) in squarify(&sizes, to_layout(outer)).iter().enumerate() {
            tiles[i] = from_layout(tile);
        }
    }
    let mut hovered: Option<(usize, Rect)> = None;
    let mut selected: Option<Rect> = None;

    for (index, (item, &tile)) in items.iter().zip(&tiles).enumerate() {
        let tile = Rect::from_min_max(tile.min, tile.max - vec2(GAP, GAP));
        if tile.width() < 1.0 || tile.height() < 1.0 {
            continue;
        }
        painter.rect_filled(tile, theme::radius::TILE, item.color);
        if item.kept {
            hatch(&painter, tile, p);
        }
        if pointer.is_some_and(|at| tile.contains(at)) {
            hovered = Some((index, tile));
        }
        label(&painter, tile, item, p);
        if item.in_cleanup {
            painter.rect_stroke(
                tile,
                theme::radius::TILE,
                Stroke::new(2.5, p.got),
                StrokeKind::Inside,
            );
            if tile.width() >= 26.0 && tile.height() >= 26.0 {
                let badge = Rect::from_min_size(tile.max - vec2(22.0, 22.0), vec2(16.0, 16.0));
                widgets::paint_tick_badge(&painter, badge, p);
            }
        }
        if scan.view.selected == Some(item.target) {
            selected = Some(tile);
        }
    }
    if let Some((_, rect)) = hovered {
        painter.rect_stroke(
            rect,
            theme::radius::TILE,
            Stroke::new(1.5, p.text.gamma_multiply(0.6)),
            StrokeKind::Inside,
        );
    }
    if let Some(rect) = selected {
        painter.rect_stroke(
            rect,
            theme::radius::TILE,
            Stroke::new(3.0, p.text),
            StrokeKind::Inside,
        );
        painter.rect_stroke(
            rect.shrink(3.0),
            theme::radius::TILE,
            Stroke::new(1.0, p.map_bg()),
            StrokeKind::Inside,
        );
    }

    // Hovering names the tile; clicking selects it; double-clicking a project opens it.
    let Some((index, _)) = hovered else { return };
    let item = &items[index];
    let response = response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_ui(|ui| {
            ui.label(egui::RichText::new(&item.name).font(theme::text::strong()));
            ui.label(format!("{} · {}", format::bytes(item.size), item.under));
            if let Selected::Project(_) = item.target {
                ui.label(egui::RichText::new("Double-click to open").color(p.text_muted));
            }
        });
    if widgets::command_clicked(&response) && !item.kept {
        actions.push(Action::ToggleCleanup(item.target));
    } else if response.double_clicked() {
        if let Selected::Project(id) = item.target {
            actions.push(Action::Open(Some(id)));
        }
    } else if response.clicked() {
        actions.push(Action::Select(item.target));
    }
}

/// Diagonal stripes over a kept tile, and its outline.
fn hatch(painter: &egui::Painter, tile: Rect, p: &theme::Palette) {
    let clipped = painter.with_clip_rect(tile.intersect(painter.clip_rect()));
    let stroke = Stroke::new(4.0, p.tm_stripe);
    let mut x = tile.left() - tile.height();
    while x < tile.right() {
        clipped.line_segment(
            [pos2(x, tile.bottom()), pos2(x + tile.height(), tile.top())],
            stroke,
        );
        x += 12.0;
    }
    painter.rect_stroke(
        tile,
        theme::radius::TILE,
        Stroke::new(1.0, p.border_strong),
        StrokeKind::Inside,
    );
}

/// The smallest band: room for one line of names.
const MIN_BAND: f32 = 30.0;

/// Each band's height out of `room`, by its share of `sizes`, but never below
/// `MIN_BAND`; the larger bands give up what the small ones need.
fn band_heights(sizes: &[u64], room: f32) -> Vec<f32> {
    let mut floor = vec![false; sizes.len()];
    loop {
        let fixed = floor.iter().filter(|&&f| f).count() as f32 * MIN_BAND;
        let free: u64 = sizes
            .iter()
            .zip(&floor)
            .filter(|(_, f)| !**f)
            .map(|(s, _)| s)
            .sum();
        let heights: Vec<f32> = sizes
            .iter()
            .zip(&floor)
            .map(|(&s, &f)| {
                if f {
                    MIN_BAND
                } else {
                    (room - fixed).max(0.0) * s as f32 / free.max(1) as f32
                }
            })
            .collect();
        let mut changed = false;
        for (i, h) in heights.iter().enumerate() {
            if !floor[i] && *h < MIN_BAND {
                floor[i] = true;
                changed = true;
            }
        }
        if !changed || floor.iter().all(|&f| f) {
            return heights;
        }
    }
}

/// A band's heading: the section's name and what it holds.
fn band_label(
    painter: &egui::Painter,
    rect: Rect,
    section: Section,
    size: u64,
    kept: u64,
    p: &theme::Palette,
) {
    let y = rect.center().y - 1.0;
    let name = painter.text(
        pos2(rect.left() + 2.0, y),
        Align2::LEFT_CENTER,
        section.label(),
        theme::text::caption_strong(),
        p.text_muted,
    );
    let size = painter.text(
        pos2(name.right() + 8.0, y),
        Align2::LEFT_CENTER,
        format::bytes(size),
        theme::text::caption_strong(),
        p.text_muted,
    );
    if kept > 0 {
        painter.text(
            pos2(size.right() + 8.0, y),
            Align2::LEFT_CENTER,
            format!("+ {} kept", format::bytes(kept)),
            theme::text::caption(),
            p.text_muted,
        );
    }
}

/// The tile's name, size and line under them, as large as the tile allows.
fn label(painter: &egui::Painter, tile: Rect, item: &Item, p: &theme::Palette) {
    let ink = if item.kept {
        p.text_muted
    } else {
        p.ink_on(item.color)
    };
    let large = tile.width() >= 120.0 && tile.height() >= 80.0;
    let (name_font, size_font, under_font, pad) = if large {
        (
            theme::semibold(15.0),
            theme::heavy(20.0),
            theme::text::small(),
            10.0,
        )
    } else {
        (
            theme::text::caption_strong(),
            theme::text::caption_strong(),
            theme::text::caption(),
            6.0,
        )
    };
    if tile.width() < 44.0 || tile.height() < 20.0 {
        return;
    }
    let room = tile.width() - 2.0 * pad;
    let mut y = tile.top() + pad - 2.0;
    // A kept tile starts with a lock.
    let lock = if item.kept { name_font.size + 4.0 } else { 0.0 };
    let name = widgets::text_line(painter, &item.name, name_font.clone(), ink, room - lock);
    let line = name.size().y;
    if item.kept {
        let at = pos2(tile.left() + pad + name_font.size / 2.0, y + line / 2.0);
        icons::paint(
            painter,
            Rect::from_center_size(at, vec2(name_font.size, name_font.size)),
            Icon::Lock,
            ink,
        );
    }
    painter.galley(pos2(tile.left() + pad + lock, y), name, ink);
    y += line;
    if tile.bottom() - y < line {
        return;
    }
    let size = painter.text(
        pos2(tile.left() + pad, y),
        Align2::LEFT_TOP,
        format::bytes(item.size),
        size_font,
        ink,
    );
    y = size.bottom() + 2.0;
    if tile.bottom() - y < 18.0 {
        return;
    }
    let under = widgets::text_line(painter, &item.under, under_font, ink, room);
    painter.galley(pos2(tile.left() + pad, y), under, ink);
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

#[cfg(test)]
mod tests {
    use super::{MIN_BAND, band_heights};

    #[test]
    fn small_bands_keep_a_row_of_names_and_the_rest_share_what_is_left() {
        let heights = band_heights(&[1000, 1, 500], 400.0);
        assert!((heights.iter().sum::<f32>() - 400.0).abs() < 0.01);
        assert_eq!(heights[1], MIN_BAND);
        assert!((heights[0] / heights[2] - 2.0).abs() < 0.01);
    }
}
