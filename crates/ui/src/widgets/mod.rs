//! Buttons and small controls drawn in the app's style.

pub mod icons;
pub mod menu;
pub mod places;

use crate::theme::{self, Palette};
use egui::{
    self, Align2, Color32, CornerRadius, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, Vec2,
    WidgetInfo, pos2, vec2,
};
use icons::Icon;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Outlined, for most actions.
    Normal,
    /// Solid in the text color: the main action of a screen.
    Primary,
    /// Solid in the accent color.
    Accent,
    AccentOutline,
    /// Solid hazard orange: only for deleting permanently.
    Danger,
    /// Outlined in red: the second, riskier choice next to a safe one.
    DangerOutline,
}

/// A button with a text label.
pub fn button(ui: &mut Ui, text: &str, kind: Kind, enabled: bool) -> Response {
    button_sized(ui, text, kind, enabled, theme::CONTROL_HEIGHT)
}

pub fn button_sized(ui: &mut Ui, text: &str, kind: Kind, enabled: bool, height: f32) -> Response {
    let p = theme::palette_in(ui);
    let galley = ui.painter().layout_no_wrap(
        text.to_string(),
        theme::semibold(14.0),
        Color32::PLACEHOLDER,
    );
    let padding = if height >= 34.0 { 16.0 } else { 12.0 };
    let size = vec2(galley.size().x + 2.0 * padding, height);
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
        let radius = CornerRadius::from(theme::RADIUS_CONTROL);
        ui.painter().rect(
            rect,
            radius,
            fade(fill),
            Stroke::new(2.0, fade(stroke)),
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
        Kind::Normal => (if hovered { p.sunk } else { p.bg }, p.border, p.text),
        Kind::Primary => (lift(p.text), lift(p.text), p.bg),
        Kind::Accent => (lift(p.accent_fill), lift(p.accent_fill), p.accent_fill_text),
        Kind::AccentOutline => (
            if hovered {
                p.selection
            } else {
                Color32::TRANSPARENT
            },
            p.accent,
            p.accent,
        ),
        Kind::Danger => (lift(p.danger), lift(p.danger), Color32::WHITE),
        Kind::DangerOutline => (
            if hovered {
                p.danger.gamma_multiply(0.12)
            } else {
                Color32::TRANSPARENT
            },
            p.danger,
            if p.dark {
                theme::mix(p.danger, Color32::WHITE, 0.35)
            } else {
                p.danger
            },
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
        theme::semibold(14.0),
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
    let paint = |part: &Response, radius: CornerRadius| {
        let (fill, _, ink) = colors(
            p,
            Kind::Primary,
            part.hovered() && enabled,
            part.is_pointer_button_down_on(),
        );
        ui.painter().rect_filled(part.rect, radius, fade(fill));
        fade(ink)
    };
    let ink = paint(
        &main,
        CornerRadius {
            nw: theme::RADIUS_CONTROL,
            sw: theme::RADIUS_CONTROL,
            ne: 0,
            se: 0,
        },
    );
    ui.painter()
        .galley(main_rect.center() - galley.size() / 2.0, galley, ink);
    let ink = paint(
        &arrow,
        CornerRadius {
            nw: 0,
            sw: 0,
            ne: theme::RADIUS_CONTROL,
            se: theme::RADIUS_CONTROL,
        },
    );
    icons::paint(
        ui.painter(),
        Rect::from_center_size(arrow_rect.center() + vec2(-1.0, 0.5), Vec2::splat(12.0)),
        Icon::ChevronOpen,
        ink,
    );
    // A hairline in the button's own ink keeps the two parts readable as one control.
    ui.painter().vline(
        arrow_rect.left(),
        arrow_rect.y_range().shrink(7.0),
        Stroke::new(1.0, ink.gamma_multiply(0.3)),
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
            p.border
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
            theme::RADIUS_CONTROL,
            fill,
            Stroke::new(2.0, border),
            StrokeKind::Inside,
        );
        let color = match (enabled, hovered) {
            (false, _) => p.text_muted.gamma_multiply(0.45),
            (true, true) => p.text,
            (true, false) => p.text_muted,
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

/// A switch between a few options; the chosen one is set in reverse (text-colored
/// plate, background-colored text), like a lit sign. Returns the option clicked, if any.
pub fn segmented<T: PartialEq + Copy>(
    ui: &mut Ui,
    current: T,
    options: &[(T, &str)],
    width: Option<f32>,
) -> Option<T> {
    let p = theme::palette_in(ui);
    let font = theme::semibold(14.0);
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
    ui.painter()
        .rect_filled(outer, theme::RADIUS_CONTROL, p.sunk);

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
        if active {
            ui.painter().rect_filled(rect, 3, p.text);
        } else if response.hovered() {
            ui.painter().rect_filled(rect, 3, p.hover);
        }
        let ink = if active {
            p.bg
        } else if response.hovered() {
            p.text
        } else {
            p.text_muted
        };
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

/// A small colored square, used to mark file types.
pub fn swatch(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
    ui.painter().rect_filled(rect, 2, color);
}

/// A bin plate: a square in a bin's color with its number (01 to 08) stenciled on it, so
/// a category never depends on color alone. `bin` counts from 0; `fill` may be a softened
/// shade of the bin's color.
pub fn paint_plate(painter: &egui::Painter, rect: Rect, bin: usize, fill: Color32, p: &Palette) {
    painter.rect_filled(rect, 3, fill);
    let size = (rect.height() * 0.62).round().max(9.0);
    painter.text(
        rect.center() + vec2(0.0, 0.5),
        Align2::CENTER_CENTER,
        format!("{:02}", bin + 1),
        theme::condensed(size),
        p.ink_on(fill),
    );
}

/// A capacity gauge: the used part filled in ink, the free part hatched, with `used` (a
/// label) under its left end and `free` under its right end. `fraction` is how full it is.
pub fn paint_gauge(
    painter: &egui::Painter,
    bar: Rect,
    fraction: f32,
    used: &str,
    free: &str,
    p: &Palette,
) {
    painter.rect_filled(bar, 3, p.sunk);
    let free_part = Rect::from_x_y_ranges(
        bar.left() + bar.width() * fraction.clamp(0.0, 1.0)..=bar.right(),
        bar.y_range(),
    );
    let hatch = painter.with_clip_rect(free_part.intersect(painter.clip_rect()));
    let mut x = free_part.left() - bar.height();
    while x < free_part.right() {
        hatch.line_segment(
            [pos2(x, bar.bottom()), pos2(x + bar.height(), bar.top())],
            Stroke::new(1.0, p.tm_stripe),
        );
        x += 6.0;
    }
    let filled = Rect::from_x_y_ranges(bar.left()..=free_part.left(), bar.y_range());
    painter.rect_filled(filled, 3, p.text);
    painter.text(
        pos2(bar.left(), bar.bottom() + 12.0),
        Align2::LEFT_CENTER,
        used,
        theme::regular(12.0),
        p.text_muted,
    );
    painter.text(
        pos2(bar.right(), bar.bottom() + 12.0),
        Align2::RIGHT_CENTER,
        free,
        theme::semibold(12.0),
        p.text,
    );
}

/// Text that acts like a link.
pub fn link(ui: &mut Ui, text: &str, size: f32) -> Response {
    let p = theme::palette_in(ui);
    let response = ui.add(
        egui::Label::new(
            egui::RichText::new(text)
                .font(theme::regular(size))
                .color(p.accent),
        )
        .sense(Sense::click()),
    );
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if response.hovered() {
        let r = response.rect;
        ui.painter().line_segment(
            [
                r.left_bottom() + vec2(0.0, 1.0),
                r.right_bottom() + vec2(0.0, 1.0),
            ],
            Stroke::new(1.0, p.accent),
        );
    }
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
    let font = theme::medium(13.0);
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
    ui.painter()
        .rect_filled(outer, theme::RADIUS_CONTROL, p.sunk);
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
            ui.painter().rect_filled(rect, 3, p.text);
        }
        let ink = if active {
            p.bg
        } else if response.hovered() {
            p.text
        } else {
            p.text_muted
        };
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
