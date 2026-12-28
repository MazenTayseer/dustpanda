//! What a pane shows instead of its contents: while it waits, and when there is nothing.

use super::Kind;
use super::icons::{self, Icon};
use crate::theme;
use egui::{self, Sense, Ui, Vec2};

/// What a pane shows while it waits on something: a spinner, an optional `title` in bold,
/// and `lines` under it, centered in the pane.
pub fn waiting_state(ui: &mut Ui, title: Option<&str>, lines: &[&str]) {
    let p = theme::palette_in(ui);
    ui.vertical_centered(|ui| {
        // Roughly centered: half the room, less about half of what is drawn.
        let half = if title.is_some() { 60.0 } else { 30.0 };
        ui.add_space((ui.available_height() / 2.0 - half).max(16.0));
        ui.add(egui::Spinner::new().size(28.0).color(p.text_muted));
        ui.add_space(14.0);
        if let Some(title) = title {
            ui.label(egui::RichText::new(title).font(theme::text::heading()));
            ui.add_space(4.0);
        }
        for line in lines {
            ui.label(egui::RichText::new(*line).color(p.text_muted));
        }
    });
}

/// What a pane shows when there is nothing in it: `icon` on a square in the main action's
/// color (a tick only when nothing is good news), `title` in bold and `text` under it, centered in the pane, with an
/// optional main button below. Returns whether the button was clicked.
pub fn empty_state(ui: &mut Ui, icon: Icon, title: &str, text: &str, button: Option<&str>) -> bool {
    let p = theme::palette_in(ui);
    let mut clicked = false;
    ui.vertical_centered(|ui| {
        // Roughly centered: half the room, less about half of what is drawn.
        let half = if button.is_some() { 120.0 } else { 110.0 };
        ui.add_space((ui.available_height() / 2.0 - half).max(16.0));
        let (badge, _) = ui.allocate_exact_size(Vec2::splat(64.0), Sense::hover());
        ui.painter()
            .rect_filled(badge, theme::radius::PANEL, p.accent_fill);
        icons::paint(ui.painter(), badge.shrink(14.0), icon, p.accent_fill_text);
        ui.add_space(14.0);
        ui.label(egui::RichText::new(title).font(theme::text::heading()));
        ui.add_space(4.0);
        let width = ui.available_width().min(420.0);
        ui.allocate_ui(egui::vec2(width, 0.0), |ui| {
            ui.vertical_centered(|ui| ui.label(egui::RichText::new(text).color(p.text_muted)));
        });
        if let Some(label) = button {
            ui.add_space(14.0);
            clicked = super::button(ui, label, Kind::Primary, true).clicked();
        }
    });
    clicked
}
