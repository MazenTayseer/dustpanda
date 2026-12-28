//! A command to run, with a Copy button.

use super::icons::{self, Icon};
use super::{Kind, button_sized, text_line};
use crate::theme;
use egui::{self, Rect, Sense, Ui, Vec2, pos2, vec2};

/// A command to run, on a sunk line `width` wide: a terminal icon, the command (cut to
/// fit), and with `copy` a Copy button at the end. Returns whether Copy was clicked.
pub fn command_box(ui: &mut Ui, command: &str, width: f32, copy: bool) -> bool {
    let p = theme::palette_in(ui);
    let height = if copy { 38.0 } else { 28.0 };
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    // The ground first, so the Copy button draws over it.
    ui.painter()
        .rect_filled(rect, theme::radius::CONTROL, p.sunk);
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
