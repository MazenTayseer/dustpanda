//! The window every Dustpanda app shares: a top bar on the window's ground with the
//! window buttons in it, the cleanup bar along the bottom, and rounded panels between.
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
use egui::{Frame, Margin, Sense, Ui, ViewportCommand};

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
/// Height of the bar at the top of the window.
pub const TOP_BAR_HEIGHT: f32 = 56.0;
/// Height of the cleanup bar at the bottom.
pub const CLEANUP_BAR_HEIGHT: f32 = 68.0;
/// Rounded panels sit on the window's ground with this much space around and between them.
pub const PANEL_GAP: i8 = 16;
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

/// Says which app this is, by the name macOS lists it under. Once, at startup.
pub fn set_app_name(ctx: &egui::Context, name: &'static str) {
    ctx.data_mut(|data| data.insert_temp(egui::Id::unique("app-name"), name));
}

/// The running app's name: "Dustpanda Disk", or "Dustpanda" when its screen is in the hub.
pub fn app_name(ctx: &egui::Context) -> &'static str {
    ctx.data(|data| data.get_temp(egui::Id::unique("app-name")))
        .unwrap_or("Dustpanda")
}

/// Says which release this is ("0.1.2"). Once, at startup, and only by an app that has
/// releases to update to.
pub fn set_release(ctx: &egui::Context, version: &'static str) {
    ctx.data_mut(|data| data.insert_temp(egui::Id::unique("release"), version));
}

/// The running app's release; None for an app that has none of its own.
pub fn release(ctx: &egui::Context) -> Option<&'static str> {
    ctx.data(|data| data.get_temp(egui::Id::unique("release")))
}

/// Whether the window is in full screen (macOS then hides the window buttons).
pub fn is_fullscreen(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.viewport().fullscreen.unwrap_or(false))
}

/// The top bar, on the window's ground. It drags the window and, on macOS, holds the
/// window buttons.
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
        .frame(Frame::new().fill(p.ground))
        .show(ui, |ui| {
            window_drag_area(ui);
            let inset = if MAC && !fullscreen { 84.0 } else { 12.0 };
            ui.horizontal_centered(|ui| add(ui, inset));
        });
}

/// The bar along the bottom, where gathered items wait for the Trash (navy in Daylight,
/// a panel in Ember).
pub fn cleanup_bar(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let p = theme::palette(ui.ctx());
    egui::Panel::bottom("kit-cleanup-bar")
        .exact_size(CLEANUP_BAR_HEIGHT)
        .show_separator_line(false)
        .frame(Frame::new().fill(p.shell))
        .show(ui, |ui| {
            crate::widgets::keep_toasts_above(ui.ctx(), ui.max_rect().top());
            theme::shell(ui);
            add(ui);
        });
}

/// A rounded panel filling the space it is given (a list, a map).
pub fn rounded_panel(ui: &mut Ui, margin: Margin, add: impl FnOnce(&mut Ui)) {
    let p = theme::palette(ui.ctx());
    Frame::new()
        .fill(p.bg)
        .corner_radius(theme::radius::PANEL)
        .inner_margin(margin)
        .show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            add(ui);
        });
}

/// Where a screen's parts are drawn: as rounded panels on the window's ground (a
/// standalone app), or as flat panes inside one card (the Dustpanda hub, where the
/// card is the only rounded shape).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Surface {
    #[default]
    Panels,
    Card,
}

impl Surface {
    /// Around the panel on a screen's left (the folders, the apps): the gaps to the
    /// window's edges and to the main panel, or none in a card (a line divides them).
    pub fn side_margin(self) -> Margin {
        match self {
            Surface::Panels => Margin {
                left: PANEL_GAP,
                right: PANEL_GAP / 2,
                top: 0,
                bottom: PANEL_GAP,
            },
            Surface::Card => Margin::ZERO,
        }
    }

