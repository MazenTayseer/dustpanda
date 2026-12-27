//! A question field with its own button inside, which stays quiet until something is typed.

use super::button::{Kind, button_min};
use super::icon_button_sized;
use super::icons::{self, Icon};
use super::search_input::line_edit;
use crate::theme;
use egui::{self, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, pos2, vec2};

/// The button in the box, and any that should stand over it in the same column.
pub const ASK_BUTTON: Vec2 = vec2(96.0, 44.0);

/// From the box's edge to its text and icon, and to its buttons.
const INSET: f32 = 16.0;
const BUTTON_INSET: f32 = 10.0;
const ICON: f32 = 20.0;
const ICON_GAP: f32 = 10.0;
const CLEAR: f32 = 36.0;
const GAP: f32 = 16.0;
/// The text's part of a box with a foot, at least, and the space under it.
const TEXT_HEIGHT: f32 = 32.0;
const TEXT_GAP: f32 = 8.0;

/// What a question box says.
pub struct AskBox<'a> {
    /// Shown while it is empty; also the field's accessible name.
    pub hint: &'a str,
    /// The button's label.
    pub action: &'a str,
    pub width: f32,
    /// The question was asked and waits for its answer: it can only be taken back.
    pub waits: bool,
}

/// What happened in a question box.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AskClick {
    /// The button, or Return in the field: there is a question.
    Ask,
    /// The × of a question that waits.
    Remove,
}

