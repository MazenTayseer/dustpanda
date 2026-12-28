//! Chips: small removable tags naming something. A quiet one (what a question is about),
//! and one filled with its item's chart color (what is in Cleanup).

use super::{hover_tint, icons, icons::Icon, text_line};
use crate::theme;
use egui::{self, Color32, Rect, Role, Sense, Ui, Vec2, WidgetInfo, pos2, vec2};

/// What a chip shows after its name.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ChipDetail<'a> {
    /// A short figure (a size).
    Text(&'a str),
    /// A spinner: it is still being worked out.
    Busy,
    /// A spinner, then how far it has got ("1.2 GB").
    Working(&'a str),
    None,
}

/// How tall a chip is.
pub const CHIP_HEIGHT: f32 = 26.0;

/// A chip on a sunk ground: an icon, a name (cut to fit), its detail, and an × when
/// `remove` names what clicking it does. `about` is its tooltip, read out after its
/// name. Returns whether the × was clicked.
pub fn chip(
    ui: &mut Ui,
    icon: Icon,
    name: &str,
    detail: ChipDetail<'_>,
    about: &str,
    remove: Option<&str>,
) -> bool {
    let p = theme::palette_in(ui);
    let name_galley = text_line(
        ui.painter(),
        name,
        theme::text::small_strong(),
        p.text,
        150.0,
    );
    let detail_galley = match detail {
        ChipDetail::Text(text) | ChipDetail::Working(text) => Some(ui.painter().layout_no_wrap(
            text.to_owned(),
            theme::text::caption(),
            p.text_muted,
        )),
        _ => None,
    };
    let detail_width = match (&detail_galley, detail) {
        (Some(galley), ChipDetail::Working(_)) => 6.0 + 12.0 + 4.0 + galley.size().x,
        (Some(galley), _) => 6.0 + galley.size().x,
        (None, ChipDetail::Busy) => 6.0 + 12.0,
        _ => 0.0,
    };
    let close_width = if remove.is_some() {
        2.0 + 18.0 + 4.0
    } else {
        10.0
    };
    let width = 8.0 + 14.0 + 6.0 + name_galley.size().x + detail_width + close_width;
    let (rect, response) = ui.allocate_exact_size(vec2(width, CHIP_HEIGHT), Sense::hover());
    let spoken = match detail {
        ChipDetail::Text(text) | ChipDetail::Working(text) => {
            format!("{name}, {text}. {about}")
        }
        _ => format!("{name}. {about}"),
    };
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &spoken));
    let mut removed = false;
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect_filled(rect, theme::radius::CONTROL.min(6), p.sunk);
        let y = rect.center().y;
        let mut x = rect.left() + 8.0;
        icons::paint(
            painter,
            Rect::from_min_size(pos2(x, y - 7.0), Vec2::splat(14.0)),
            icon,
            p.text_muted,
        );
        x += 14.0 + 6.0;
        let name_width = name_galley.size().x;
        painter.galley(pos2(x, y - name_galley.size().y / 2.0), name_galley, p.text);
        x += name_width;
        match (detail_galley, detail) {
            (Some(galley), ChipDetail::Working(_)) => {
                x += 6.0;
                let spinner = Rect::from_min_size(pos2(x, y - 6.0), Vec2::splat(12.0));
                egui::Spinner::new()
                    .size(12.0)
                    .color(p.text_muted)
                    .paint_at(ui, spinner);
                x += 12.0 + 4.0;
                let w = galley.size().x;
                ui.painter()
                    .galley(pos2(x, y - galley.size().y / 2.0), galley, p.text_muted);
                x += w;
            }
            (Some(galley), _) => {
                x += 6.0;
                let w = galley.size().x;
                painter.galley(pos2(x, y - galley.size().y / 2.0), galley, p.text_muted);
                x += w;
            }
            (None, ChipDetail::Busy) => {
                x += 6.0;
                let spinner = Rect::from_min_size(pos2(x, y - 6.0), Vec2::splat(12.0));
                egui::Spinner::new()
                    .size(12.0)
                    .color(p.text_muted)
                    .paint_at(ui, spinner);
                x += 12.0;
            }
            _ => {}
        }
        if let Some(label) = remove {
            let close = Rect::from_min_size(pos2(x + 2.0, y - 9.0), Vec2::splat(18.0));
            let hit = ui
                .interact(close, response.id.with("remove"), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            hit.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
            if hit.hovered() {
                ui.painter()
                    .rect_filled(close, 3, hover_tint(p, hit.is_pointer_button_down_on()));
            }
            icons::paint(ui.painter(), close.shrink(5.0), Icon::Close, p.text_muted);
            removed = hit.on_hover_text(label).clicked();
        }
    }
    if !about.is_empty() {
        response.on_hover_text(about);
    }
    removed
}

