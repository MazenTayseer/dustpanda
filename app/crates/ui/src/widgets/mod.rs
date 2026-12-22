//! Buttons and small controls drawn in the app's style.

pub mod icons;
pub mod menu;
pub mod places;
mod rows;

use crate::theme::{self, Palette};
use egui::{
    self, Align2, Color32, CornerRadius, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, Vec2,
    WidgetInfo, pos2, vec2,
};
use icons::Icon;
pub use rows::{TickWords, list_row, name_and_size, tick_box};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Outlined, for most actions.
    Normal,
    /// Solid in the main action's color (navy in Daylight, yellow in Ember).
    Primary,
    /// The same as Primary.
    Accent,
    /// Outlined, for undoing a main action (Remove from Cleanup).
    AccentOutline,
    /// Solid red: only for deleting permanently.
    Danger,
    /// Outlined in red: the second, riskier choice next to a safe one.
    DangerOutline,
}

/// A button with a text label.
pub fn button(ui: &mut Ui, text: &str, kind: Kind, enabled: bool) -> Response {
    button_sized(ui, text, kind, enabled, theme::CONTROL_HEIGHT)
}

pub fn button_sized(ui: &mut Ui, text: &str, kind: Kind, enabled: bool, height: f32) -> Response {
    button_with(ui, text, kind, enabled, height, None)
}

/// A button `width` wide, its label centered: the main action under a list.
pub fn button_wide(ui: &mut Ui, text: &str, kind: Kind, enabled: bool, width: f32) -> Response {
    button_with(ui, text, kind, enabled, theme::CONTROL_HEIGHT, Some(width))
}

fn button_with(
    ui: &mut Ui,
    text: &str,
    kind: Kind,
    enabled: bool,
    height: f32,
    width: Option<f32>,
) -> Response {
    let p = theme::palette_in(ui);
    let galley = ui.painter().layout_no_wrap(
        text.to_string(),
        theme::text::button(),
        Color32::PLACEHOLDER,
    );
    let padding = if height >= 34.0 { 16.0 } else { 12.0 };
    let natural = galley.size().x + 2.0 * padding;
    let size = vec2(width.map_or(natural, |w| w.max(natural)), height);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, text));

    if ui.is_rect_visible(rect) {
        let (fill, stroke, ink) = colors(
            p,
            kind,
            response.hovered() && enabled,
            response.is_pointer_button_down_on(),
        );
        let fade = |c: Color32| if enabled { c } else { c.gamma_multiply(0.45) };
        let radius = CornerRadius::from(p.r_control);
        ui.painter().rect(
            rect,
            radius,
            fade(fill),
            Stroke::new(1.0, fade(stroke)),
            StrokeKind::Inside,
        );
        let pos = rect.center() - galley.size() / 2.0;
        ui.painter().galley(pos, galley, fade(ink));
    }
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

/// (fill, border, text) for a button kind.
fn colors(p: &Palette, kind: Kind, hovered: bool, pressed: bool) -> (Color32, Color32, Color32) {
    let lift = |c: Color32| {
        if pressed {
            c.gamma_multiply(0.85)
        } else if hovered {
            c.gamma_multiply(0.9)
        } else {
            c
        }
    };
    match kind {
        Kind::Normal => (
            if hovered {
                p.hover
            } else if p.dark {
                Color32::TRANSPARENT
            } else {
                p.bg
            },
            p.border_strong,
            p.text,
        ),
        Kind::Primary | Kind::Accent => {
            (lift(p.accent_fill), lift(p.accent_fill), p.accent_fill_text)
        }
        Kind::AccentOutline => (
            if hovered {
                p.hover
            } else {
                Color32::TRANSPARENT
            },
            p.border_strong,
            p.text,
        ),
        Kind::Danger => (lift(p.danger), lift(p.danger), p.danger_text),
        Kind::DangerOutline => (
            if hovered {
                p.hover
            } else {
                Color32::TRANSPARENT
            },
            p.danger_ink,
            p.danger_ink,
        ),
    }
}