    /// Around a screen's main area (the map and its header): the gaps between rounded
    /// panels, or padding inside the card.
    pub fn main_margin(self) -> Margin {
        match self {
            Surface::Panels => Margin {
                left: PANEL_GAP / 2,
                right: PANEL_GAP,
                top: 0,
                bottom: PANEL_GAP,
            },
            Surface::Card => Margin {
                left: PANEL_GAP,
                right: PANEL_GAP,
                top: PANEL_GAP,
                bottom: PANEL_GAP,
            },
        }
    }

    /// Around a banner above a screen's panels: level with their edges, and as far from
    /// what is above and below as they are from each other.
    pub fn banner_margin(self) -> Margin {
        let (top, bottom) = match self {
            Surface::Panels => (0, PANEL_GAP),
            Surface::Card => (PANEL_GAP, 0),
        };
        Margin {
            left: PANEL_GAP,
            right: PANEL_GAP,
            top,
            bottom,
        }
    }

    /// Whether side-by-side parts are split by a line (panes in a card are; rounded
    /// panels have a gap instead).
    pub const fn divides(self) -> bool {
        matches!(self, Surface::Card)
    }
}

/// The hub's card: one rounded shape holding a screen's panes (bordered, since
/// its fill alone barely shows on the ground).
pub fn card(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let p = theme::palette(ui.ctx());
    let stroke = egui::Stroke::new(1.0, p.border);
    Frame::new()
        .fill(p.bg)
        .corner_radius(theme::radius::PANEL.saturating_add(6))
        .stroke(stroke)
        .show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            add(ui);
        });
}

/// One part of a screen (a list, a map), filling the space it is given: a rounded panel
/// on `Surface::Panels`, a flat pane on `Surface::Card`.
pub fn pane(ui: &mut Ui, surface: Surface, margin: Margin, add: impl FnOnce(&mut Ui)) {
    match surface {
        Surface::Panels => rounded_panel(ui, margin, add),
        Surface::Card => {
            Frame::new().inner_margin(margin).show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                add(ui);
            });
        }
    }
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
    let response = ui.interact(ui.max_rect(), id, Sense::CLICK | Sense::DRAG);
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

/// How a banner reads.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    /// A problem or something in the way: `caution` text on `warning_bg`.
    Caution,
    /// News that needs nothing done, like a folder being rescanned: on `sunk`.
    Quiet,
}

/// The box of a banner in `tone`: its fill, edge, corners and inner margin, with no space
/// around it.
pub fn banner_frame(p: &theme::Palette, tone: Tone) -> Frame {
    let (fill, edge) = match tone {
        Tone::Caution => (p.warning_bg, p.warning_border),
        Tone::Quiet => (p.sunk, p.border),
    };
    Frame::new()
        .fill(fill)
        .stroke(egui::Stroke::new(1.0, edge))
        .corner_radius(theme::radius::PANEL)
        .inner_margin(Margin::symmetric(16, 8))
}

/// What goes inside a banner's box: `text` on the left, wrapping when it runs long,
/// and `buttons` at the right end in the order given. Returns the index of the button
/// clicked.
pub fn banner_content(ui: &mut Ui, tone: Tone, text: &str, buttons: &[&str]) -> Option<usize> {
    let p = theme::palette(ui.ctx());
    let ink = match tone {
        Tone::Caution => p.caution,
        Tone::Quiet => p.text,
    };
    let mut clicked = None;
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            for (i, label) in buttons.iter().enumerate().rev() {
                let kind = crate::widgets::Kind::Normal;
                if crate::widgets::button_sized(ui, label, kind, true, BANNER_BUTTON_HEIGHT)
                    .clicked()
                {
                    clicked = Some(i);
                }
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                let words = ui.add(egui::Label::new(egui::RichText::new(text).color(ink)).wrap());
                crate::a11y::announce(&words);
            });
        });
    });
    clicked
}

/// How tall a banner's buttons are, so a banner stays a slim strip.
pub const BANNER_BUTTON_HEIGHT: f32 = 30.0;

