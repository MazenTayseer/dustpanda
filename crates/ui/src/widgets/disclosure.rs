//! The triangle that opens and closes a row of a list.

use super::icons::{self, Icon};
use crate::theme;
use egui::{Pos2, Rect, Sense, Ui, Vec2, WidgetInfo};

/// The triangle's own size, and the square around it that takes the click.
const ICON: f32 = 12.0;
const HIT: f32 = 22.0;

/// A disclosure triangle centered on `at` for the row called `name`, drawn over the row so
/// it takes its own clicks. True when clicked.
pub fn disclosure(
    ui: &Ui,
    at: Pos2,
    id: impl std::hash::Hash + std::fmt::Debug,
    open: bool,
    name: &str,
) -> bool {
    let hit = Rect::from_center_size(at, Vec2::splat(HIT));
    let what = if open { "Close" } else { "Open" };
    let response = ui
        .interact(hit, ui.scope_id().with(("disclosure", id)), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    response.widget_info(|| {
        WidgetInfo::selected(egui::Role::Button, true, open, format!("{what} {name}"))
    });
    let p = theme::palette(ui.ctx());
    icons::paint(
        ui.painter(),
        Rect::from_center_size(at, Vec2::splat(ICON)),
        if open {
            Icon::ChevronOpen
        } else {
            Icon::Chevron
        },
        if response.hovered() {
            p.text
        } else {
            p.text_muted
        },
    );
    response.clicked()
}
