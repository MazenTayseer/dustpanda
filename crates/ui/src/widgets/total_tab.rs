//! A tab that is a figure: a side of a scan and what it adds up to.

use super::icons::{self, Icon};
use crate::format;
use crate::theme;
use egui::{self, Pos2, Rect, Response, Role, Sense, Ui, WidgetInfo, pos2, vec2};

/// How tall a total's tab is.
pub const TOTAL_TAB_HEIGHT: f32 = 58.0;

/// A card at `at` with a total of `bytes` over what it is ("in projects"). The tab shown
/// (`on`) is filled and ringed; another is dimmed with an arrow, and pressing it switches.
/// The response's `rect` is the card's.
pub fn total_tab(ui: &mut Ui, at: Pos2, bytes: u64, label: &str, on: bool) -> Response {
    let p = theme::palette_in(ui);
    let (value, unit) = format::split_bytes(bytes);
    let ink = if on { p.text } else { p.text_muted };
    let size = ui
        .painter()
        .layout_no_wrap(format!("{value} {unit}"), theme::heavy(28.0), ink);
    let words = ui
        .painter()
        .layout_no_wrap(label.to_string(), theme::text::small_strong(), ink);
    let arrow = if on { 0.0 } else { 14.0 };
    let width = size.size().x.max(words.size().x + arrow) + 34.0;
    let rect = Rect::from_min_size(at, vec2(width, TOTAL_TAB_HEIGHT));
    let response = ui
        .interact(rect, ui.scope_id().with(("total", label)), Sense::click())
        .on_hover_cursor(if on {
            egui::CursorIcon::Default
        } else {
            egui::CursorIcon::PointingHand
        });
    response.widget_info(|| {
        WidgetInfo::selected(Role::Tab, true, on, format!("{value} {unit} {label}"))
    });
    let hovered = response.hovered() && !on;
    // The shown tab: the panel color ringed in ink (Daylight) or the accent (Ember).
    // The other: a lighter fill with a thin outline that darkens under the pointer.
    let (fill, stroke) = if on {
        let fill = if p.dark { p.hover } else { p.bg };
        let line = if p.dark { p.accent } else { p.text };
        (fill, egui::Stroke::new(2.0, line))
    } else {
        let fill = if hovered {
            p.hover
        } else if p.dark {
            p.bg
        } else {
            p.bg.gamma_multiply(0.5)
        };
        let line = if hovered {
            p.text_muted
        } else {
            p.border_strong
        };
        (fill, egui::Stroke::new(1.0, line))
    };
    let painter = ui.painter();
    painter.rect(
        rect,
        theme::radius::CONTROL + 2,
        fill,
        stroke,
        egui::StrokeKind::Inside,
    );
    let left = rect.left() + 17.0;
    let (words_width, words_height) = (words.size().x, words.size().y);
    // The two lines as one block in the middle. The words move up into the space the
    // figure keeps for letters that hang below the line, which digits never do.
    let size_height = size.size().y - 5.0;
    let size_top = rect.center().y - (size_height + words_height) / 2.0;
    painter.galley(pos2(left, size_top), size, ink);
    let words_top = size_top + size_height;
    painter.galley(pos2(left, words_top), words, ink);
    if !on {
        let chevron = Rect::from_center_size(
            pos2(left + words_width + 9.0, words_top + words_height / 2.0),
            vec2(10.0, 10.0),
        );
        icons::paint(painter, chevron, Icon::Chevron, ink);
    }
    response
}