/// A rounded banner in the flow of `ui`, with `margin` around it: a problem above a
/// screen's panels, with buttons such as Dismiss. Returns the index of the button clicked.
pub fn banner(
    ui: &mut Ui,
    tone: Tone,
    text: &str,
    buttons: &[&str],
    margin: Margin,
) -> Option<usize> {
    let p = theme::palette(ui.ctx());
    banner_frame(p, tone)
        .outer_margin(margin)
        .show(ui, |ui| banner_content(ui, tone, text, buttons))
        .inner
}

/// The folder panel on the left of a screen: resizable, `330` wide at first, never under
/// `min_width` and never so wide that the main area gets less than `main_min_width`.
/// `id` also keeps the width the person dragged it to. On `Surface::Card` a line splits
/// it from the main area; on rounded panels a gap does.
pub fn side_panel(
    ui: &mut Ui,
    surface: Surface,
    id: &str,
    min_width: f32,
    main_min_width: f32,
    add: impl FnOnce(&mut Ui),
) {
    egui::Panel::left(id.to_owned())
        .resizable(true)
        .default_size(330.0)
        .size_range(min_width..=(ui.available_width() - main_min_width).max(min_width))
        .show_separator_line(surface.divides())
        .frame(Frame::new().inner_margin(surface.side_margin()))
        .show(ui, |ui| pane(ui, surface, Margin::symmetric(0, 4), add));
}

/// The details strip along the foot of the side panel: what is selected and what can be
/// done with it. Call it first, then draw the list above it.
pub fn details_strip(ui: &mut Ui, id: &str, add: impl FnOnce(&mut Ui)) {
    egui::Panel::bottom(id.to_owned())
        .frame(Frame::new())
        .show_separator_line(false)
        .show(ui, add);
}

/// The main area, right of the side panel: the header and the map.
pub fn main_panel(ui: &mut Ui, surface: Surface, add: impl FnOnce(&mut Ui)) {
    egui::CentralPanel::default()
        .frame(Frame::new().inner_margin(surface.main_margin()))
        .show(ui, add);
}

/// A screen with no side panel: the first page, which also shows a new scan's progress.
pub fn whole_panel(ui: &mut Ui, surface: Surface, add: impl FnOnce(&mut Ui)) {
    let margin = Margin {
        left: PANEL_GAP,
        ..surface.main_margin()
    };
    egui::CentralPanel::default()
        .frame(Frame::new().inner_margin(margin))
        .show(ui, add);
}

/// The header at the top of the main area (the total, the legend), lined up with the
/// pane under it.
pub fn main_header(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.add_space(4.0);
    Frame::new()
        .inner_margin(Margin::symmetric(4, 0))
        .show(ui, add);
    ui.add_space(10.0);
}

/// The edge at `x` between two panes, which can be dragged to resize them: a strip around
/// it with the resize cursor. Returns where the pointer drags it to. Call it after both
/// sides of the edge that matter are laid out; what is drawn later stays clickable.
pub fn resize_edge(ui: &mut Ui, id: &str, x: f32, y: egui::Rangef) -> Option<f32> {
    let strip = egui::Rect::from_x_y_ranges(x - 5.0..=x + 3.0, y);
    let response = ui
        .interact(strip, ui.scope_id().with(id), egui::Sense::DRAG)
        .on_hover_and_drag_cursor(egui::CursorIcon::ResizeHorizontal);
    let pointer = response.interact_pointer_pos()?.x;
    // Where on the strip it was grabbed, so the edge doesn't jump to the pointer.
    let grabbed = response.id.with("grabbed");
    if response.drag_started() {
        ui.data_mut(|d| d.insert_temp(grabbed, x - pointer));
    }
    let offset = ui.data(|d| d.get_temp::<f32>(grabbed)).unwrap_or(0.0);
    response.dragged().then_some(pointer + offset)
}
