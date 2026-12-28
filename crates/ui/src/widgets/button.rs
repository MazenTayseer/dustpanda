//! Buttons: with a label, an icon or both, split, and the ones every top bar has.

use super::icons::{self, Icon};
use crate::theme::{self, Palette};
use egui::{
    self, Color32, CornerRadius, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, Vec2,
    WidgetInfo, pos2, vec2,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Outlined, for most actions.
    Normal,
    /// Solid in the main action's color (navy in Daylight, yellow in Ember).
    Primary,
    /// The same as Primary.
    Accent,
    /// Outlined, for undoing a main action (Remove from Cleanup).
    AccentOutline,
    /// Solid red: only for deleting permanently.
    Danger,
    /// Outlined in red: the second, riskier choice next to a safe one.
    DangerOutline,
}

/// A button with a text label.
pub fn button(ui: &mut Ui, text: &str, kind: Kind, enabled: bool) -> Response {
    button_sized(ui, text, kind, enabled, theme::CONTROL_HEIGHT)
}

pub fn button_sized(ui: &mut Ui, text: &str, kind: Kind, enabled: bool, height: f32) -> Response {
    button_with(ui, text, kind, enabled, height, None)
}

/// A button `width` wide, its label centered: the main action under a list.
pub fn button_wide(ui: &mut Ui, text: &str, kind: Kind, enabled: bool, width: f32) -> Response {
    button_with(ui, text, kind, enabled, theme::CONTROL_HEIGHT, Some(width))
}

/// A button at least as wide as `size`, so several can stand in one column.
pub fn button_min(ui: &mut Ui, text: &str, kind: Kind, enabled: bool, size: Vec2) -> Response {
    button_with(ui, text, kind, enabled, size.y, Some(size.x))
}

fn button_with(
    ui: &mut Ui,
    text: &str,
    kind: Kind,
    enabled: bool,
    height: f32,
    width: Option<f32>,
) -> Response {
    button_colored(ui, text, enabled, height, width, |p, hovered, pressed| {
        let (fill, stroke, ink) = colors(p, kind, hovered, pressed);
        let fade = |c: Color32| if enabled { c } else { c.gamma_multiply(0.45) };
        (fade(fill), fade(stroke), fade(ink))
    })
}

/// A main action inside a field, at least as wide as `size`: flat and muted until there is
/// something to act on, then the solid main button. `ready` is how far it is between the two.
pub(super) fn button_in_field(
    ui: &mut Ui,
    text: &str,
    enabled: bool,
    ready: f32,
    size: Vec2,
) -> Response {
    button_colored(ui, text, enabled, size.y, Some(size.x), |p, over, down| {
        let quiet = theme::mix(p.field(), p.text, 0.08);
        let (fill, _, ink) = colors(p, Kind::Primary, over, down);
        let fill = theme::mix(quiet, fill, ready);
        (fill, fill, theme::mix(p.text_muted, ink, ready))
    })
}

/// A button in the (fill, border, text) that `colors` gives for whether the pointer is on it
/// and whether it is held down.
fn button_colored(
    ui: &mut Ui,
    text: &str,
    enabled: bool,
    height: f32,
    width: Option<f32>,
    colors: impl FnOnce(&Palette, bool, bool) -> (Color32, Color32, Color32),
) -> Response {
    let p = theme::palette_in(ui);
    let galley = ui.painter().layout_no_wrap(
        text.to_string(),
        theme::text::button(),
        Color32::PLACEHOLDER,
    );
    let padding = if height >= 34.0 { 16.0 } else { 12.0 };
    let natural = galley.size().x + 2.0 * padding;
    let size = vec2(width.map_or(natural, |w| w.max(natural)), height);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, text));

    if ui.is_rect_visible(rect) {
        let hovered = response.hovered() && enabled;
        let (fill, stroke, ink) = colors(p, hovered, response.is_pointer_button_down_on());
        let radius = CornerRadius::from(theme::radius::CONTROL);
        ui.painter().rect(
            rect,
            radius,
            fill,
            Stroke::new(1.0, stroke),
            StrokeKind::Inside,
        );
        let pos = rect.center() - galley.size() / 2.0;
        ui.painter().galley(pos, galley, ink);
    }
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

/// The tint over an outlined or clear button while the pointer is on it (or it is held
/// down): the text color, faint, so it shows on panels, the top bar and the Cleanup bar.
pub fn hover_tint(p: &Palette, pressed: bool) -> Color32 {
    p.text.gamma_multiply(if pressed { 0.16 } else { 0.10 })
}

