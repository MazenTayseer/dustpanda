//! The first screen: pick a disk, the home folder, a recent scan, or any folder.

use crate::ui::widgets::icons::{self, Icon};
use crate::ui::widgets::{self, Kind};
use crate::ui::{Action, Places, RecentScan, file_name, format, theme};
use eframe::egui::{
    self, Align2, Color32, Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};
use std::path::PathBuf;

const MAX_WIDTH: f32 = 900.0;

/// A card for one place to scan.
struct Card {
    icon: Icon,
    name: String,
    kind: &'static str,
    figure: String,
    figure_note: String,
    /// How full the disk is, for disks.
    fraction: Option<f32>,
    foot: String,
    path: PathBuf,
}

pub fn show(
    ui: &mut Ui,
    places: &Places,
    recent: &[RecentScan],
    now: u64,
    actions: &mut Vec<Action>,
) {
    let p = theme::palette(ui.ctx());
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        let width = ui.available_width().min(MAX_WIDTH);
        let side = (ui.available_width() - width) / 2.0;
        ui.add_space(28.0);
        ui.vertical_centered(|ui| {
            let (mark, _) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::hover());
            widgets::paint_mark(ui.painter(), mark);
            ui.add_space(12.0);
            ui.label(RichText::new("See what's using your space").font(theme::semibold(32.0)));
            ui.add_space(6.0);
            ui.label(
                RichText::new("Pick a disk or folder. Disk Sweep only reads while it scans; nothing changes\nuntil you choose to move something to the Trash.")
                    .font(theme::regular(14.0))
                    .color(p.text_muted),
            );
        });
        ui.add_space(36.0);

        let cards = cards(places, recent);
        let columns = ((width + 16.0) / 256.0).floor().clamp(1.0, 3.0) as usize;
        let card_width = (width - 16.0 * (columns - 1) as f32) / columns as f32;
        for row in cards.chunks(columns) {
            let row_width = row.len() as f32 * card_width + (row.len() - 1) as f32 * 16.0;
            ui.horizontal(|ui| {
                ui.add_space(side + (width - row_width) / 2.0);
                ui.spacing_mut().item_spacing.x = 16.0;
                for card in row {
                    if show_card(ui, card, card_width).clicked() {
                        actions.push(Action::Scan(card.path.clone()));
                    }
                }
            });
            ui.add_space(16.0);
        }

        ui.add_space(20.0);
        ui.vertical_centered(|ui| {
            ui.horizontal(|ui| {
                let note = "or drop a folder onto this window";
                let note_width = ui.painter().layout_no_wrap(note.into(), theme::regular(13.0), Color32::PLACEHOLDER).size().x;
                ui.add_space((ui.available_width() - note_width - 150.0) / 2.0);
                if widgets::button_sized(ui, "Choose a Folder…", Kind::Primary, true, 36.0).clicked() {
                    actions.push(Action::ChooseFolder);
                }
                ui.label(RichText::new(note).color(p.text_muted));
            });
        });
        if crate::ui::MAC {
            // macOS hides some folders until the app is allowed in; say how up front.
            ui.add_space(14.0);
            ui.vertical_centered(|ui| {
                if widgets::link(ui, "How to let Disk Sweep scan protected folders (Full Disk Access)", 13.0).clicked() {
                    actions.push(Action::ShowFullDiskAccess);
                }
            });
        }

        if !recent.is_empty() {
            ui.add_space(40.0);
            ui.horizontal(|ui| {
                ui.add_space(side + 10.0);
                ui.label(RichText::new("Recent").font(theme::medium(11.0)).color(p.text_faint));
            });
            ui.add_space(4.0);
            for scan in recent {
                ui.horizontal(|ui| {
                    ui.add_space(side);
                    if recent_row(ui, scan, now, width).clicked() {
                        actions.push(Action::Scan(scan.path.clone()));
                    }
                });
            }
        }
        ui.add_space(32.0);
    });
}

fn cards(places: &Places, recent: &[RecentScan]) -> Vec<Card> {
    let mut cards: Vec<Card> = places
        .volumes
        .iter()
        .map(|v| {
            let used = v.total_bytes.saturating_sub(v.available_bytes);
            Card {
                icon: Icon::Disk,
                name: v.name.clone(),
                kind: if v.removable {
                    "External"
                } else if v.mount_point == "/" {
                    "Internal"
                } else {
                    "Disk"
                },
                figure: format::bytes(v.available_bytes),
                figure_note: format!("free of {}", format::bytes(v.total_bytes)),
                fraction: Some(used as f32 / v.total_bytes.max(1) as f32),
                foot: format!("{} used", format::bytes(used)),
                path: v.mount_point.clone().into(),
            }
        })
        .collect();
    if let Some(home) = &places.home {
        let last = recent.iter().find(|r| &r.path == home);
        cards.push(Card {
            icon: Icon::Home,
            name: "Home".into(),
            kind: "Folder",
            figure: last.map_or_else(|| file_name(home), |r| format::bytes(r.total_size)),
            figure_note: if last.is_some() {
                "at last scan".into()
            } else {
                "your files".into()
            },
            fraction: None,
            foot: home.display().to_string(),
            path: home.clone(),
        });
    }
    cards
}