/// The main button of a screen with an arrow joined to its right that opens a menu of
/// related choices. Returns the responses of the button and of the arrow.
pub fn split_button(
    ui: &mut Ui,
    text: &str,
    arrow_label: &str,
    enabled: bool,
) -> (Response, Response) {
    let p = theme::palette_in(ui);
    let galley = ui.painter().layout_no_wrap(
        text.to_string(),
        theme::text::button(),
        Color32::PLACEHOLDER,
    );
    let arrow_width = 30.0;
    let main_width = galley.size().x + 32.0;
    let (rect, _) = ui.allocate_exact_size(
        vec2(main_width + arrow_width, theme::CONTROL_HEIGHT),
        Sense::hover(),
    );
    let (main_rect, arrow_rect) = rect.split_left_right_at_x(rect.left() + main_width);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let main = ui.interact(main_rect, ui.scope_id().with((text, "main")), sense);
    let arrow = ui.interact(arrow_rect, ui.scope_id().with((text, "arrow")), sense);
    main.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, text));
    arrow.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, arrow_label));

    let fade = |c: Color32| if enabled { c } else { c.gamma_multiply(0.45) };
    // Drawn like a Normal button: one outline around both parts, a line between them.
    let (_, stroke, ink) = colors(p, Kind::Normal, false, false);
    let base = if p.dark { Color32::TRANSPARENT } else { p.bg };
    ui.painter().rect(
        rect,
        p.r_control,
        fade(base),
        Stroke::new(1.0, fade(stroke)),
        StrokeKind::Inside,
    );
    for (part, radius) in [
        (
            &main,
            CornerRadius {
                nw: p.r_control,
                sw: p.r_control,
                ne: 0,
                se: 0,
            },
        ),
        (
            &arrow,
            CornerRadius {
                nw: 0,
                sw: 0,
                ne: p.r_control,
                se: p.r_control,
            },
        ),
    ] {
        if part.hovered() && enabled {
            ui.painter()
                .rect_filled(part.rect.shrink(1.0), radius, p.hover);
        }
    }
    let ink = fade(ink);
    ui.painter()
        .galley(main_rect.center() - galley.size() / 2.0, galley, ink);
    icons::paint(
        ui.painter(),
        Rect::from_center_size(arrow_rect.center() + vec2(-1.0, 0.5), Vec2::splat(12.0)),
        Icon::ChevronOpen,
        ink,
    );
    ui.painter().vline(
        arrow_rect.left(),
        arrow_rect.y_range().shrink(7.0),
        Stroke::new(1.0, fade(stroke)),
    );

    let finish = |r: Response, tip: &str| {
        let r = if tip.is_empty() {
            r
        } else {
            r.on_hover_text(tip)
        };
        if enabled {
            r.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            r
        }
    };
    (finish(main, ""), finish(arrow, arrow_label))
}

/// A square button showing only an icon. `label` is its tooltip and accessible name.
pub fn icon_button(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    outlined: bool,
    enabled: bool,
) -> Response {
    let p = theme::palette_in(ui);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(theme::CONTROL_HEIGHT), sense);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, label));
    let hovered = response.hovered() && enabled;
    if ui.is_rect_visible(rect) {
        let border = if outlined {
            p.border_strong
        } else {
            Color32::TRANSPARENT
        };
        let fill = if hovered {
            p.hover
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect(
            rect,
            p.r_control,
            fill,
            Stroke::new(1.0, border),
            StrokeKind::Inside,
        );
        let color = match (enabled, hovered) {
            (false, _) => p.text_muted.gamma_multiply(0.45),
            (true, true) => p.text,
            (true, false) => p.text,
        };
        icons::paint(
            ui.painter(),
            Rect::from_center_size(rect.center(), Vec2::splat(16.0)),
            icon,
            color,
        );
    }
    response.on_hover_text(label)
}

/// A button with an icon before its label that stays filled while what it opens is open
/// (the AI Helper button): drawn like a Normal button when off, a Primary one when on.
pub fn toggle_button(ui: &mut Ui, icon: Icon, label: &str, on: bool) -> Response {
    let p = theme::palette_in(ui);
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        theme::text::button(),
        Color32::PLACEHOLDER,
    );
    let size = vec2(
        14.0 + 16.0 + 7.0 + galley.size().x + 14.0,
        theme::CONTROL_HEIGHT,
    );
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, on, label));
    if ui.is_rect_visible(rect) {
        let kind = if on { Kind::Primary } else { Kind::Normal };
        let (fill, border, ink) = colors(
            p,
            kind,
            response.hovered(),
            response.is_pointer_button_down_on(),
        );
        ui.painter().rect(
            rect,
            p.r_control,
            fill,
            Stroke::new(1.0, border),
            StrokeKind::Inside,
        );
        let icon_rect =
            Rect::from_min_size(rect.left_center() + vec2(14.0, -8.0), Vec2::splat(16.0));
        icons::paint(ui.painter(), icon_rect, icon, ink);
        ui.painter().galley(
            icon_rect.right_top() + vec2(7.0, 8.0 - galley.size().y / 2.0),
            galley,
            ink,
        );
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A square button `size` wide, filled in the main action's color, showing only an icon
/// (Send). Dimmed on a sunk square while it can't be used. `label` is its accessible name.
pub fn primary_icon_button(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    enabled: bool,
    size: f32,
) -> Response {
    let p = theme::palette_in(ui);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), sense);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, label));
    if ui.is_rect_visible(rect) {
        let (fill, ink) = if enabled {
            (p.accent_fill, p.accent_fill_text)
        } else {
            (p.sunk, p.text_faint)
        };
        ui.painter().rect_filled(rect, p.r_control, fill);
        let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(size * 0.4375));
        icons::paint(ui.painter(), icon_rect, icon, ink);
    }
    response
}

