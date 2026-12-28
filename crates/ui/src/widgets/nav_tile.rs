//! A section of a window, in the column that switches between them.

use super::icons::{self, Icon};
use crate::theme;
use egui::{self, Align2, Rect, Response, Role, Sense, Ui, Vec2, WidgetInfo, vec2};

/// A tile of `size` with an icon over its name, filled while its section is the one
/// shown (`on`). `about` is its tooltip.
pub fn nav_tile(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    about: &str,
    on: bool,
    size: Vec2,
) -> Response {
    let p = theme::palette_in(ui);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, on, label));
    let hovered = response.hovered();
    let painter = ui.painter();
    if on {
        painter.rect_filled(rect, theme::radius::CONTROL, p.selection);
    } else if hovered {
        painter.rect_filled(rect, theme::radius::CONTROL, p.hover);
    }
    let ink = if on || hovered { p.text } else { p.text_muted };
    let mark = Rect::from_center_size(rect.center() - vec2(0.0, 10.0), Vec2::splat(20.0));
    icons::paint(painter, mark, icon, ink);
    painter.text(
        rect.center() + vec2(0.0, 13.0),
        Align2::CENTER_CENTER,
        label,
        if on {
            theme::bold(11.0)
        } else {
            theme::medium(11.0)
        },
        ink,
    );
    response
        .on_hover_text(about)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}