/// An outlined button's edge, darker under the pointer.
fn hover_edge(p: &Palette, edge: Color32, hovered: bool) -> Color32 {
    if hovered {
        theme::mix(edge, p.text, 0.45)
    } else {
        edge
    }
}

/// (fill, border, text) for a button kind.
pub(super) fn colors(
    p: &Palette,
    kind: Kind,
    hovered: bool,
    pressed: bool,
) -> (Color32, Color32, Color32) {
    // Solid buttons shift toward their own text color: navy lightens, yellow darkens.
    let solid = |fill: Color32, ink: Color32| {
        let fill = if pressed {
            theme::mix(fill, ink, 0.24)
        } else if hovered {
            theme::mix(fill, ink, 0.14)
        } else {
            fill
        };
        (fill, fill, ink)
    };
    // Outlined ones take the tint over their own fill.
    let outlined = |rest: Color32, edge: Color32, ink: Color32| {
        let fill = if hovered {
            hover_tint(p, pressed)
        } else {
            rest
        };
        (fill, hover_edge(p, edge, hovered), ink)
    };
    match kind {
        Kind::Normal => {
            let rest = if p.dark { Color32::TRANSPARENT } else { p.bg };
            let (fill, edge, ink) = outlined(rest, p.border_strong, p.text);
            // On the light panel fill the tint would read lighter than the button at rest.
            let fill = if hovered && !p.dark {
                theme::mix(p.bg, p.text, if pressed { 0.16 } else { 0.10 })
            } else {
                fill
            };
            (fill, edge, ink)
        }
        Kind::Primary | Kind::Accent => solid(p.accent_fill, p.accent_fill_text),
        Kind::AccentOutline => outlined(Color32::TRANSPARENT, p.border_strong, p.text),
        Kind::Danger => solid(p.danger, p.danger_text),
        Kind::DangerOutline => {
            let fill = if hovered {
                p.danger_ink
                    .gamma_multiply(if pressed { 0.16 } else { 0.10 })
            } else {
                Color32::TRANSPARENT
            };
            (fill, p.danger_ink, p.danger_ink)
        }
    }
}

/// The main button of a screen with an arrow joined to its right that opens a menu of
/// related choices. Returns the responses of the button and of the arrow.
pub fn split_button(
    ui: &mut Ui,
    text: &str,
    arrow_label: &str,
    enabled: bool,
) -> (Response, Response) {
    let p = theme::palette_in(ui);
    let galley = ui.painter().layout_no_wrap(
        text.to_string(),
        theme::text::button(),
        Color32::PLACEHOLDER,
    );
    let arrow_width = 30.0;
    let main_width = galley.size().x + 32.0;
    let (rect, _) = ui.allocate_exact_size(
        vec2(main_width + arrow_width, theme::CONTROL_HEIGHT),
        Sense::hover(),
    );
    let (main_rect, arrow_rect) = rect.split_left_right_at_x(rect.left() + main_width);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let main = ui.interact(main_rect, ui.scope_id().with((text, "main")), sense);
    let arrow = ui.interact(arrow_rect, ui.scope_id().with((text, "arrow")), sense);
    main.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, text));
    arrow.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, arrow_label));

    let fade = |c: Color32| if enabled { c } else { c.gamma_multiply(0.45) };
    // Drawn like a Normal button: one outline around both parts, a line between them.
    let (_, stroke, ink) = colors(p, Kind::Normal, false, false);
    let base = if p.dark { Color32::TRANSPARENT } else { p.bg };
    ui.painter().rect(
        rect,
        theme::radius::CONTROL,
        fade(base),
        Stroke::new(1.0, fade(stroke)),
        StrokeKind::Inside,
    );
    for (part, radius) in [
        (
            &main,
            CornerRadius {
                nw: theme::radius::CONTROL,
                sw: theme::radius::CONTROL,
                ne: 0,
                se: 0,
            },
        ),
        (
            &arrow,
            CornerRadius {
                nw: 0,
                sw: 0,
                ne: theme::radius::CONTROL,
                se: theme::radius::CONTROL,
            },
        ),
    ] {
        if part.hovered() && enabled {
            let tint = hover_tint(p, part.is_pointer_button_down_on());
            ui.painter()
                .rect_filled(part.rect.shrink(1.0), radius, tint);
        }
    }
    let ink = fade(ink);
    ui.painter()
        .galley(main_rect.center() - galley.size() / 2.0, galley, ink);
    icons::paint(
        ui.painter(),
        Rect::from_center_size(arrow_rect.center() + vec2(-1.0, 0.5), Vec2::splat(12.0)),
        Icon::ChevronOpen,
        ink,
    );
    ui.painter().vline(
        arrow_rect.left(),
        arrow_rect.y_range().shrink(7.0),
        Stroke::new(1.0, fade(stroke)),
    );

    let finish = |r: Response, tip: &str| {
        let r = if tip.is_empty() {
            r
        } else {
            r.on_hover_text(tip)
        };
        if enabled {
            r.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            r
        }
    };
    (finish(main, ""), finish(arrow, arrow_label))
}

