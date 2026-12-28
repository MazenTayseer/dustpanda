//! A switch between a few options, in two sizes.

use super::hover_tint;
use crate::theme::{self, Palette};
use egui::{self, Align2, Color32, Rect, Role, Sense, Ui, WidgetInfo, vec2};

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
    ui.painter()
        .rect_filled(outer, theme::radius::CONTROL, track(p));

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
        let inner = theme::radius::CONTROL.saturating_sub(2);
        if active {
            ui.painter().rect_filled(rect, inner, p.accent_fill);
        } else if response.hovered() {
            let tint = hover_tint(p, response.is_pointer_button_down_on());
            ui.painter().rect_filled(rect, inner, tint);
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
    ui.painter()
        .rect_filled(outer, theme::radius::CONTROL, track(p));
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
            ui.painter().rect_filled(
                rect,
                theme::radius::CONTROL.saturating_sub(2),
                p.accent_fill,
            );
        } else if response.hovered() {
            let tint = hover_tint(p, response.is_pointer_button_down_on());
            ui.painter()
                .rect_filled(rect, theme::radius::CONTROL.saturating_sub(2), tint);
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
