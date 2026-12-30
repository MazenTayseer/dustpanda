//! Settings: the theme, each shown as a small preview of the app, on macOS how to allow
//! access to protected folders, and where to get a newer version.

use crate::Event;
use crate::update::{State, Updates};
use egui::{
    self, Color32, Frame, Margin, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2,
};
use kit::theme::{self, Palette, ThemeChoice, ThemeId};
use kit::widgets::icons::Icon;
use kit::widgets::{self, Kind};

const WIDTH: f32 = 480.0;
/// The least space between the dialog and the window's edges, above and below.
const EDGE: f32 = 16.0;

/// The Settings dialog. `appearance` says what the theme colors
/// ("Colors for the whole app, including the treemap…").
pub fn settings(
    ctx: &egui::Context,
    appearance: &str,
    current: ThemeChoice,
    full_disk_access: Option<bool>,
    events: &mut Vec<Event>,
) {
    let p = theme::palette(ctx);
    let app = kit::frame::app_name(ctx);
    let frame = Frame::new()
        .fill(p.bg)
        .corner_radius(theme::radius::DIALOG)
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
                    right: 14,
                    top: 16,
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

            // The title stays in place; the rest scrolls when the window is too low for it.
            let room = ctx.content_rect().height() - 2.0 * EDGE - ui.min_rect().height();
            egui::ScrollArea::vertical()
                .max_height(room)
                // As tall as what is in it, where a dialog's own first guess is lower.
                .min_scrolled_height(room)
                .show(ui, |ui| {
                    Frame::new()
                        .inner_margin(Margin {
                            left: 24,
                            right: 24,
                            top: 10,
                            bottom: 24,
                        })
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 4.0;
                            ui.label(RichText::new("Appearance").font(theme::text::small_strong()));
                            ui.label(
                                RichText::new(appearance).color(p.text_muted),
                            );
                            ui.add_space(14.0);
                            let gap = 16.0;
                            let columns = ThemeChoice::ALL.len() as f32;
                            let card_width = (ui.available_width() - gap * (columns - 1.0)) / columns;
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = gap;
                                for choice in ThemeChoice::ALL {
                                    if card(ui, choice, choice == current, card_width).clicked() && choice != current {
                                        events.push(Event::SetTheme(choice));
                                    }
                                }
                            });
                            if crate::helper::offer(ui.ctx()).turned_on {
                                ui.add_space(24.0);
                                ui.label(RichText::new("AI helper").font(theme::text::small_strong()));
                                ui.label(
                                    RichText::new("On. It answers questions about a scan with Claude Code on this Mac.")
                                        .color(p.text_muted),
                                );
                                ui.add_space(10.0);
                                if widgets::button_sized(ui, "Turn Off AI Helper", Kind::Normal, true, 32.0)
                                    .clicked()
                                {
                                    crate::helper::switch(ui.ctx(), false);
                                }
                            }
                            if kit::frame::MAC {
                                ui.add_space(24.0);
                                ui.label(RichText::new("Protected folders").font(theme::text::small_strong()));
                                if full_disk_access == Some(true) {
                                    ui.label(
                                        RichText::new(
                                            format!("{app} has Full Disk Access. The few folders it still can’t read are locked by macOS for every app."),
                                        )
                                        .color(p.text_muted),
                                    );
                                } else {
                                    ui.label(
                                        RichText::new(
                                            format!("macOS keeps some folders (Mail, Messages, other apps’ data) out of scans until {app} has Full Disk Access."),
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
                            if let Some(updates) = crate::update::of(ui.ctx()) {
                                updates_part(ui, &updates, full_disk_access);
                            }
                        });
                });
        });
    if modal.should_close() {
        events.push(Event::CloseDialog);
    }
}

/// Updates: the version, and on macOS a button that gets a newer one. Elsewhere, and where
/// the app can't be replaced, the button opens the releases page in the browser.
fn updates_part(ui: &mut Ui, updates: &Updates, full_disk_access: Option<bool>) {
    let p = theme::palette(ui.ctx());
    let app = kit::frame::app_name(ui.ctx());
    let version = updates.current();
    let state = updates.state();
    let (text, button) = match &state {
        _ if !kit::frame::MAC => (
            format!(
                "You have {app} {version}. The button opens the releases page in your browser."
            ),
            "Check for Updates",
        ),
        State::Idle => (
            format!(
                "You have {app} {version}. The button looks for a newer version on GitHub and downloads it."
            ),
            "Check for Updates",
        ),
        State::Checking => ("Looking for a newer version…".to_owned(), "Checking…"),
        State::Latest => (
            format!("You have {app} {version}, the latest version."),
            "Check Again",
        ),
        State::Downloading(new) => (format!("Downloading {app} {new}…"), "Downloading…"),
        State::Preparing(new) => (format!("Getting {app} {new} ready…"), "Getting Ready…"),
        State::Ready(new) | State::Installed(new) => {
            let mut text = format!(
                "{app} {new} is ready. It’s installed when you quit {app}, or right now with the button. Reopening clears your scans and Cleanup list."
            );
            if full_disk_access == Some(true) {
                text.push_str(" macOS will ask for Full Disk Access again.");
            }
            (text, "Update and Reopen")
        }
        State::ByHand(new) => (
            format!(
                "{app} {new} is out, but {app} can’t replace itself where it is now. Download it, then drag it to Applications."
            ),
            "Open Releases Page",
        ),
        State::Failed(why) => (
            format!("The update didn’t work. {why} You still have {app} {version}."),
            "Try Again",
        ),
    };
    ui.add_space(24.0);
    ui.label(RichText::new("Updates").font(theme::text::small_strong()));
    let said = ui.label(RichText::new(text).color(p.text_muted));
    if state != State::Idle {
        kit::a11y::announce(&said);
    }
    ui.add_space(10.0);
    let ready = matches!(state, State::Ready(_) | State::Installed(_));
    let kind = if ready { Kind::Primary } else { Kind::Normal };
    ui.horizontal(|ui| {
        if widgets::button_sized(ui, button, kind, !state.working(), 32.0).clicked() {
            if !kit::frame::MAC || matches!(state, State::ByHand(_)) {
                ui.ctx().open_url(egui::OpenUrl::new_tab(updates.page()));
            } else if ready {
                updates.reopen(ui.ctx());
            } else {
                let ctx = ui.ctx().clone();
                updates.start(move || ctx.request_repaint());
            }
        }
        if matches!(state, State::Failed(_))
            && widgets::button_sized(ui, "Open Releases Page", Kind::Normal, true, 32.0).clicked()
        {
            ui.ctx().open_url(egui::OpenUrl::new_tab(updates.page()));
        }
    });
}

