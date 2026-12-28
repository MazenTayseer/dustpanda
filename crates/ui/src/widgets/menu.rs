//! Dropdown menus: the one that opens under a button (`dropdown`), the one that opens on a
//! right-click (`context`), and what goes in them (`Item`, `heading`, `separator`).
//!
//! ```text
//! menu::dropdown(&button, RectAlign::BOTTOM_END, 280.0, |ui| {
//!     menu::heading(ui, "Recent");
//!     if menu::Item::new(Icon::Folder, "Downloads").value("4 GB").show(ui).clicked() { … }
//! });
//! ```

use super::icons::{self, Icon};
use super::text_line;
use crate::theme;
use egui::{
    self, Color32, PopupCloseBehavior, Rect, RectAlign, Response, Role, Sense, Stroke, Ui, Vec2,
    WidgetInfo, pos2, vec2,
};

/// How wide a right-click menu is.
pub const CONTEXT_WIDTH: f32 = 232.0;
/// The space between a menu's edge and its items.
pub const PADDING: i8 = 6;
/// The space inside an item, at both ends. Headings and a menu's own text line up with it.
pub const ITEM_INSET: f32 = 10.0;

const ITEM_HEIGHT: f32 = 32.0;
const ITEM_HEIGHT_WITH_DETAIL: f32 = 44.0;
const ICON: f32 = 16.0;
const ICON_GAP: f32 = 10.0;

/// The menu of `button`, `width` wide inside: opens when it is clicked, and closes on a
/// click on an item or anywhere else.
pub fn dropdown(button: &Response, align: RectAlign, width: f32, add: impl FnOnce(&mut Ui)) {
    popup(egui::Popup::menu(button).align(align), width, add);
}

/// A dropdown that stays open while it is used (it has a field to type in): it closes on
/// a click outside it, or when an item calls `ui.close()`.
pub fn dropdown_with_input(
    button: &Response,
    align: RectAlign,
    width: f32,
    add: impl FnOnce(&mut Ui),
) {
    let menu = egui::Popup::menu(button)
        .align(align)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside);
    popup(menu, width, add);
}

/// The menu a right-click on `response` opens where the pointer is.
pub fn context(response: &Response, add: impl FnOnce(&mut Ui)) {
    popup(egui::Popup::context_menu(response), CONTEXT_WIDTH, add);
}

fn popup(popup: egui::Popup<'_>, width: f32, add: impl FnOnce(&mut Ui)) {
    let edge = edge(theme::palette(popup.ctx()));
    let frame = egui::Frame::popup(&popup.ctx().global_style())
        .inner_margin(PADDING)
        .stroke(edge);
    popup.gap(6.0).frame(frame).show(|ui| {
        ui.set_width(width);
        ui.spacing_mut().item_spacing.y = 0.0;
        add(ui);
    });
}

/// The line around a menu, so it stands off a panel of its own color.
fn edge(p: &theme::Palette) -> Stroke {
    Stroke::new(1.0, if p.dark { p.border } else { p.border_strong })
}

/// A small gray section title.
pub fn heading(ui: &mut Ui, title: &str) {
    let p = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, title));
    ui.painter().text(
        pos2(rect.left() + ITEM_INSET, rect.center().y + 1.0),
        egui::Align2::LEFT_CENTER,
        title,
        theme::medium(11.0),
        p.text_faint,
    );
}

/// A line between two groups of items.
pub fn separator(ui: &mut Ui) {
    let p = theme::palette(ui.ctx());
    let height = 2.0 * f32::from(PADDING) + 1.0;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    ui.painter().hline(
        rect.x_range().shrink(ITEM_INSET),
        rect.center().y,
        Stroke::new(1.0, p.border),
    );
}

/// An item among choices that opens a menu of its own beside this one, `width` wide
/// inside, with `value` (what is chosen there) at its right end. It holds `rows` one-line
/// items, the last level with this one, so it stays off the window's bottom edge. It opens
/// under the pointer, on a click, or with the arrow keys.
pub fn submenu(
    ui: &mut Ui,
    name: &str,
    value: &str,
    (width, rows): (f32, usize),
    add: impl FnOnce(&mut Ui),
) {
    let mut item = Item {
        mark: Mark::Blank,
        opens: true,
        ..Item::new(Icon::Check, name).value(value)
    }
    .show(ui);
    // The menu is placed by this rect; the pointer is still looked for over the item's own.
    item.interact_rect.min.y = item.rect.bottom() - rows as f32 * ITEM_HEIGHT;
    let edge = edge(theme::palette(ui.ctx()));
    let config = egui::containers::menu::MenuConfig::new().style(move |style: &mut egui::Style| {
        egui::containers::menu::menu_style(style);
        style.visuals.window_stroke = edge;
    });
    let menu = egui::containers::menu::SubMenu::new().config(config);
    menu.show(ui, &item, |ui| {
        ui.set_width(width);
        ui.spacing_mut().item_spacing.y = 0.0;
        add(ui);
    });
}

/// What marks an item, beside its name.
#[derive(Clone, Copy)]
enum Mark {
    /// Before the name.
    Icon(Icon),
    /// One choice of several: a tick at the right end when it is the chosen one.
    Choice(bool),
    /// Nothing: an item among choices that isn't one.
    Blank,
}