/// A small muted label on a sunk ground, beside a title ("Claude Code").
pub fn pill(ui: &mut Ui, text: &str) {
    let p = theme::palette_in(ui);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), theme::medium(12.0), p.text_muted);
    let (rect, response) =
        ui.allocate_exact_size(vec2(galley.size().x + 16.0, 22.0), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
    ui.painter().rect_filled(rect, p.r_control.min(6), p.sunk);
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, p.text_muted);
}

/// A command to run, on a sunk line `width` wide: a terminal icon, the command (cut to
/// fit), and with `copy` a Copy button at the end. Returns whether Copy was clicked.
pub fn command_box(ui: &mut Ui, command: &str, width: f32, copy: bool) -> bool {
    let p = theme::palette_in(ui);
    let height = if copy { 38.0 } else { 28.0 };
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    // The ground first, so the Copy button draws over it.
    ui.painter().rect_filled(rect, p.r_control, p.sunk);
    let mut copied = false;
    let mut right = rect.right() - 10.0;
    if copy {
        let button = Rect::from_min_max(
            pos2(rect.right() - 76.0, rect.top() + 4.0),
            pos2(rect.right() - 4.0, rect.bottom() - 4.0),
        );
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(button)
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
        );
        copied = button_sized(&mut child, "Copy", Kind::Normal, true, button.height()).clicked();
        right = child.min_rect().left() - 8.0;
    }
    let painter = ui.painter();
    icons::paint(
        painter,
        Rect::from_center_size(pos2(rect.left() + 16.0, rect.center().y), Vec2::splat(14.0)),
        Icon::Terminal,
        p.text_muted,
    );
    let x = rect.left() + 30.0;
    let text = text_line(painter, command, theme::text::code(), p.text, right - x);
    painter.galley(pos2(x, rect.center().y - text.size().y / 2.0), text, p.text);
    copied
}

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

/// The gear at the right end of a top bar. ⌘, opens the same settings.
pub fn settings_button(ui: &mut Ui) -> Response {
    icon_button(ui, Icon::Settings, "Settings (⌘,)", false, true)
}

/// Which way a top bar's history buttons were clicked.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Nav {
    Back,
    Forward,
}

/// Back and Forward at the start of a top bar, then the space before what follows.
/// Returns the one clicked.
pub fn nav_buttons(ui: &mut Ui, can_back: bool, can_forward: bool) -> Option<Nav> {
    let mut clicked = None;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        if icon_button(ui, Icon::Back, "Back", false, can_back).clicked() {
            clicked = Some(Nav::Back);
        }
        if icon_button(ui, Icon::Forward, "Forward", false, can_forward).clicked() {
            clicked = Some(Nav::Forward);
        }
    });
    ui.add_space(12.0);
    clicked
}

/// What a pane shows when there is nothing in it: a tick on a square in the main
/// action's color, `title` in bold and `text` under it, centered in the pane, with an
/// optional main button below. Returns whether the button was clicked.
pub fn empty_state(ui: &mut Ui, title: &str, text: &str, button: Option<&str>) -> bool {
    let p = theme::palette_in(ui);
    let mut clicked = false;
    ui.vertical_centered(|ui| {
        // Roughly centered: half the room, less about half of what is drawn.
        let half = if button.is_some() { 120.0 } else { 110.0 };
        ui.add_space((ui.available_height() / 2.0 - half).max(16.0));
        let (badge, _) = ui.allocate_exact_size(Vec2::splat(64.0), Sense::hover());
        ui.painter().rect_filled(badge, p.r_panel, p.accent_fill);
        icons::paint(
            ui.painter(),
            badge.shrink(14.0),
            Icon::Check,
            p.accent_fill_text,
        );
        ui.add_space(14.0);
        ui.label(egui::RichText::new(title).font(theme::text::heading()));
        ui.add_space(4.0);
        ui.set_max_width(420.0);
        ui.label(egui::RichText::new(text).color(p.text_muted));
        if let Some(label) = button {
            ui.add_space(14.0);
            clicked = self::button(ui, label, Kind::Primary, true).clicked();
        }
    });
    clicked
}

