//! A question field with its own button inside, which stays quiet until something is typed.

use super::button::button_in_field;
use super::icon_button_sized;
use super::icons::{self, Icon};
use super::search_input::line_edit;
use crate::{motion, theme};
use egui::{
    self, Color32, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, pos2,
    vec2,
};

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

/// How long things take to ease in, in seconds, and out, which is quicker.
const EASE_IN: f32 = 0.18;
const EASE_OUT: f32 = 0.10;
/// How long the line takes around the box when it is chosen.
const RING_IN: f32 = 0.32;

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

/// A box for a question, a page's main place to type: a sparkle, the field, an × once there is text, and the button.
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
    // Set apart from what is around it: a nearer fill, and an edge that
    // answers the pointer. A question that waits is no place to type, so it stays flat.
    let id = field.id;
    let over = !ask.waits && ui.rect_contains_pointer(rect);
    let over = eased(ui, id.with("over"), over, EASE_IN);
    let rest = theme::mix(p.border_strong, p.text, 0.18);
    let edge = if ask.waits {
        p.border_strong
    } else {
        theme::mix(rest, p.text, 0.45 * over)
    };
    let fill = if ask.waits { p.bg } else { p.field() };
    let edge = Stroke::new(1.0, edge);
    ui.painter()
        .rect(rect, theme::radius::PANEL, fill, edge, StrokeKind::Inside);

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
    icons::paint(ui.painter(), icon, Icon::Sparkle, p.accent);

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
        let focused = response.has_focus();
        let shown = eased(ui, id.with("ring"), focused, RING_IN);
        ring(ui.painter(), rect, p.accent, focused, shown);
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
        let lit = eased(ui, id.with("ready"), ready, EASE_IN);
        let mut end = ui.new_child(egui::UiBuilder::new().max_rect(button));
        if button_in_field(&mut end, ask.action, ready, lit, button.size()).clicked() {
            clicked = Some(AskClick::Ask);
        }
    }
    clicked
}

/// How far `on` has come, 0 to 1: quick at first, then settling. At once with Reduce Motion.
fn eased(ui: &Ui, id: egui::Id, on: bool, seconds: f32) -> f32 {
    let seconds = match (motion::reduced(ui.ctx()), on) {
        (true, _) => 0.0,
        (false, true) => seconds,
        (false, false) => EASE_OUT,
    };
    let ease = egui::emath::easing::cubic_out;
    ui.ctx()
        .animate_bool_with_time_and_easing(id, on, seconds, ease)
}

/// The line around the box while it is typed in. It starts at the sparkle and runs both ways
/// until its ends meet in the far corner; leaving, the whole line fades.
fn ring(painter: &egui::Painter, rect: Rect, color: Color32, focused: bool, shown: f32) {
    if shown <= 0.0 {
        return;
    }
    if !focused || shown >= 1.0 {
        let line = Stroke::new(2.0, color.gamma_multiply(shown));
        painter.rect_stroke(rect, theme::radius::PANEL, line, StrokeKind::Inside);
        return;
    }
    for path in halves(rect.shrink(1.0), f32::from(theme::radius::PANEL) - 1.0) {
        let line = Stroke::new(2.0, color);
        painter.add(egui::Shape::line(first_part(&path, shown), line));
    }
}

/// A box's edge in two paths from its top left corner to its bottom right one: over the top,
/// and down the left side.
fn halves(rect: Rect, radius: f32) -> [Vec<Pos2>; 2] {
    const STEPS: usize = 6;
    // A corner's points, between two directions, in turns.
    let corner = |center: Pos2, from: f32, to: f32| {
        (0..=STEPS).map(move |step| {
            let turn = egui::lerp(from..=to, step as f32 / STEPS as f32) * std::f32::consts::TAU;
            center + radius * egui::vec2(turn.cos(), turn.sin())
        })
    };
    let inner = rect.shrink(radius);
    let over = corner(inner.left_top(), 0.625, 0.75)
        .chain(corner(inner.right_top(), 0.75, 1.0))
        .chain(corner(inner.right_bottom(), 0.0, 0.125));
    let down = corner(inner.left_top(), 0.625, 0.5)
        .chain(corner(inner.left_bottom(), 0.5, 0.25))
        .chain(corner(inner.right_bottom(), 0.25, 0.125));
    [over.collect(), down.collect()]
}

/// The first `share` of a path's length.
fn first_part(path: &[Pos2], share: f32) -> Vec<Pos2> {
    let length = |pair: &[Pos2]| pair[0].distance(pair[1]);
    let mut left = path.windows(2).map(length).sum::<f32>() * share;
    let mut part = vec![path[0]];
    for pair in path.windows(2) {
        let long = length(pair);
        if long >= left {
            part.push(pair[0].lerp(pair[1], left / long.max(f32::EPSILON)));
            break;
        }
        part.push(pair[1]);
        left -= long;
    }
    part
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_runs_from_the_sparkles_corner_to_the_far_one() {
        let rect = Rect::from_min_size(pos2(10.0, 20.0), vec2(300.0, 100.0));
        for path in halves(rect, 5.0) {
            let (start, end) = (path[0], path[path.len() - 1]);
            assert!(start.distance(rect.left_top()) < 3.0, "{start:?}");
            assert!(end.distance(rect.right_bottom()) < 3.0, "{end:?}");
            assert!(path.iter().all(|point| rect.expand(0.01).contains(*point)));

            let half = first_part(&path, 0.5);
            let length = |path: &[Pos2]| -> f32 {
                path.windows(2).map(|pair| pair[0].distance(pair[1])).sum()
            };
            assert!((length(&half) - length(&path) / 2.0).abs() < 0.1);
            assert_eq!(half[0], start);
        }
    }

    /// How far a change has come a moment after it.
    fn after_a_moment(reduced: bool) -> f32 {
        let ctx = egui::Context::default();
        let mut far = 0.0;
        for (time, on) in [(0.0, false), (0.02, true), (0.06, true)] {
            let input = egui::RawInput {
                time: Some(time),
                predicted_dt: 0.04,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                motion::set_reduced(ui.ctx(), reduced);
                far = eased(ui, egui::Id::unique("change"), on, EASE_IN);
            });
            output.textures_delta.clear();
        }
        far
    }

    #[test]
    fn changes_ease_in_unless_motion_is_reduced() {
        let far = after_a_moment(false);
        assert!(far > 0.0 && far < 1.0, "{far}");
        assert_eq!(after_a_moment(true), 1.0);
    }
}