/// A box for a question: a sparkle, the field, an × once there is text, and the button.
/// With a `foot` the field grows with the text, and the foot shares the line under it with
/// the button; without one everything is on one line.
pub fn ask_box(
    ui: &mut Ui,
    text: &mut String,
    ask: &AskBox,
    foot: Option<&mut dyn FnMut(&mut Ui)>,
) -> Option<AskClick> {
    let p = theme::palette_in(ui);
    let font = theme::text::question();
    // The icon's drawing is narrower than its box, so it moves out to line up with the text.
    let text_left = INSET - 2.0 + ICON + ICON_GAP;
    let tall = foot.is_some() || ask.waits;
    let text_height = if tall {
        let room = ask.width - text_left - CLEAR - BUTTON_INSET;
        let lines = ui
            .painter()
            .layout(text.clone(), font.clone(), p.text, room);
        lines.size().y.max(TEXT_HEIGHT)
    } else {
        ASK_BUTTON.y
    };
    let height = if tall {
        INSET + text_height + TEXT_GAP + ASK_BUTTON.y + BUTTON_INSET
    } else {
        ASK_BUTTON.y + 2.0 * (BUTTON_INSET + 1.0)
    };
    let sense = if ask.waits {
        Sense::hover()
    } else {
        Sense::click()
    };
    let (rect, field) = ui.allocate_exact_size(vec2(ask.width, height), sense);
    let edge = Stroke::new(1.0, p.border_strong);
    ui.painter()
        .rect(rect, p.r_panel, p.bg, edge, StrokeKind::Inside);

    let line = ui.fonts_mut(|fonts| fonts.row_height(&font));
    // The first line's middle.
    let y = if tall {
        rect.top() + INSET + line / 2.0
    } else {
        rect.center().y
    };
    let icon = Rect::from_center_size(
        pos2(rect.left() + INSET - 2.0 + ICON / 2.0, y),
        Vec2::splat(ICON),
    );
    icons::paint(ui.painter(), icon, Icon::Sparkle, p.text);

    // A foot's line, or the box's only one.
    let slack = if tall {
        BUTTON_INSET
    } else {
        (height - ASK_BUTTON.y) / 2.0
    };
    let bottom = Rect::from_min_max(
        pos2(rect.left() + INSET, rect.bottom() - slack - ASK_BUTTON.y),
        pos2(rect.right() - BUTTON_INSET, rect.bottom() - slack),
    );
    let label = ui.painter().layout_no_wrap(
        ask.action.to_owned(),
        theme::text::button(),
        egui::Color32::PLACEHOLDER,
    );
    let button_width = if ask.waits {
        0.0
    } else {
        (label.size().x + 32.0).max(ASK_BUTTON.x)
    };
    let button = bottom.with_min_x(bottom.right() - button_width);

    let clear_right = if tall {
        rect.right() - BUTTON_INSET
    } else {
        button.left() - ICON_GAP
    };
    let clear = Rect::from_center_size(pos2(clear_right - CLEAR / 2.0, y), Vec2::splat(CLEAR));
    let text_x = egui::Rangef::new(rect.left() + text_left, clear.left());

    let mut clicked = None;
    // In a ui of its own, so what follows goes under the box and not under the text.
    let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    if ask.waits {
        let lines = inside
            .painter()
            .layout(text.clone(), font, p.text, text_x.span());
        inside
            .painter()
            .galley(pos2(text_x.min, y - line / 2.0), lines, p.text);
        field.widget_info(|| {
            WidgetInfo::labeled(egui::Role::Label, true, format!("Your question: {text}"))
        });
        if clear_button(ui, clear, "Remove the question") {
            clicked = Some(AskClick::Remove);
        }
    } else {
        let field = field.on_hover_cursor(egui::CursorIcon::Text);
        let mut response = if tall {
            let at = Rect::from_x_y_ranges(
                text_x,
                egui::Rangef::new(y - line / 2.0, y - line / 2.0 + text_height),
            );
            lines_edit(&mut inside, at, text, ask.hint, font)
        } else {
            line_edit(&mut inside, text_x, y, text, ask.hint, font)
        };
        if field.clicked() {
            response.request_focus();
        }
        if !text.is_empty() && clear_button(ui, clear, "Clear the question") {
            text.clear();
            response.mark_changed();
            response.request_focus();
        }
        // One line gives up the keyboard on Return; several lines keep it.
        let returned = ui.input(|i| i.key_pressed(egui::Key::Enter) && !i.modifiers.shift);
        let entered = returned && (response.lost_focus() || (tall && response.has_focus()));
        if entered && !text.trim().is_empty() {
            clicked = Some(AskClick::Ask);
        }
        if response.has_focus() {
            let ring = Stroke::new(2.0, if p.dark { p.accent } else { p.text });
            ui.painter()
                .rect_stroke(rect, p.r_panel, ring, StrokeKind::Inside);
        }
    }

    if let Some(foot) = foot {
        let room = bottom.with_max_x(if ask.waits {
            bottom.right()
        } else {
            button.left() - GAP
        });
        let row = egui::Layout::left_to_right(egui::Align::Center);
        let mut line = ui.new_child(egui::UiBuilder::new().max_rect(room).layout(row));
        line.spacing_mut().item_spacing.x = GAP;
        foot(&mut line);
    }
    if !ask.waits {
        let ready = !text.trim().is_empty();
        let kind = if ready { Kind::Primary } else { Kind::Idle };
        let mut end = ui.new_child(egui::UiBuilder::new().max_rect(button));
        if button_min(&mut end, ask.action, kind, ready, button.size()).clicked() {
            clicked = Some(AskClick::Ask);
        }
    }
    clicked
}

fn clear_button(ui: &mut Ui, at: Rect, label: &str) -> bool {
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(at));
    icon_button_sized(&mut child, Icon::Close, label, at.height()).clicked()
}

/// The text of a field that grows: Return doesn't start a new line, ⇧Return does.
fn lines_edit(
    ui: &mut Ui,
    at: Rect,
    text: &mut String,
    hint: &str,
    font: egui::FontId,
) -> Response {
    let p = theme::palette_in(ui);
    let edit = egui::TextEdit::multiline(text)
        .hint_text(
            egui::RichText::new(hint)
                .font(font.clone())
                .color(p.text_muted),
        )
        .font(font)
        .text_color(p.text)
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .desired_rows(1)
        .desired_width(at.width())
        .return_key(egui::KeyboardShortcut::new(
            egui::Modifiers::SHIFT,
            egui::Key::Enter,
        ));
    // One line is as tall as its text, not as a button.
    let control = std::mem::replace(&mut ui.spacing_mut().interact_size.y, 0.0);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(at));
    let response = child.add(edit);
    ui.spacing_mut().interact_size.y = control;
    response.widget_info(|| WidgetInfo {
        label: Some(hint.to_owned()),
        ..WidgetInfo::text_edit(true, "", &*text, hint)
    });
    response
}