/// A square button showing only an icon. `label` is its tooltip and accessible name.
pub fn icon_button(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    outlined: bool,
    enabled: bool,
) -> Response {
    icon_button_with(ui, icon, label, outlined, enabled, theme::CONTROL_HEIGHT)
}

/// A clear icon button `size` wide, for the headers of panes and inside fields.
pub fn icon_button_sized(ui: &mut Ui, icon: Icon, label: &str, size: f32) -> Response {
    icon_button_with(ui, icon, label, false, true, size)
}

fn icon_button_with(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    outlined: bool,
    enabled: bool,
    size: f32,
) -> Response {
    let p = theme::palette_in(ui);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), sense);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, label));
    let hovered = response.hovered() && enabled;
    if ui.is_rect_visible(rect) {
        let border = if outlined {
            hover_edge(p, p.border_strong, hovered)
        } else {
            Color32::TRANSPARENT
        };
        let fill = if hovered {
            hover_tint(p, response.is_pointer_button_down_on())
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect(
            rect,
            theme::radius::CONTROL,
            fill,
            Stroke::new(1.0, border),
            StrokeKind::Inside,
        );
        let color = match (enabled, hovered) {
            (false, _) => p.text_muted.gamma_multiply(0.45),
            (true, true) => p.text,
            (true, false) => p.text,
        };
        icons::paint(
            ui.painter(),
            Rect::from_center_size(
                rect.center(),
                Vec2::splat(if size < 28.0 { 12.0 } else { 16.0 }),
            ),
            icon,
            color,
        );
    }
    let response = response.on_hover_text(label);
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

/// A button with an icon before its label that stays filled while what it opens is open
/// (the AI Helper button): drawn like a Normal button when off, a Primary one when on.
pub fn toggle_button(ui: &mut Ui, icon: Icon, label: &str, on: bool) -> Response {
    let p = theme::palette_in(ui);
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        theme::text::button(),
        Color32::PLACEHOLDER,
    );
    let size = vec2(
        14.0 + 16.0 + 7.0 + galley.size().x + 14.0,
        theme::CONTROL_HEIGHT,
    );
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, on, label));
    if ui.is_rect_visible(rect) {
        let kind = if on { Kind::Primary } else { Kind::Normal };
        let (fill, border, ink) = colors(
            p,
            kind,
            response.hovered(),
            response.is_pointer_button_down_on(),
        );
        ui.painter().rect(
            rect,
            theme::radius::CONTROL,
            fill,
            Stroke::new(1.0, border),
            StrokeKind::Inside,
        );
        let icon_rect =
            Rect::from_min_size(rect.left_center() + vec2(14.0, -8.0), Vec2::splat(16.0));
        icons::paint(ui.painter(), icon_rect, icon, ink);
        ui.painter().galley(
            icon_rect.right_top() + vec2(7.0, 8.0 - galley.size().y / 2.0),
            galley,
            ink,
        );
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A square button `size` wide, filled in the main action's color, showing only an icon
/// (Send). Dimmed on a sunk square while it can't be used. `label` is its accessible name.
pub fn primary_icon_button(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    enabled: bool,
    size: f32,
) -> Response {
    let p = theme::palette_in(ui);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), sense);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, label));
    if ui.is_rect_visible(rect) {
        let (fill, ink) = if enabled {
            let pressed = response.is_pointer_button_down_on();
            let (fill, _, ink) = colors(p, Kind::Primary, response.hovered(), pressed);
            (fill, ink)
        } else {
            (p.sunk, p.text_faint)
        };
        ui.painter().rect_filled(rect, theme::radius::CONTROL, fill);
        let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(size * 0.4375));
        icons::paint(ui.painter(), icon_rect, icon, ink);
    }
    let response = response.on_hover_text(label);
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

/// The gear at the right end of a top bar. ⌘, opens the same settings.
pub fn settings_button(ui: &mut Ui) -> Response {
    icon_button(ui, Icon::Settings, "Settings (⌘,)", false, true)
}

/// Which way a top bar's history buttons were clicked.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Nav {
    Back,
    Forward,
}