/// What a `color_chip` says: the tooltips and accessible names of its two parts.
pub struct ChipWords<'a> {
    pub select: &'a str,
    pub remove: &'a str,
}

/// Which part of a `color_chip` was clicked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChipClick {
    Select,
    Remove,
}

/// The widest a `color_chip`'s name gets before it is cut.
const COLOR_CHIP_NAME: f32 = 170.0;

/// How wide a `color_chip` with this name and size is.
pub fn color_chip_width(ui: &Ui, name: &str, size: &str) -> f32 {
    let font = theme::text::small_strong();
    let name = text_line(
        ui.painter(),
        name,
        font,
        Color32::PLACEHOLDER,
        COLOR_CHIP_NAME,
    );
    let size =
        ui.painter()
            .layout_no_wrap(size.to_owned(), theme::text::small(), Color32::PLACEHOLDER);
    color_chip_around(name.size().x, size.size().x)
}

/// A `color_chip`'s width around a name and a size this wide.
fn color_chip_around(name: f32, size: f32) -> f32 {
    10.0 + name + 8.0 + size + 4.0 + 18.0 + 4.0
}

/// A chip filled with `fill` (its item's color in the chart): the name (cut to fit), its
/// size and an ×. `id` tells it apart from the other chips.
pub fn color_chip(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    fill: Color32,
    name: &str,
    size: &str,
    words: &ChipWords<'_>,
) -> Option<ChipClick> {
    let p = theme::palette_in(ui);
    let ink = p.ink_on(fill);
    let name = text_line(
        ui.painter(),
        name,
        theme::text::small_strong(),
        ink,
        COLOR_CHIP_NAME,
    );
    let size = ui
        .painter()
        .layout_no_wrap(size.to_owned(), theme::text::small(), ink);
    let width = color_chip_around(name.size().x, size.size().x);
    let (rect, response) = ui.allocate_exact_size(vec2(width, 30.0), Sense::click());
    let y = rect.center().y;
    let painter = ui.painter();
    painter.rect_filled(rect, theme::radius::CONTROL.min(6), fill);
    if response.hovered() {
        painter.rect_filled(
            rect,
            theme::radius::CONTROL.min(6),
            ink.gamma_multiply(0.08),
        );
    }
    let mut x = rect.left() + 10.0;
    let name_width = name.size().x;
    painter.galley(pos2(x, y - name.size().y / 2.0), name, ink);
    x += name_width + 8.0;
    let size_width = size.size().x;
    painter.galley(pos2(x, y - size.size().y / 2.0), size, ink);
    x += size_width + 4.0;

    let close = Rect::from_min_size(pos2(x, y - 9.0), Vec2::splat(18.0));
    let remove = ui.interact(close, ui.scope_id().with(("remove", id)), Sense::click());
    if remove.hovered() {
        ui.painter().rect_filled(close, 3, ink.gamma_multiply(0.16));
    }
    icons::paint(ui.painter(), close.shrink(5.0), Icon::Close, ink);
    remove.widget_info(|| WidgetInfo::labeled(Role::Button, true, words.remove));
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, words.select));
    let hand = egui::CursorIcon::PointingHand;
    let response = response.on_hover_text(words.select).on_hover_cursor(hand);
    let remove = remove.on_hover_text(words.remove).on_hover_cursor(hand);
    if remove.clicked() {
        Some(ChipClick::Remove)
    } else if response.clicked() {
        Some(ChipClick::Select)
    } else {
        None
    }
}