/// A switch between a few options; the chosen one is filled in the main action's color.
/// Returns the option clicked, if any.
pub fn segmented<T: PartialEq + Copy>(
    ui: &mut Ui,
    current: T,
    options: &[(T, &str)],
    width: Option<f32>,
) -> Option<T> {
    let p = theme::palette_in(ui);
    let font = theme::text::button();
    let widths: Vec<f32> = options
        .iter()
        .map(|(_, label)| {
            ui.painter()
                .layout_no_wrap(label.to_string(), font.clone(), Color32::PLACEHOLDER)
                .size()
                .x
                + 28.0
        })
        .collect();
    let natural: f32 = widths.iter().sum::<f32>() + 6.0;
    let total = width.unwrap_or(natural).max(natural);
    let (outer, _) = ui.allocate_exact_size(vec2(total, theme::CONTROL_HEIGHT), Sense::hover());
    ui.painter().rect_filled(outer, p.r_control, track(p));

    let stretch = (total - natural) / options.len() as f32;
    let mut x = outer.left() + 3.0;
    let mut clicked = None;
    for ((value, label), w) in options.iter().zip(widths) {
        let rect = Rect::from_min_size(
            egui::pos2(x, outer.top() + 3.0),
            vec2(w + stretch, theme::CONTROL_HEIGHT - 6.0),
        );
        x += w + stretch;
        let id = ui.scope_id().with(("segment", *label));
        let response = ui.interact(rect, id, Sense::click());
        let active = *value == current;
        response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, active, *label));
        let inner = p.r_control.saturating_sub(2);
        if active {
            ui.painter().rect_filled(rect, inner, p.accent_fill);
        } else if response.hovered() {
            ui.painter()
                .rect_filled(rect, inner, if p.dark { p.selection } else { p.hover });
        }
        let ink = if active { p.accent_fill_text } else { p.text };
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            *label,
            font.clone(),
            ink,
        );
        if response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
            && !active
        {
            clicked = Some(*value);
        }
    }
    clicked
}

/// The groove behind a switch's options: a tint of the ground in Daylight, a lift
/// above it in Ember.
fn track(p: &Palette) -> Color32 {
    if p.dark { p.hover } else { p.sunk }
}

/// A thin rounded bar showing `fraction` (0 to 1) filled.
pub fn paint_meter(
    painter: &egui::Painter,
    rect: Rect,
    fraction: f32,
    track: Color32,
    fill: Color32,
) {
    let radius = rect.height() / 2.0;
    painter.rect_filled(rect, radius, track);
    let filled = rect.width() * fraction.clamp(0.0, 1.0);
    if filled > 0.5 {
        painter.rect_filled(
            Rect::from_min_size(rect.min, vec2(filled.max(rect.height()), rect.height())),
            radius,
            fill,
        );
    }
}

/// A small colored square with a thin edge, marking an item's color in lists and chips.
/// The edge keeps the darkest ramp steps visible on a dark panel.
pub fn paint_swatch(painter: &egui::Painter, rect: Rect, color: Color32, p: &Palette) {
    painter.rect(
        rect,
        2,
        color,
        Stroke::new(1.0, theme::mix(color, p.text, 0.25).gamma_multiply(0.6)),
        StrokeKind::Inside,
    );
}

/// How a checkbox is ticked.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tick {
    Off,
    On,
    /// Some of what it stands for is ticked.
    Some,
}

/// A checkbox (round-cornered square) in `rect`: an outline when off, filled with a tick
/// (or a dash) when on.
pub fn paint_checkbox(painter: &egui::Painter, rect: Rect, tick: Tick, p: &Palette) {
    let radius = (rect.width() * 0.28).round() as u8;
    match tick {
        Tick::Off => {
            painter.rect(
                rect,
                radius,
                Color32::TRANSPARENT,
                Stroke::new(1.5, p.text_muted),
                StrokeKind::Inside,
            );
        }
        Tick::On | Tick::Some => {
            painter.rect_filled(rect, radius, p.accent_fill);
            let icon = if tick == Tick::On {
                Icon::Check
            } else {
                Icon::Dash
            };
            icons::paint(painter, rect.shrink(2.0), icon, p.accent_fill_text);
        }
    }
}