fn show_card(ui: &mut Ui, card: &Card, width: f32) -> egui::Response {
    let p = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(vec2(width, 178.0), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Scan {}", card.name))
    });
    let painter = ui.painter();
    let border = if response.hovered() {
        p.border_strong
    } else {
        p.border
    };
    painter.rect(
        rect,
        theme::RADIUS_PANEL,
        p.bg,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    let inner = rect.shrink(20.0);

    icons::paint(
        painter,
        Rect::from_min_size(inner.min + vec2(0.0, 1.0), Vec2::splat(18.0)),
        card.icon,
        p.text_muted,
    );
    painter.text(
        inner.min + vec2(28.0, 10.0),
        Align2::LEFT_CENTER,
        &card.name,
        theme::medium(15.0),
        p.text,
    );
    painter.text(
        pos2(inner.right(), inner.top() + 10.0),
        Align2::RIGHT_CENTER,
        card.kind,
        theme::regular(11.0),
        p.text_muted,
    );

    let figure = painter.layout_no_wrap(card.figure.clone(), theme::medium(28.0), p.text);
    let baseline = inner.top() + 66.0;
    let figure_width = figure.size().x;
    painter.galley(
        pos2(inner.left(), baseline - figure.size().y + 6.0),
        figure,
        p.text,
    );
    painter.text(
        pos2(inner.left() + figure_width + 6.0, baseline),
        Align2::LEFT_BOTTOM,
        &card.figure_note,
        theme::regular(13.0),
        p.text_muted,
    );

    if let Some(fraction) = card.fraction {
        let bar = Rect::from_min_size(
            pos2(inner.left(), inner.top() + 86.0),
            vec2(inner.width(), 6.0),
        );
        let fill = if card.kind == "Internal" {
            p.accent
        } else {
            p.text_faint
        };
        widgets::paint_meter(painter, bar, fraction, p.track, fill);
    }
    let foot_y = inner.bottom() - 6.0;
    let go = painter.text(
        pos2(inner.right(), foot_y),
        Align2::RIGHT_CENTER,
        "Scan",
        theme::medium(12.0),
        p.accent,
    );
    if response.hovered() {
        painter.line_segment(
            [
                go.left_bottom() + vec2(0.0, 1.0),
                go.right_bottom() + vec2(0.0, 1.0),
            ],
            Stroke::new(1.0, p.accent),
        );
    }
    let font = if card.fraction.is_some() {
        theme::regular(12.0)
    } else {
        theme::mono(11.0)
    };
    let foot = widgets::text_line(
        painter,
        &card.foot,
        font,
        p.text_muted,
        inner.width() - go.width() - 12.0,
    );
    painter.galley(
        pos2(inner.left(), foot_y - foot.size().y / 2.0),
        foot,
        p.text_muted,
    );

    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn recent_row(ui: &mut Ui, scan: &RecentScan, now: u64, width: f32) -> egui::Response {
    let p = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(vec2(width, 44.0), Sense::click());
    let painter = ui.painter();
    if response.hovered() {
        painter.rect_filled(rect, theme::RADIUS_CONTROL, p.hover);
    }
    let left = rect.left() + 10.0;
    let right = rect.right() - 10.0;
    painter.text(
        pos2(left, rect.top() + 14.0),
        Align2::LEFT_CENTER,
        file_name(&scan.path),
        theme::medium(13.0),
        p.text,
    );
    let path = widgets::text_line(
        painter,
        scan.path.display().to_string(),
        theme::regular(11.0),
        p.text_muted,
        width - 260.0,
    );
    painter.galley(pos2(left, rect.top() + 23.0), path, p.text_muted);
    painter.text(
        pos2(right, rect.center().y),
        Align2::RIGHT_CENTER,
        format::ago(now.saturating_sub(scan.scanned_at)),
        theme::regular(12.0),
        p.text_muted,
    );
    painter.text(
        pos2(right - 110.0, rect.center().y),
        Align2::RIGHT_CENTER,
        format::bytes(scan.total_size),
        theme::mono(12.0),
        p.text,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}
