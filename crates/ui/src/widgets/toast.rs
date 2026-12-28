//! A toast: a short message floating over the bottom right of the window.

use crate::theme::{self, space};
use egui::{self, Frame, Label, Margin, RichText, pos2, vec2};

/// How far apart toasts shown at once are stacked.
const STACK_STEP: f32 = 44.0;

/// Around the words, inside the toast.
const PADDING: egui::Vec2 = vec2(16.0, 9.0);

const SPINNER: f32 = 13.0;
const SPINNER_GAP: f32 = 8.0;

/// What a toast says, which picks its color.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ToastKind {
    /// Something was done: green, so it is not taken for a button.
    Done,
    /// Anything else, such as why something was refused.
    Note,
    /// Something is under way: with a spinner.
    Progress,
}

fn right_id() -> egui::Id {
    egui::Id::unique("toasts-left-of")
}

fn bottom_id() -> egui::Id {
    egui::Id::unique("toasts-above")
}

/// Remembers an edge for the toasts of this frame only.
fn mark(ctx: &egui::Context, id: egui::Id, at: f32) {
    let frame = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| d.insert_temp(id, (frame, at)));
}

/// The edge marked this frame, if any.
fn marked(ctx: &egui::Context, id: egui::Id) -> Option<f32> {
    let frame = ctx.cumulative_frame_nr();
    ctx.data(|d| d.get_temp::<(u64, f32)>(id))
        .filter(|(marked_in, _)| *marked_in == frame)
        .map(|(_, at)| at)
}

/// Keeps this frame's toasts left of `x`: called by a pane on the window's right (the AI
/// helper), so they float over the main area and never over the pane.
pub fn keep_toasts_left_of(ctx: &egui::Context, x: f32) {
    mark(ctx, right_id(), x);
}

/// Keeps this frame's toasts above `y`: called by the Cleanup bar, so they float above it
/// when it shows and at the window's bottom when it doesn't.
pub(crate) fn keep_toasts_above(ctx: &egui::Context, y: f32) {
    mark(ctx, bottom_id(), y);
}

/// Shows `message` at the bottom right this frame, above the Cleanup bar if there is one.
/// Toasts shown in the same frame stack upwards.
pub fn toast(ctx: &egui::Context, id: egui::Id, message: &str, kind: ToastKind) {
    let p = theme::palette(ctx);
    let (fill, ink) = match kind {
        ToastKind::Done => (p.success, p.success_text),
        ToastKind::Note | ToastKind::Progress => (p.accent_fill, p.accent_fill_text),
    };
    let spinner = kind == ToastKind::Progress;
    let frame = ctx.cumulative_frame_nr();
    // How many toasts this frame has shown already.
    let below = ctx.data_mut(|d| {
        let shown = d
            .get_temp_mut_or_insert_with(egui::Id::unique("toasts-this-frame"), || (frame, 0usize));
        if shown.0 != frame {
            *shown = (frame, 0);
        }
        shown.1 += 1;
        shown.1 - 1
    });
    let window = ctx.content_rect();
    let right = marked(ctx, right_id()).unwrap_or(window.right());
    let bottom = marked(ctx, bottom_id()).unwrap_or(window.bottom());
    // Measured first: an Area placed by its bottom right corner goes by the size it had the
    // last time, so new words would start out in the wrong place.
    let words = ctx.fonts_mut(|f| {
        f.layout_no_wrap(message.to_owned(), theme::text::small_strong(), ink)
            .size()
    });
    let spinner_width = if spinner { SPINNER + SPINNER_GAP } else { 0.0 };
    let size = vec2(words.x + spinner_width, words.y) + 2.0 * PADDING;
    let at = pos2(
        right - space::FLOAT_INSET - size.x,
        bottom - space::FLOAT_INSET - below as f32 * STACK_STEP - size.y,
    );
    egui::Area::new(id)
        .fixed_pos(at)
        .constrain(false)
        .order(egui::Order::Tooltip)
        .interactable(false)
        .show(ctx, |ui| {
            Frame::new()
                .fill(fill)
                .corner_radius(theme::radius::CONTROL)
                .inner_margin(Margin::symmetric(PADDING.x as i8, PADDING.y as i8))
                .show(ui, |ui| {
                    // A row as tall as its text, so a toast with a spinner is as tall as one
                    // without and the stack keeps even gaps.
                    ui.spacing_mut().interact_size = vec2(0.0, 0.0);
                    ui.spacing_mut().item_spacing.x = SPINNER_GAP;
                    ui.horizontal(|ui| {
                        if spinner {
                            ui.add(egui::Spinner::new().size(SPINNER).color(ink));
                        }
                        // One line: the message sets the toast's width.
                        let words = ui.add(
                            Label::new(
                                RichText::new(message)
                                    .font(theme::text::small_strong())
                                    .color(ink),
                            )
                            .extend(),
                        );
                        crate::a11y::announce(&words);
                    });
                });
        });
}
