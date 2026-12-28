//! A search field.

use super::icon_button_sized;
use super::icons::{self, Icon};
use crate::theme;
use egui::{self, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, pos2, vec2};

/// How tall a search field is.
pub const SEARCH_HEIGHT: f32 = 32.0;

const INSET: f32 = 10.0;
const ICON: f32 = 14.0;
const CLEAR: f32 = 24.0;

/// A search field `width` wide: a magnifying glass, what is typed (or `hint`) in the
/// middle of the field's height, and an × that clears it. `hint` is also its accessible
/// name. The response is the text's: `changed()` when typing or the × changed `text`.
pub fn search_input(ui: &mut Ui, text: &mut String, hint: &str, width: f32) -> Response {
    let p = theme::palette_in(ui);
    let (rect, field) = ui.allocate_exact_size(vec2(width, SEARCH_HEIGHT), Sense::click());
    let field = field.on_hover_cursor(egui::CursorIcon::Text);
    ui.painter()
        .rect_filled(rect, theme::radius::CONTROL, p.sunk);
    icons::paint(
        ui.painter(),
        Rect::from_center_size(
            pos2(rect.left() + INSET + ICON / 2.0, rect.center().y),
            Vec2::splat(ICON),
        ),
        Icon::Search,
        p.text_muted,
    );

    let clear = Rect::from_center_size(
        pos2(rect.right() - 4.0 - CLEAR / 2.0, rect.center().y),
        Vec2::splat(CLEAR),
    );
    let mut response = line_edit(
        ui,
        egui::Rangef::new(rect.left() + INSET + ICON + 8.0, clear.left() - 4.0),
        rect.center().y,
        text,
        hint,
        theme::text::body(),
    );
    if field.clicked() {
        response.request_focus();
    }
    if !text.is_empty() {
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(clear));
        if icon_button_sized(&mut child, Icon::Close, "Clear the search", CLEAR).clicked() {
            text.clear();
            response.mark_changed();
            response.request_focus();
        }
    }
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect,
            theme::radius::CONTROL,
            Stroke::new(1.5, p.accent),
            StrokeKind::Inside,
        );
    }
    response
}

/// The text of a field: one line from `x.min` to `x.max`, centered on `y`. `hint` shows
/// while it is empty and is its accessible name.
pub(super) fn line_edit(
    ui: &mut Ui,
    x: egui::Rangef,
    y: f32,
    text: &mut String,
    hint: &str,
    font: egui::FontId,
) -> Response {
    let p = theme::palette_in(ui);
    // Exactly one line of text tall and centered, so the space above and below is even
    // whatever the font.
    let line = ui.fonts_mut(|fonts| fonts.row_height(&font));
    let edit = Rect::from_x_y_ranges(x, y - line / 2.0..=y + line / 2.0);
    // A text field is at least `interact_size` tall, which would hang out of this one.
    let control = std::mem::replace(&mut ui.spacing_mut().interact_size.y, line);
    let response = ui.put(
        edit,
        egui::TextEdit::singleline(text)
            .hint_text(
                egui::RichText::new(hint)
                    .font(font.clone())
                    .color(p.text_muted),
            )
            .font(font)
            .text_color(p.text)
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::ZERO)
            .desired_width(edit.width()),
    );
    ui.spacing_mut().interact_size.y = control;
    response.widget_info(|| WidgetInfo {
        label: Some(hint.to_owned()),
        ..WidgetInfo::text_edit(true, "", &*text, hint)
    });
    response
}
