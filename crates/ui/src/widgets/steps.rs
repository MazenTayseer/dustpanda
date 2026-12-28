//! What something did on the way to its answer, folded into one line.

use super::icons::{self, Icon};
use crate::theme;
use egui::{self, Frame, Margin, Rect, Role, Sense, Ui, Vec2, WidgetInfo, pos2, vec2};

/// The side of the icons, and the space after them.
const ICON: f32 = 13.0;
const GAP: f32 = 7.0;
const ARROW: f32 = 10.0;

/// The steps taken on the way to an answer: one muted line saying `summary`, with an
/// arrow that opens a sunk box listing them all. A single step is only its line. The
/// line has a spinner while `working`. Returns whether it was clicked to open or close.
pub fn steps(ui: &mut Ui, summary: &str, steps: &[&str], working: bool, open: bool) -> bool {
    let p = theme::palette_in(ui);
    let opens = steps.len() > 1;
    let ends = if opens { GAP + ARROW } else { 0.0 };
    let room = ui.available_width() - ICON - GAP - ends;
    let text = super::text_line(
        ui.painter(),
        summary,
        theme::text::small(),
        egui::Color32::PLACEHOLDER,
        room,
    );
    let size = vec2(ICON + GAP + text.size().x + ends, 22.0);
    let sense = if opens {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    response.widget_info(|| {
        if opens {
            WidgetInfo::selected(Role::Button, true, open, summary)
        } else {
            WidgetInfo::labeled(Role::Label, true, summary)
        }
    });
    let ink = if opens && (response.hovered() || response.has_focus()) {
        p.text
    } else {
        p.text_muted
    };
    let y = rect.center().y;
    let icon = Rect::from_center_size(pos2(rect.left() + ICON / 2.0, y), Vec2::splat(ICON));
    if working {
        egui::Spinner::new().color(ink).paint_at(ui, icon);
    } else {
        icons::paint(ui.painter(), icon, Icon::Search, ink);
    }
    let at = pos2(icon.right() + GAP, y - text.size().y / 2.0);
    ui.painter().galley(at, text, ink);
    if !opens {
        return false;
    }
    let arrow = Rect::from_center_size(
        pos2(rect.right() - ARROW / 2.0, y + 0.5),
        Vec2::splat(ARROW),
    );
    let way = if open {
        Icon::ChevronOpen
    } else {
        Icon::Chevron
    };
    icons::paint(ui.painter(), arrow, way, ink);

    if open {
        Frame::new()
            .fill(p.sunk)
            .corner_radius(theme::radius::CONTROL)
            .inner_margin(Margin::symmetric(12, 10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing = vec2(GAP, 8.0);
                // Lines as tall as their text.
                ui.spacing_mut().interact_size.y = 0.0;
                for step in steps {
                    ui.horizontal_top(|ui| {
                        let (icon, _) = ui.allocate_exact_size(vec2(ICON, 16.0), Sense::hover());
                        icons::paint(
                            ui.painter(),
                            Rect::from_center_size(icon.center(), Vec2::splat(ICON)),
                            Icon::Check,
                            p.text_faint,
                        );
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(*step)
                                    .font(theme::text::small())
                                    .color(p.text_muted),
                            )
                            .wrap(),
                        );
                    });
                }
            });
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}