/// One item of a menu: an icon and a name, with what else it needs added by the methods.
#[derive(Clone, Copy)]
pub struct Item<'a> {
    mark: Mark,
    name: &'a str,
    detail: &'a str,
    value: &'a str,
    current: bool,
    enabled: bool,
    danger: bool,
    /// It opens another menu: an arrow at the right end.
    opens: bool,
}

impl<'a> Item<'a> {
    pub fn new(icon: Icon, name: &'a str) -> Self {
        Item {
            mark: Mark::Icon(icon),
            name,
            detail: "",
            value: "",
            current: false,
            enabled: true,
            danger: false,
            opens: false,
        }
    }

    /// One choice of several, ticked when it is the `chosen` one.
    pub fn choice(chosen: bool, name: &'a str) -> Self {
        Item {
            mark: Mark::Choice(chosen),
            ..Item::new(Icon::Check, name)
        }
    }

    /// A second line under the name: where it is, or what it means.
    pub fn detail(self, detail: &'a str) -> Self {
        Item { detail, ..self }
    }

    /// A figure at the right end.
    pub fn value(self, value: &'a str) -> Self {
        Item { value, ..self }
    }

    /// Marks the item that is in use now (the place being shown).
    pub fn current(self, current: bool) -> Self {
        Item { current, ..self }
    }

    pub fn enabled(self, enabled: bool) -> Self {
        Item { enabled, ..self }
    }

    /// Draws it in the danger color: only for deleting permanently.
    pub fn danger(self) -> Self {
        Item {
            danger: true,
            ..self
        }
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let p = theme::palette(ui.ctx());
        let height = if self.detail.is_empty() {
            ITEM_HEIGHT
        } else {
            ITEM_HEIGHT_WITH_DETAIL
        };
        let sense = if self.enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), sense);
        response.widget_info(|| match self.mark {
            Mark::Icon(_) | Mark::Blank => {
                WidgetInfo::labeled(Role::MenuItem, self.enabled, self.name)
            }
            Mark::Choice(on) => {
                WidgetInfo::selected(Role::MenuItemRadio, self.enabled, on, self.name)
            }
        });

        let active = self.enabled && (response.hovered() || response.has_focus());
        let fill = match (active, self.current) {
            (true, _) if self.danger => p.danger_ink.gamma_multiply(0.12),
            (true, _) => p.hover,
            (false, true) => p.selection,
            (false, false) => Color32::TRANSPARENT,
        };
        let fade = |c: Color32| {
            if self.enabled {
                c
            } else {
                c.gamma_multiply(0.45)
            }
        };
        let ink = fade(if self.danger { p.danger_ink } else { p.text });
        let icon_ink = if self.danger {
            ink
        } else if self.current || matches!(self.mark, Mark::Choice(_)) {
            fade(p.accent)
        } else if active {
            p.text
        } else {
            fade(p.text_muted)
        };

        let painter = ui.painter();
        painter.rect_filled(rect, theme::radius::CONTROL.min(6), fill);
        let first = if self.detail.is_empty() {
            rect.center().y
        } else {
            rect.top() + 15.0
        };
        let left = rect.left() + ITEM_INSET;
        let mut right = rect.right() - ITEM_INSET;
        // Among choices every name starts at the edge, level with the heading.
        let text_left = match self.mark {
            Mark::Icon(icon) => {
                let at = Rect::from_center_size(pos2(left + ICON / 2.0, first), Vec2::splat(ICON));
                icons::paint(painter, at, icon, icon_ink);
                left + ICON + ICON_GAP
            }
            Mark::Choice(on) => {
                if on {
                    // The drawing is narrower than its box: it ends where the figures do.
                    let middle = pos2(right + 3.0 - ICON / 2.0, rect.center().y);
                    let at = Rect::from_center_size(middle, Vec2::splat(ICON));
                    icons::paint(painter, at, Icon::Check, icon_ink);
                }
                right -= ICON + ICON_GAP;
                left
            }
            Mark::Blank => left,
        };
        if self.opens {
            let at = Rect::from_center_size(pos2(right - 4.0, first), Vec2::splat(10.0));
            icons::paint(painter, at, Icon::Chevron, fade(p.text_muted));
            right -= 14.0;
        }
        let mut room = right - text_left;
        if !self.value.is_empty() {
            let ink = fade(p.text_muted);
            let value = painter.layout_no_wrap(self.value.to_owned(), theme::text::caption(), ink);
            room -= value.size().x + 12.0;
            painter.galley(
                pos2(right - value.size().x, first - value.size().y / 2.0),
                value,
                ink,
            );
        }
        let name = text_line(painter, self.name, theme::text::label(), ink, room);
        painter.galley(pos2(text_left, first - name.size().y / 2.0), name, ink);
        if !self.detail.is_empty() {
            let ink = fade(p.text_faint);
            let room = right - text_left;
            let detail = text_line(painter, self.detail, theme::text::caption(), ink, room);
            painter.galley(
                pos2(text_left, rect.top() + 31.0 - detail.size().y / 2.0),
                detail,
                ink,
            );
        }
        if self.enabled {
            response.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            response
        }
    }
}