/// Back and Forward at the start of a top bar, then the space before what follows.
/// Returns the one clicked.
pub fn nav_buttons(ui: &mut Ui, can_back: bool, can_forward: bool) -> Option<Nav> {
    let mut clicked = None;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        if icon_button(ui, Icon::Back, "Back", false, can_back).clicked() {
            clicked = Some(Nav::Back);
        }
        if icon_button(ui, Icon::Forward, "Forward", false, can_forward).clicked() {
            clicked = Some(Nav::Forward);
        }
    });
    ui.add_space(12.0);
    clicked
}

/// An outlined button with an icon before its label, smaller than the others: a second
/// action in a header or inside a box ("New Chat", "Add a file or folder"). `height` is
/// 28 or 32. It stays tinted while the menu it opens shows.
pub fn small_icon_button(ui: &mut Ui, icon: Icon, label: &str, height: f32) -> Response {
    let p = theme::palette_in(ui);
    let (before, after) = if height < 32.0 {
        (8.0, 10.0)
    } else {
        (10.0, 12.0)
    };
    const ICON: f32 = 15.0;
    const GAP: f32 = 7.0;
    let galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        theme::text::small_strong(),
        Color32::PLACEHOLDER,
    );
    let size = vec2(before + ICON + GAP + galley.size().x + after, height);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    if ui.is_rect_visible(rect) {
        let (fill, edge, ink) = colors(
            p,
            Kind::Normal,
            response.hovered() || menu_shows(&response),
            response.is_pointer_button_down_on(),
        );
        ui.painter().rect(
            rect,
            theme::radius::CONTROL,
            fill,
            Stroke::new(1.0, edge),
            StrokeKind::Inside,
        );
        let y = rect.center().y;
        let at = Rect::from_center_size(
            pos2(rect.left() + before + ICON / 2.0, y),
            Vec2::splat(ICON),
        );
        icons::paint(ui.painter(), at, icon, ink);
        ui.painter().galley(
            pos2(at.right() + GAP, y - galley.size().y / 2.0),
            galley,
            ink,
        );
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Whether the menu under this button (`menu::dropdown`) is open.
fn menu_shows(button: &Response) -> bool {
    egui::Popup::is_id_open(&button.ctx, egui::Popup::default_response_id(button))
}

/// The widest a menu button's text gets before it is cut.
const MENU_BUTTON_TEXT: f32 = 84.0;
/// The space inside a menu button, at both ends: move it this much past an edge for its
/// text to line up with it.
pub const MENU_BUTTON_INSET: f32 = 8.0;

/// A clear button that opens a menu, 28px tall: what is chosen now ("Opus"), a muted
/// `detail` after it ("Medium"), and an arrow down. `label` is its accessible name and
/// tooltip ("Model: Opus 5.5, effort: Medium"). Pass its response to `menu::dropdown`.
pub fn menu_button(ui: &mut Ui, chosen: &str, detail: &str, label: &str) -> Response {
    menu_button_up_to(ui, chosen, detail, label, MENU_BUTTON_TEXT)
}

/// A `menu_button` with room for longer words: each part is cut at `longest`.
pub fn menu_button_up_to(
    ui: &mut Ui,
    chosen: &str,
    detail: &str,
    label: &str,
    longest: f32,
) -> Response {
    let p = theme::palette_in(ui);
    const GAP: f32 = 5.0;
    const ARROW: f32 = 10.0;
    let text = |text: &str, ink| {
        let font = theme::text::label();
        super::text_line(ui.painter(), text, font, ink, longest)
    };
    let (chosen, detail) = (text(chosen, p.text), text(detail, p.text_muted));
    let width = chosen.size().x + GAP + detail.size().x + GAP + ARROW + 2.0 * MENU_BUTTON_INSET;
    let (rect, response) = ui.allocate_exact_size(vec2(width, 28.0), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    if ui.is_rect_visible(rect) {
        if response.hovered() || response.has_focus() || menu_shows(&response) {
            let tint = hover_tint(p, response.is_pointer_button_down_on());
            ui.painter()
                .rect_filled(rect, theme::radius::CONTROL.min(6), tint);
        }
        let y = rect.center().y;
        let mut x = rect.left() + MENU_BUTTON_INSET;
        for (part, ink) in [(chosen, p.text), (detail, p.text_muted)] {
            let size = part.size();
            ui.painter().galley(pos2(x, y - size.y / 2.0), part, ink);
            x += size.x + GAP;
        }
        let arrow = Rect::from_center_size(pos2(x + ARROW / 2.0, y + 0.5), Vec2::splat(ARROW));
        icons::paint(ui.painter(), arrow, Icon::ChevronOpen, p.text_muted);
    }
    response
        .on_hover_text(label)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}
