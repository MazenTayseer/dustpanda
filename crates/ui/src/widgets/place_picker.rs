//! Buttons to choose one place from: disks, Home, a folder.

use super::button::hover_tint;
use super::icons::{self, Icon};
use super::text_line;
use crate::theme;
use egui::{
    self, Color32, CornerRadius, Rect, Response, Role, Sense, Shape, Stroke, StrokeKind, Ui, Vec2,
    WidgetInfo, pos2, vec2,
};

const HEIGHT: f32 = 60.0;
const GAP: f32 = 8.0;
/// A button isn't narrower than this: they go on more lines instead.
const MIN_WIDTH: f32 = 190.0;
const INSET: f32 = 14.0;
const ICON: f32 = 20.0;
const ICON_GAP: f32 = 12.0;
/// How strongly the other places show while one is being scanned.
const BUSY: f32 = 0.65;

/// One place, with the one figure that helps to choose it.
pub struct PlaceButton<'a> {
    pub icon: Icon,
    pub name: &'a str,
    /// Under the name ("214 GB free").
    pub detail: &'a str,
}

/// What was clicked in a `place_picker`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PlacePick {
    /// The place at this index.
    Place(usize),
    /// The last button, for a place that isn't listed.
    Another,
}

/// One button per place in `width`, `chosen` of them ringed, then `another` for any other
/// place. While `busy` nothing can be chosen, and all but the chosen one step back.
pub fn place_picker(
    ui: &mut Ui,
    places: &[PlaceButton],
    chosen: Option<usize>,
    another: Option<&PlaceButton>,
    busy: bool,
    width: f32,
) -> Option<PlacePick> {
    let mut picked = None;
    let count = places.len() + usize::from(another.is_some());
    let fit = ((width + GAP) / (MIN_WIDTH + GAP)).floor().max(1.0) as usize;
    let columns = fit.min(count).max(1);
    let lines = count.div_ceil(columns);
    let each = (width - (columns - 1) as f32 * GAP) / columns as f32;
    let height = lines as f32 * (HEIGHT + GAP) - GAP;
    let (all, _) = ui.allocate_exact_size(vec2(width, height.max(0.0)), Sense::hover());

    for (i, place) in places.iter().chain(another).enumerate() {
        let on = chosen == Some(i);
        let at = vec2((i % columns) as f32, (i / columns) as f32) * vec2(each + GAP, HEIGHT + GAP);
        let rect = Rect::from_min_size(all.min + at, vec2(each, HEIGHT));
        let mut child = ui.new_child(egui::UiBuilder::new().id_salt(i).max_rect(rect));
        if busy && !on {
            child.visuals_mut().disabled_alpha = BUSY;
            child.disable();
        }
        let dashed = i == places.len();
        let sense = if busy { Sense::hover() } else { Sense::click() };
        let response = button(&mut child, place, rect, sense, on, dashed);
        response.widget_info(|| {
            let label = format!("{}, {}", place.name, place.detail);
            if dashed {
                WidgetInfo::labeled(Role::Button, !busy, place.name)
            } else {
                WidgetInfo::selected(Role::RadioButton, !busy, on, label)
            }
        });
        if response.clicked() {
            picked = Some(if dashed {
                PlacePick::Another
            } else {
                PlacePick::Place(i)
            });
        }
    }
    picked
}

fn button(
    ui: &mut Ui,
    place: &PlaceButton,
    rect: Rect,
    sense: Sense,
    on: bool,
    dashed: bool,
) -> Response {
    let p = theme::palette_in(ui);
    let response = ui.allocate_rect(rect, sense);
    let painter = ui.painter();
    let (fill, edge) = if on {
        let line = if p.dark { p.accent } else { p.text };
        (p.bg, Stroke::new(2.0, line))
    } else if response.hovered() && ui.is_enabled() {
        let tint = hover_tint(p, response.is_pointer_button_down_on());
        (tint, Stroke::new(1.0, p.text_muted))
    } else {
        (Color32::TRANSPARENT, Stroke::new(1.0, p.border_strong))
    };
    if dashed {
        painter.rect_filled(rect, theme::radius::CONTROL, fill);
        painter.extend(dashes(rect, edge));
    } else {
        painter.rect(rect, theme::radius::CONTROL, fill, edge, StrokeKind::Inside);
    }

    let y = rect.center().y;
    let at = Rect::from_center_size(pos2(rect.left() + INSET + ICON / 2.0, y), Vec2::splat(ICON));
    icons::paint(painter, at, place.icon, p.text);
    let left = at.right() + ICON_GAP;
    let room = rect.right() - INSET - left;
    let name = theme::text::lede_strong();
    let name = text_line(painter, place.name, name, p.text, room);
    let detail = theme::text::small();
    let detail = text_line(painter, place.detail, detail, p.text_muted, room);
    let cut = name.elided;
    let top = y - (name.size().y + detail.size().y) / 2.0;
    let under = top + name.size().y;
    painter.galley(pos2(left, top), name, p.text);
    painter.galley(pos2(left, under), detail, p.text_muted);

    if sense.senses_click() {
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
        if cut {
            return response.on_hover_text(place.name);
        }
        return response;
    }
    response
}

/// A dashed line just inside `rect`, round its corners.
fn dashes(rect: Rect, line: Stroke) -> Vec<Shape> {
    let mut points = Vec::new();
    egui::epaint::tessellator::path::rounded_rectangle(
        &mut points,
        egui::epaint::RoundedRect::new(
            rect.shrink(line.width / 2.0),
            CornerRadius::from(theme::radius::CONTROL),
        ),
    );
    points.extend(points.first().copied());
    Shape::dashed_line(&points, line, 4.0, 3.0)
}
