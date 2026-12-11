//! The window every Cleaning Kits app shares: a slate top bar with the window buttons in
//! it, a slate cleanup bar along the bottom, and rounded panels on the ground between.
//!
//! An app builds its frame from these, in this order each frame:
//!
//! ```ignore
//! kit::frame::top_bar(ui, self.window_buttons.as_ref(), |ui, inset| { /* … */ });
//! kit::frame::cleanup_bar(ui, |ui| { /* … */ });
//! egui::CentralPanel::default().show(ui, |ui| kit::frame::rounded_panel(ui, margin, |ui| { /* … */ }));
//! ```

use crate::theme;
use crate::window_buttons::WindowButtons;
use egui::{Frame, Margin, Sense, Stroke, Ui, ViewportCommand};

/// Whether this is macOS, where the window buttons sit in the top bar.
pub const MAC: bool = cfg!(target_os = "macos");
/// What "show this in the file manager" is called on this system.
pub const REVEAL_LABEL: &str = if MAC {
    "Reveal in Finder"
} else if cfg!(windows) {
    "Show in Explorer"
} else {
    "Show in File Manager"
};
/// Height of the slate bar at the top of the window.
pub const TOP_BAR_HEIGHT: f32 = 56.0;
/// Height of the slate cleanup bar at the bottom.
pub const CLEANUP_BAR_HEIGHT: f32 = 64.0;
/// Rounded panels sit on the window's ground with this much space around and between them.
pub const PANEL_GAP: i8 = 8;
/// macOS: where the first window button sits, from the window's left edge.
const WINDOW_BUTTONS_LEFT: f64 = 17.0;

/// The main window's settings: `title`, a starting and a smallest size, files may be dropped
/// on it, and on macOS the content runs under a hidden title bar (the top bar replaces it).
pub fn viewport(title: &str, size: [f32; 2], min_size: [f32; 2]) -> egui::ViewportBuilder {
    let viewport = egui::ViewportBuilder::default()
        .with_title(title)
        .with_inner_size(size)
        .with_min_inner_size(min_size)
        .with_drag_and_drop(true);
    if MAC {
        viewport
            .with_fullsize_content_view(true)
            .with_titlebar_shown(false)
            .with_title_shown(false)
    } else {
        viewport
    }
}

/// Whether the window is in full screen (macOS then hides the window buttons).
pub fn is_fullscreen(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.viewport().fullscreen.unwrap_or(false))
}

/// The slate top bar. It drags the window and, on macOS, holds the window buttons.
/// `add` gets the bar's ui and how far in from the left its content should start
/// (past the window buttons when they are shown).
pub fn top_bar(ui: &mut Ui, buttons: Option<&WindowButtons>, add: impl FnOnce(&mut Ui, f32)) {
    let fullscreen = is_fullscreen(ui.ctx());
    if let Some(buttons) = buttons.filter(|_| !fullscreen) {
        buttons.place(TOP_BAR_HEIGHT as f64, WINDOW_BUTTONS_LEFT);
    }
    let p = theme::palette(ui.ctx());
    egui::Panel::top("kit-top-bar")
        .exact_size(TOP_BAR_HEIGHT)
        .show_separator_line(false)
        .frame(Frame::new().fill(p.shell))
        .show(ui, |ui| {
            theme::shell(ui);
            window_drag_area(ui);
            let inset = if MAC && !fullscreen { 84.0 } else { 12.0 };
            ui.horizontal_centered(|ui| add(ui, inset));
        });
}

/// The slate bar along the bottom, where gathered items wait in the Trash bin.
pub fn cleanup_bar(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let p = theme::palette(ui.ctx());
    egui::Panel::bottom("kit-cleanup-bar")
        .exact_size(CLEANUP_BAR_HEIGHT)
        .show_separator_line(false)
        .frame(Frame::new().fill(p.shell))
        .show(ui, |ui| {
            theme::shell(ui);
            add(ui);
        });
}

/// A rounded, outlined panel filling the space it is given (a list, a map).
pub fn rounded_panel(ui: &mut Ui, margin: Margin, add: impl FnOnce(&mut Ui)) {
    let p = theme::palette(ui.ctx());
    Frame::new()
        .fill(p.bg)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(theme::RADIUS_PANEL)
        .inner_margin(margin)
        .show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            add(ui);
        });
}

/// Dragging the empty parts of the top bar moves the window (the title bar is hidden on
/// macOS), and a double click zooms it.
///
/// The buttons in the bar sit on top of this area. egui gives a press on a button
/// to the button for clicks but to this area for drags, so a press that moved a
/// few points (or was held a moment) used to start a window drag, and the window
/// drag swallowed the release: the button, Cancel included, never got its click.
/// So a drag only moves the window when the press began on an empty part of the bar.
fn window_drag_area(ui: &mut Ui) {
    let id = ui.scope_id().with("drag");
    let response = ui.interact(ui.max_rect(), id, Sense::click_and_drag());
    let ctx = ui.ctx().clone();
    if ctx.input(|i| i.pointer.any_pressed()) {
        let hovered = ctx.interaction_snapshot(|s| s.hovered.clone());
        let on_button = hovered.into_iter().any(|other| {
            other != id
                && ctx
                    .read_response(other)
                    .is_some_and(|r| r.sense.senses_click())
        });
        ctx.data_mut(|d| d.insert_temp(id, on_button));
    }
    let pressed_on_button = ctx.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    if response.drag_started() && !pressed_on_button {
        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
    }
    if response.double_clicked() {
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
    }
}
