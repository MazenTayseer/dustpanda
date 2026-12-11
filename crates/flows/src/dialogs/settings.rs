//! Settings: the theme, each shown as a small preview of the app, and on macOS how to
//! allow access to protected folders.

use crate::Event;
use egui::{
    self, Color32, Frame, Margin, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2,
};
use kit::theme::{self, Palette, ThemeId};
use kit::widgets::icons::Icon;
use kit::widgets::{self, Kind};

const WIDTH: f32 = 480.0;

/// The Settings dialog for app `app` (its name). `appearance` says what the theme colors
/// ("Colors for the whole app, including the treemap…").
pub fn settings(
    ctx: &egui::Context,
    app: &str,
    appearance: &str,
    current: ThemeId,
    full_disk_access: Option<bool>,
    events: &mut Vec<Event>,
) {
    let p = theme::palette(ctx);
    let frame = Frame::new()
        .fill(p.bg)
        .corner_radius(theme::RADIUS_DIALOG)
        .inner_margin(0)
        .shadow(ctx.global_style().visuals.window_shadow);
    let modal = egui::Modal::new(egui::Id::unique("settings"))
        .frame(frame)
        .backdrop_color(theme::backdrop(p))
        .show(ctx, |ui| {
            ui.set_width(WIDTH);
            Frame::new()
                .inner_margin(Margin {
                    left: 24,
                    right: 20,
                    top: 20,
                    bottom: 4,
                })
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Settings").font(theme::semibold(18.0)));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if widgets::icon_button(ui, Icon::Close, "Close settings", false, true)
                                .clicked()
                            {
                                events.push(Event::CloseDialog);
                            }
                        });
                    });
                });

            Frame::new()
                .inner_margin(Margin {
                    left: 24,
                    right: 24,
                    top: 10,
                    bottom: 24,
                })
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    ui.label(RichText::new("Appearance").font(theme::semibold(13.0)));
                    ui.label(
                        RichText::new(appearance).color(p.text_muted),
                    );
                    ui.add_space(14.0);
                    let gap = 16.0;
                    let columns = ThemeId::ALL.len() as f32;
                    let card_width = (ui.available_width() - gap * (columns - 1.0)) / columns;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for id in ThemeId::ALL {
                            if card(ui, id, id == current, card_width).clicked() && id != current {
                                events.push(Event::SetTheme(id));
                            }
                        }
                    });
                    if kit::frame::MAC {
                        ui.add_space(24.0);
                        ui.label(RichText::new("Protected folders").font(theme::semibold(13.0)));
                        if full_disk_access == Some(true) {
                            ui.label(
                                RichText::new(
                                    format!("{app} has Full Disk Access. The few folders it still can't read are locked by macOS for every app."),
                                )
                                .color(p.text_muted),
                            );
                        } else {
                            ui.label(
                                RichText::new(
                                    format!("macOS keeps some folders (Mail, Messages, other apps' data) out of scans until {app} has Full Disk Access."),
                                )
                                .color(p.text_muted),
                            );
                            ui.add_space(10.0);
                            if widgets::button_sized(ui, "How to Allow Access", Kind::Normal, true, 32.0)
                                .clicked()
                            {
                                events.push(Event::ShowFullDiskAccess);
                            }
                        }
                    }
                });
        });
    if modal.should_close() {
        events.push(Event::CloseDialog);
    }
}

/// One theme: a miniature of the app in its colors, and its name.
fn card(ui: &mut Ui, id: ThemeId, selected: bool, width: f32) -> egui::Response {
    let chrome = theme::palette(ui.ctx());
    let preview_height = 120.0;
    let (rect, response) =
        ui.allocate_exact_size(vec2(width, preview_height + 30.0), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::RadioButton, true, selected, id.name())
    });
    let preview = Rect::from_min_size(rect.min, vec2(width, preview_height));
    let painter = ui.painter();
    miniature(painter, preview, id.palette());
    let ring = if selected {
        Stroke::new(2.0, chrome.accent)
    } else if response.hovered() {
        Stroke::new(1.0, chrome.border_strong)
    } else {
        Stroke::new(1.0, chrome.border)
    };
    painter.rect_stroke(preview, theme::RADIUS_PANEL, ring, StrokeKind::Outside);
    painter.text(
        pos2(rect.left() + 2.0, preview.bottom() + 17.0),
        egui::Align2::LEFT_CENTER,
        id.name(),
        theme::medium(13.0),
        if selected {
            chrome.text
        } else {
            chrome.text_muted
        },
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A tiny window in a theme's colors: the top bar, the folder list and a treemap.
fn miniature(painter: &egui::Painter, r: Rect, p: &Palette) {
    painter.rect_filled(r, theme::RADIUS_PANEL, p.bg);
    // The top bar, on the shell: where you are on the left, the scan button on the right.
    let radius = theme::RADIUS_PANEL;
    painter.rect_filled(
        Rect::from_min_size(r.min, vec2(r.width(), 18.0)),
        egui::CornerRadius {
            nw: radius,
            ne: radius,
            sw: 0,
            se: 0,
        },
        p.shell,
    );
    painter.rect_filled(
        Rect::from_min_size(r.min + vec2(8.0, 8.0), vec2(26.0, 3.0)),
        2,
        p.shell_muted,
    );
    painter.rect_filled(
        Rect::from_min_size(pos2(r.right() - 26.0, r.top() + 6.0), vec2(18.0, 7.0)),
        2,
        p.shell_text,
    );

    // The folder list: a few rows, the second one selected.
    for (i, width) in [24.0, 20.0, 16.0, 22.0, 14.0].into_iter().enumerate() {
        let y = r.top() + 27.0 + i as f32 * 11.0;
        if i == 1 {
            painter.rect_filled(
                Rect::from_min_size(pos2(r.left() + 5.0, y - 3.0), vec2(30.0, 9.0)),
                2,
                p.selection,
            );
        }
        painter.rect_filled(
            Rect::from_min_size(pos2(r.left() + 8.0, y), vec2(width, 3.0)),
            2,
            p.border_strong,
        );
    }

    // A treemap: a big tile on the left, then two columns of smaller ones.
    let map = Rect::from_min_max(
        pos2(r.left() + 42.0, r.top() + 25.0),
        pos2(r.right() - 8.0, r.bottom() - 8.0),
    );
    let gap = 2.0;
    let cols = [map.width() * 0.5, map.width() * 0.3, map.width() * 0.2];
    let tile = |x: f32, y: f32, w: f32, h: f32, color: Color32| {
        painter.rect_filled(
            Rect::from_min_size(pos2(x, y), vec2(w - gap, h - gap)),
            3,
            color,
        );
    };
    let (x0, x1, x2) = (
        map.left(),
        map.left() + cols[0],
        map.left() + cols[0] + cols[1],
    );
    let h = map.height() + gap;
    tile(x0, map.top(), cols[0], h, p.data[0]);
    tile(x1, map.top(), cols[1], h * 0.6, p.data[1]);
    tile(x1, map.top() + h * 0.6, cols[1], h * 0.4, p.data[3]);
    tile(x2, map.top(), cols[2], h * 0.45, p.data[2]);
    tile(x2, map.top() + h * 0.45, cols[2], h * 0.3, p.data[4]);
    tile(x2, map.top() + h * 0.75, cols[2], h * 0.25, p.data[5]);
}