/// The Cleanup badge in a map tile's corner: a tick on a square in `got`.
pub fn paint_tick_badge(painter: &egui::Painter, rect: Rect, p: &Palette) {
    let ink = if p.dark {
        Color32::BLACK
    } else {
        Color32::WHITE
    };
    painter.rect(rect, 3, p.got, Stroke::new(1.5, ink), StrokeKind::Outside);
    icons::paint(painter, rect.shrink(2.5), Icon::Check, ink);
}

/// A disk's usage bar: the used part in the size ramp's color for how full it is, so a
/// nearly full disk reads hot.
pub fn paint_usage(painter: &egui::Painter, bar: Rect, fraction: f32, p: &Palette) {
    let fraction = fraction.clamp(0.0, 1.0);
    let step = ((fraction * 6.0) as usize).min(5);
    paint_meter(painter, bar, fraction, p.sunk, p.size[step.max(1)]);
}

/// The legend of a ramp: its title above six blocks, each named below. `rect` is the
/// whole legend.
pub fn paint_legend(
    painter: &egui::Painter,
    rect: Rect,
    title: &str,
    colors: &[Color32; 6],
    labels: &[impl AsRef<str>],
    p: &Palette,
) {
    painter.text(
        rect.left_top(),
        Align2::LEFT_TOP,
        title,
        theme::text::caption(),
        p.text_muted,
    );
    let w = rect.width() / 6.0;
    let bar_top = rect.top() + 21.0;
    for (i, color) in colors.iter().enumerate() {
        let r = Rect::from_min_size(pos2(rect.left() + i as f32 * w, bar_top), vec2(w, 9.0));
        let radius = CornerRadius {
            nw: if i == 0 { 3 } else { 0 },
            sw: if i == 0 { 3 } else { 0 },
            ne: if i == 5 { 3 } else { 0 },
            se: if i == 5 { 3 } else { 0 },
        };
        painter.rect_filled(r, radius, *color);
    }
    // Each name starts under its block, or just after the one before when that ran
    // long; the last ends at the legend's right edge.
    let font = theme::regular(11.5);
    let y = bar_top + 15.0;
    let mut cursor = rect.left();
    for (i, label) in labels.iter().take(6).enumerate() {
        let start = (rect.left() + i as f32 * w).max(cursor);
        if i == 5 {
            let galley = text_line(
                painter,
                label.as_ref(),
                font.clone(),
                p.text_muted,
                rect.right() - cursor,
            );
            painter.galley(
                pos2(rect.right() - galley.size().x, y),
                galley,
                p.text_muted,
            );
        } else {
            let end = rect.left() + (i as f32 + if i == 0 { 1.6 } else { 1.0 }) * w - 4.0;
            let galley = text_line(
                painter,
                label.as_ref(),
                font.clone(),
                p.text_muted,
                end - start,
            );
            cursor = start + galley.size().x + 8.0;
            painter.galley(pos2(start, y), galley, p.text_muted);
        }
    }
}

/// How tall `paint_legend` draws.
pub const LEGEND_HEIGHT: f32 = 44.0;

/// Text that acts like a link.
pub fn link(ui: &mut Ui, text: &str, size: f32) -> Response {
    let p = theme::palette_in(ui);
    let response = ui.add(
        egui::Label::new(
            egui::RichText::new(text)
                .font(theme::regular(size))
                .color(p.text),
        )
        .sense(Sense::click()),
    );
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    // Links are underlined, so they don't depend on color; hovering thickens the line.
    let r = response.rect;
    ui.painter().line_segment(
        [
            r.left_bottom() + vec2(0.0, 0.5),
            r.right_bottom() + vec2(0.0, 0.5),
        ],
        Stroke::new(if response.hovered() { 1.5 } else { 1.0 }, p.text),
    );
    response
}