/// One choice: a miniature of the app in its colors (both themes, side by side, for
/// whichever matches the system), and its name.
fn card(ui: &mut Ui, choice: ThemeChoice, selected: bool, width: f32) -> egui::Response {
    let chrome = theme::palette(ui.ctx());
    let preview_height = 120.0;
    let (rect, response) =
        ui.allocate_exact_size(vec2(width, preview_height + 30.0), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::RadioButton, true, selected, choice.name())
    });
    let preview = Rect::from_min_size(rect.min, vec2(width, preview_height));
    let painter = ui.painter();
    match choice.theme() {
        Some(id) => miniature(painter, preview, id.palette()),
        None => {
            let half = Rect::from_min_max(preview.min, pos2(preview.center().x, preview.bottom()));
            miniature(painter, preview, ThemeId::Ember.palette());
            miniature(
                &painter.with_clip_rect(half),
                preview,
                ThemeId::Daylight.palette(),
            );
        }
    }
    let ring = if selected {
        Stroke::new(2.0, chrome.accent)
    } else if response.hovered() {
        Stroke::new(1.0, chrome.border_strong)
    } else {
        Stroke::new(1.0, chrome.border)
    };
    painter.rect_stroke(preview, theme::radius::PANEL, ring, StrokeKind::Outside);
    painter.text(
        pos2(rect.left() + 2.0, preview.bottom() + 17.0),
        egui::Align2::LEFT_CENTER,
        choice.name(),
        theme::text::strong(),
        chrome.text,
    );
    response.clone().on_hover_text(choice.blurb());
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A tiny window in a theme's colors: the ground, the folder panel, a treemap in the
/// size colors, and the cleanup bar.
fn miniature(painter: &egui::Painter, r: Rect, p: &Palette) {
    painter.rect_filled(r, theme::radius::PANEL, p.ground);
    let radius = theme::radius::PANEL / 2;
    // The cleanup bar along the bottom, with its button.
    painter.rect_filled(
        Rect::from_min_max(pos2(r.left(), r.bottom() - 18.0), r.max),
        egui::CornerRadius {
            nw: 0,
            ne: 0,
            sw: theme::radius::PANEL,
            se: theme::radius::PANEL,
        },
        p.shell,
    );
    let bar = theme::ThemeId::ALL
        .into_iter()
        .find(|id| std::ptr::eq(id.palette(), p))
        .map_or(p, |id| id.shell_palette());
    painter.rect_filled(
        Rect::from_min_size(pos2(r.right() - 34.0, r.bottom() - 13.0), vec2(26.0, 8.0)),
        2,
        bar.accent_fill,
    );

    // The folder panel: a few rows, the second one selected.
    let panel = Rect::from_min_max(
        pos2(r.left() + 7.0, r.top() + 14.0),
        pos2(r.left() + 46.0, r.bottom() - 25.0),
    );
    painter.rect_filled(panel, radius, p.bg);
    for (i, width) in [24.0, 20.0, 16.0, 22.0, 14.0].into_iter().enumerate() {
        let y = panel.top() + 7.0 + i as f32 * 11.0;
        if i == 1 {
            painter.rect_filled(
                Rect::from_min_size(pos2(panel.left() + 2.0, y - 3.0), vec2(35.0, 9.0)),
                2,
                p.selection,
            );
        }
        painter.rect_filled(
            Rect::from_min_size(pos2(panel.left() + 5.0, y), vec2(width, 3.0)),
            2,
            p.text_muted,
        );
    }

    // A treemap: a big tile on the left, then two columns of smaller ones.
    let map = Rect::from_min_max(
        pos2(panel.right() + 7.0, r.top() + 14.0),
        pos2(r.right() - 7.0, r.bottom() - 25.0),
    );
    let gap = 2.0;
    let cols = [map.width() * 0.5, map.width() * 0.3, map.width() * 0.2];
    let tile = |x: f32, y: f32, w: f32, h: f32, color: Color32| {
        painter.rect_filled(
            Rect::from_min_size(pos2(x, y), vec2(w - gap, h - gap)),
            theme::radius::TILE,
            color,
        );
    };
    let (x0, x1, x2) = (
        map.left(),
        map.left() + cols[0],
        map.left() + cols[0] + cols[1],
    );
    let h = map.height() + gap;
    tile(x0, map.top(), cols[0], h, p.size[5]);
    tile(x1, map.top(), cols[1], h * 0.6, p.size[4]);
    tile(x1, map.top() + h * 0.6, cols[1], h * 0.4, p.size[3]);
    tile(x2, map.top(), cols[2], h * 0.45, p.size[2]);
    tile(x2, map.top() + h * 0.45, cols[2], h * 0.3, p.size[1]);
    tile(x2, map.top() + h * 0.75, cols[2], h * 0.25, p.size[0]);
}
