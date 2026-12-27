//! The welcome screen of the apps that scan: places to scan as cards, any other folder,
//! and recent scans.

use super::button::{Kind, colors};
use super::icons::{self, Icon};
use super::text_line;
use crate::frame::Surface;
use crate::theme;
use egui::{self, Align2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

const PLACE_HEIGHT: f32 = 76.0;
/// One line of the recent scans.
const RECENT_HEIGHT: f32 = 46.0;
/// How far the recent scans are set in on `welcome`, whose cards are too.
const ROW_INSET: f32 = 18.0;
/// The welcome screen's column: centered, and no wider than this however wide the window.
const COLUMN_WIDTH: f32 = 800.0;
/// The longest line of the text under the title, for reading.
pub const BLURB_WIDTH: f32 = 640.0;
/// Between the column and the edges of a narrow window.
const COLUMN_INSET: f32 = 16.0;

/// One place to scan, as its row shows it.
pub struct PlaceRow {
    pub icon: Icon,
    pub name: String,
    /// What it is, under the name ("Your files, sam").
    pub kind: String,
    /// What the right side says ("Not scanned yet").
    pub note: String,
}

/// One place as a card: its icon, the name and what it is, a note, and a Scan button. The whole card scans.
fn place_row(ui: &mut Ui, place: &PlaceRow, surface: Surface, width: f32) -> egui::Response {
    let label = format!("Scan {}", place.name);
    card(ui, place, surface, "Scan", Kind::Primary, &label, width)
}

/// The card after the places, for any other folder: its button is outlined, so the
/// places' Scan buttons lead.
fn another_folder_row(ui: &mut Ui, surface: Surface, width: f32) -> egui::Response {
    let place = PlaceRow {
        icon: Icon::Folder,
        name: "Another folder".into(),
        kind: "Choose one, or drop it onto this window".into(),
        note: String::new(),
    };
    card(
        ui,
        &place,
        surface,
        "Choose…",
        Kind::Normal,
        "Choose a Folder…",
        width,
    )
}

/// A card that is one click target, with a button of `kind` drawn at its right saying
/// `action`. `label` is what it is called to a screen reader. In the hub's card, which
/// has the same fill, a line shows its edges.
fn card(
    ui: &mut Ui,
    place: &PlaceRow,
    surface: Surface,
    action: &str,
    kind: Kind,
    label: &str,
    width: f32,
) -> egui::Response {
    let p = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(vec2(width, PLACE_HEIGHT), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    let hovered = response.hovered();
    let edge = match surface {
        _ if hovered => p.border_strong,
        Surface::Card => p.border,
        Surface::Panels => p.bg,
    };
    let painter = ui.painter();
    painter.rect(
        rect,
        p.r_panel,
        if hovered && p.dark { p.hover } else { p.bg },
        Stroke::new(1.0, edge),
        StrokeKind::Inside,
    );
    let inner = rect.shrink2(vec2(20.0, 0.0));

    let icon = Rect::from_min_size(
        pos2(inner.left(), rect.center().y - 10.0),
        Vec2::splat(20.0),
    );
    icons::paint(painter, icon, place.icon, p.text);

    // The button: drawn, since the whole card is the click target.
    let (fill, edge, ink) = colors(p, kind, hovered, response.is_pointer_button_down_on());
    let label = painter.layout_no_wrap(action.into(), theme::text::button(), ink);
    let button = Rect::from_min_size(
        pos2(
            inner.right() - label.size().x - 34.0,
            rect.center().y - theme::CONTROL_HEIGHT / 2.0,
        ),
        vec2(label.size().x + 34.0, theme::CONTROL_HEIGHT),
    );
    painter.rect(
        button,
        p.r_control,
        fill,
        Stroke::new(1.0, edge),
        StrokeKind::Inside,
    );
    painter.galley(button.center() - label.size() / 2.0, label, ink);

    let text_left = icon.right() + 18.0;
    let right = button.left() - 16.0;
    let text_right = if place.note.is_empty() {
        right
    } else {
        right - 160.0
    };
    let name = text_line(
        painter,
        &place.name,
        theme::semibold(16.0),
        p.text,
        text_right - text_left,
    );
    painter.galley(pos2(text_left, rect.center().y - 20.0), name, p.text);
    let under = text_line(
        painter,
        &place.kind,
        theme::text::small(),
        p.text_muted,
        text_right - text_left,
    );
    painter.galley(pos2(text_left, rect.center().y + 3.0), under, p.text_muted);

    painter.text(
        pos2(right, rect.center().y),
        Align2::RIGHT_CENTER,
        &place.note,
        theme::text::label(),
        p.text,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A heading for a group of places ("Places to scan", "Recent").
fn section_label(ui: &mut Ui, text: &str) {
    let p = theme::palette(ui.ctx());
    ui.label(
        RichText::new(text)
            .font(theme::text::section())
            .color(p.text),
    );
    ui.add_space(6.0);
}

/// The recent scans, a line each, their icons and dates `inset` from the sides. Returns the
/// one clicked.
pub fn recent_rows(ui: &mut Ui, recent: &[RecentRow], inset: f32, width: f32) -> Option<usize> {
    let mut clicked = None;
    for (i, scan) in recent.iter().enumerate() {
        if recent_row(ui, scan, inset, width).clicked() {
            clicked = Some(i);
        }
    }
    clicked
}

/// A recent scan as a line: its name and path, a figure (how big), and when.
fn recent_row(ui: &mut Ui, scan: &RecentRow, inset: f32, width: f32) -> egui::Response {
    let RecentRow {
        name,
        path,
        value,
        when,
    } = scan;
    let p = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(vec2(width, RECENT_HEIGHT), Sense::click());
    let label = format!("Scan {path} again, {value}, {when}");
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
    let painter = ui.painter();
    if response.hovered() {
        // With as much room around the words as in a row that is set in.
        let out = (theme::space::ROW_PADDING - inset).max(0.0);
        painter.rect_filled(rect.expand2(vec2(out, 0.0)), p.r_control, p.hover);
    }
    painter.hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        egui::Stroke::new(1.0, p.border),
    );
    let left = rect.left() + inset;
    let right = rect.right() - inset;
    let y = rect.center().y;
    icons::paint(
        painter,
        Rect::from_center_size(pos2(left + 9.0, y), egui::Vec2::splat(16.0)),
        Icon::Folder,
        p.text,
    );
    let room = ((width - 300.0) * 0.7).max(40.0);
    let name = text_line(painter, name, theme::text::strong(), p.text, room);
    let name_width = name.size().x;
    painter.galley(pos2(left + 30.0, y - name.size().y / 2.0), name, p.text);
    let path = text_line(
        painter,
        path,
        theme::text::small(),
        p.text_muted,
        (width - name_width - 300.0).max(40.0),
    );
    painter.galley(
        pos2(left + 30.0 + name_width + 12.0, y - path.size().y / 2.0),
        path,
        p.text_muted,
    );
    painter.text(
        pos2(right, y),
        Align2::RIGHT_CENTER,
        when,
        theme::text::small(),
        p.text_muted,
    );
    painter.text(
        pos2(right - 112.0, y),
        Align2::RIGHT_CENTER,
        value,
        theme::text::strong(),
        p.text,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A recent scan, as `welcome` lists it.
pub struct RecentRow {
    pub name: String,
    pub path: String,
    /// The figure on the right: how big it was, or what there was to clear.
    pub value: String,
    /// When it was scanned ("3 days ago").
    pub when: String,
}

/// What an app's welcome screen says and offers.
pub struct Welcome<'a> {
    pub title: &'a str,
    /// What the app does, under the title.
    pub blurb: &'a str,
    /// The heading over the places ("Places to scan").
    pub places_label: &'a str,
    pub places: &'a [PlaceRow],
    /// Listed under "Recent" when there are any.
    pub recent: &'a [RecentRow],
}

/// What was clicked on a welcome screen.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WelcomeClick {
    /// The place at this index of `Welcome::places`.
    Place(usize),
    /// The card for any other folder.
    AnotherFolder,
    /// The scan at this index of `Welcome::recent`.
    Recent(usize),
}

/// An app's first screen, in one centered column: its title and what it does, the places
/// to scan and any other folder, and recent scans.
pub fn welcome(ui: &mut Ui, surface: Surface, welcome: &Welcome) -> Option<WelcomeClick> {
    let mut clicked = None;
    egui::ScrollArea::vertical()
        .auto_shrink(false)
        .show(ui, |ui| {
            // Lower in a tall window, so the column doesn't hang from the top bar.
            ui.add_space((ui.available_height() * 0.08).clamp(10.0, 72.0));
            column(ui, |ui, width| {
                let p = theme::palette(ui.ctx());
                ui.scope(|ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    ui.label(RichText::new(welcome.title).font(theme::text::headline()));
                    ui.set_max_width(width.min(BLURB_WIDTH));
                    ui.label(
                        RichText::new(welcome.blurb)
                            .font(theme::text::lede())
                            .color(p.text_muted),
                    );
                });
                ui.add_space(26.0);

                section_label(ui, welcome.places_label);
                for (i, place) in welcome.places.iter().enumerate() {
                    if place_row(ui, place, surface, width).clicked() {
                        clicked = Some(WelcomeClick::Place(i));
                    }
                    ui.add_space(10.0);
                }
                if another_folder_row(ui, surface, width).clicked() {
                    clicked = Some(WelcomeClick::AnotherFolder);
                }

                if !welcome.recent.is_empty() {
                    ui.add_space(30.0);
                    section_label(ui, "Recent");
                    if let Some(i) = recent_rows(ui, welcome.recent, ROW_INSET, width) {
                        clicked = Some(WelcomeClick::Recent(i));
                    }
                }
            });
            ui.add_space(24.0);
        });
    clicked
}

/// Lays `add` out in the welcome screen's column, and tells it how wide that is.
pub fn column(ui: &mut Ui, add: impl FnOnce(&mut Ui, f32)) {
    let room = ui.available_width();
    let width = (room - 2.0 * COLUMN_INSET).clamp(0.0, COLUMN_WIDTH);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(((room - width) / 2.0).round());
        ui.vertical(|ui| {
            ui.set_width(width);
            add(ui, width);
        });
    });
}