/// One line of text, cut with "…" when it is wider than `max_width`.
pub fn text_line(
    painter: &egui::Painter,
    text: impl Into<String>,
    font: egui::FontId,
    color: Color32,
    max_width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text.into(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(max_width.max(1.0));
    painter.layout_job(job)
}

/// A smaller pill switch, for options inside a section.
pub fn segmented_small<T: PartialEq + Copy>(
    ui: &mut Ui,
    current: T,
    options: &[(T, &str)],
) -> Option<T> {
    let p = theme::palette_in(ui);
    let font = theme::text::label();
    let widths: Vec<f32> = options
        .iter()
        .map(|(_, label)| {
            ui.painter()
                .layout_no_wrap(label.to_string(), font.clone(), Color32::PLACEHOLDER)
                .size()
                .x
                + 20.0
        })
        .collect();
    let (outer, _) =
        ui.allocate_exact_size(vec2(widths.iter().sum::<f32>() + 4.0, 28.0), Sense::hover());
    ui.painter().rect_filled(outer, p.r_control, track(p));
    let mut x = outer.left() + 2.0;
    let mut clicked = None;
    for ((value, label), w) in options.iter().zip(widths) {
        let rect = Rect::from_min_size(egui::pos2(x, outer.top() + 2.0), vec2(w, 24.0));
        x += w;
        let response = ui.interact(
            rect,
            ui.scope_id().with(("small-segment", *label)),
            Sense::click(),
        );
        let active = *value == current;
        response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, active, *label));
        if active {
            ui.painter()
                .rect_filled(rect, p.r_control.saturating_sub(2), p.accent_fill);
        }
        let ink = if active { p.accent_fill_text } else { p.text };
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            *label,
            font.clone(),
            ink,
        );
        if response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
            && !active
        {
            clicked = Some(*value);
        }
    }
    clicked
}

/// A path as parts with small chevrons between them, the last one in bold, fitted to the
/// space left in `ui`: the first part and as many of the last as fit, with "…" between.
/// `parts` pairs each name with whether it can be clicked. Returns the index clicked.
pub fn breadcrumbs(ui: &mut Ui, parts: &[(String, bool)]) -> Option<usize> {
    let p = theme::palette_in(ui);
    let width_of = |text: &str, bold: bool| {
        let font = if bold {
            theme::bold(14.0)
        } else {
            theme::text::row()
        };
        ui.painter()
            .layout_no_wrap(text.to_string(), font, Color32::PLACEHOLDER)
            .size()
            .x
            + 20.0
    };
    let room = ui.available_width();
    let fits = |keep: usize| {
        let tail = &parts[parts.len() - keep..];
        let head = if keep < parts.len() {
            width_of(&parts[0].0, false) + 20.0
        } else {
            0.0
        };
        head + tail
            .iter()
            .enumerate()
            .map(|(i, (name, _))| width_of(name, i == tail.len() - 1))
            .sum::<f32>()
            <= room
    };
    let mut keep = parts.len().min(4);
    while keep > 1 && !fits(keep) {
        keep -= 1;
    }
    // (index into parts, or None for "…")
    let mut shown: Vec<Option<usize>> = Vec::new();
    if keep < parts.len() {
        if keep + 1 < parts.len() && fits(keep) {
            shown.push(Some(0));
        }
        shown.push(None);
    }
    shown.extend((parts.len() - keep..parts.len()).map(Some));

    let mut clicked = None;
    ui.spacing_mut().item_spacing.x = 6.0;
    for (i, part) in shown.iter().enumerate() {
        if i > 0 {
            let (r, _) = ui.allocate_exact_size(vec2(8.0, 12.0), Sense::hover());
            icons::paint(ui.painter(), r, Icon::Forward, p.text_muted);
        }
        let Some(index) = *part else {
            ui.label(egui::RichText::new("…").color(p.text_muted));
            continue;
        };
        let (name, clickable) = &parts[index];
        if i == shown.len() - 1 {
            ui.add(egui::Label::new(egui::RichText::new(name).font(theme::bold(14.0))).truncate());
            continue;
        }
        let label = egui::Label::new(
            egui::RichText::new(name)
                .font(theme::text::row())
                .color(p.text_muted),
        );
        if *clickable {
            if ui
                .add(label.sense(Sense::click()))
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                clicked = Some(index);
            }
        } else {
            ui.add(label);
        }
    }
    clicked
}

/// The parts of `path` for `breadcrumbs`, none clickable, with the startup disk's
/// root ("/") named `disk`.
pub fn path_parts(path: &std::path::Path, disk: &str) -> Vec<(String, bool)> {
    path.iter()
        .map(|part| {
            let name = part.to_string_lossy().into_owned();
            (if name == "/" { disk.to_string() } else { name }, false)
        })
        .collect()
}
