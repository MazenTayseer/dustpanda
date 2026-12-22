//! Places to scan, as rows: the welcome screens of the apps list disks and folders with
//! these, under a `section_label`.

use super::icons::{self, Icon};
use super::text_line;
use crate::theme;
use egui::{self, Align2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

const PLACE_HEIGHT: f32 = 76.0;

/// One place to scan, as its row shows it.
pub struct PlaceRow {
    pub icon: Icon,
    pub name: String,
    /// What it is, under the name ("Your files, sam"). Disks show their usage there instead.
    pub kind: String,
    /// How full the disk is, with the used ("781 GB used of 995 GB") and free figures.
    pub gauge: Option<(f32, String, String)>,
    /// For folders: what the right side says instead of a gauge.
    pub note: String,
}

/// One place as a card: its icon, the name and what it is, the disk's usage bar (or a
/// note), and a Scan button. The whole card scans.
pub fn place_row(ui: &mut Ui, place: &PlaceRow, width: f32) -> egui::Response {
    let p = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(vec2(width, PLACE_HEIGHT), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Scan {}", place.name))
    });
    let hovered = response.hovered();
    let painter = ui.painter();
    painter.rect(
        rect,
        p.r_panel,
        if hovered && p.dark { p.hover } else { p.bg },
        Stroke::new(1.0, if hovered { p.border_strong } else { p.bg }),
        StrokeKind::Inside,
    );
    let inner = rect.shrink2(vec2(20.0, 0.0));

    let icon = Rect::from_min_size(
        pos2(inner.left(), rect.center().y - 10.0),
        Vec2::splat(20.0),
    );
    icons::paint(painter, icon, place.icon, p.text);

    // The Scan button: drawn, since the whole card is the click target.
    let label = painter.layout_no_wrap("Scan".into(), theme::text::button(), p.accent_fill_text);
    let button = Rect::from_min_size(
        pos2(
            inner.right() - label.size().x - 34.0,
            rect.center().y - theme::CONTROL_HEIGHT / 2.0,
        ),
        vec2(label.size().x + 34.0, theme::CONTROL_HEIGHT),
    );
    let fill = if hovered {
        p.accent_fill.gamma_multiply(0.9)
    } else {
        p.accent_fill
    };
    painter.rect_filled(button, p.r_control, fill);
    painter.galley(
        button.center() - label.size() / 2.0,
        label,
        p.accent_fill_text,
    );

    let text_left = icon.right() + 18.0;
    let right = button.left() - 16.0;
    let gauge_width = (right - text_left - 230.0).min(230.0);
    let show_gauge = place.gauge.is_some() && gauge_width >= 100.0;
    let text_right = if show_gauge {
        right - gauge_width - 24.0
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
    let under = match &place.gauge {
        Some((_, used, _)) => used.as_str(),
        None => place.kind.as_str(),
    };
    let under = text_line(
        painter,
        under,
        theme::text::small(),
        p.text_muted,
        text_right - text_left,
    );
    painter.galley(pos2(text_left, rect.center().y + 3.0), under, p.text_muted);

    match &place.gauge {
        Some((fraction, _, free)) if show_gauge => {
            let bar = Rect::from_min_size(
                pos2(right - gauge_width, rect.center().y - 11.0),
                vec2(gauge_width, 8.0),
            );
            super::paint_usage(painter, bar, *fraction, p);
            painter.text(
                pos2(right, rect.center().y + 12.0),
                Align2::RIGHT_CENTER,
                free,
                theme::text::label(),
                p.text,
            );
        }
        Some((_, _, free)) => {
            painter.text(
                pos2(right, rect.center().y),
                Align2::RIGHT_CENTER,
                free,
                theme::text::label(),
                p.text,
            );
        }
        None => {
            painter.text(
                pos2(right, rect.center().y),
                Align2::RIGHT_CENTER,
                &place.note,
                theme::text::label(),
                p.text,
            );
        }
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A heading for a group of places ("Disks", "Recent").
pub fn section_label(ui: &mut Ui, side: f32, text: &str) {
    let p = theme::palette(ui.ctx());
    ui.horizontal(|ui| {
        ui.add_space(side);
        ui.label(
            RichText::new(text)
                .font(theme::text::section())
                .color(p.text),
        );
    });
    ui.add_space(6.0);
}

/// A recent scan as a line: its name and path, a figure (how big), and when.
pub fn recent_row(
    ui: &mut Ui,
    name: &str,
    path: &str,
    value: &str,
    when: &str,
    width: f32,
) -> egui::Response {
    let p = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(vec2(width, 46.0), Sense::click());
    let painter = ui.painter();
    if response.hovered() {
        painter.rect_filled(rect, p.r_control, p.hover);
    }
    painter.hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        egui::Stroke::new(1.0, p.border),
    );
    let left = rect.left() + 18.0;
    let right = rect.right() - 18.0;
    let y = rect.center().y;
    icons::paint(
        painter,
        Rect::from_center_size(pos2(left + 9.0, y), egui::Vec2::splat(16.0)),
        Icon::Folder,
        p.text,
    );
    let name = painter.layout_no_wrap(name.to_string(), theme::text::strong(), p.text);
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
    /// Keeps the screen's parts apart from another app's in the hub ("disk").
    pub id: &'a str,
    pub title: &'a str,
    /// What the app does, under the title.
    pub blurb: &'a str,
    /// The longest line of the blurb, for reading; the rows use the full width.
    pub blurb_width: f32,
    /// The heading over the places ("Disks").
    pub places_label: &'a str,
    pub places: &'a [PlaceRow],
    /// Listed under "Recent" when there are any.
    pub recent: &'a [RecentRow],
    /// The footer's note on dropping a folder onto the window.
    pub drop_hint: &'a str,
    /// macOS: the footer's link to how protected folders can be read.
    pub protected_link: &'a str,
}

/// What was clicked on a welcome screen.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WelcomeClick {
    /// The place at this index of `Welcome::places`.
    Place(usize),
    /// The scan at this index of `Welcome::recent`.
    Recent(usize),
    /// The link to how protected folders can be read.
    ProtectedFolders,
}

/// The right side of an app's first screen: its title and what it does, the places to
/// scan, recent scans, and a footer about dropping folders and protected folders.
pub fn welcome(ui: &mut Ui, welcome: &Welcome) -> Option<WelcomeClick> {
    let p = theme::palette(ui.ctx());
    let mut clicked = None;
    egui::Panel::bottom(format!("{}-welcome-footer", welcome.id))
        .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(4, 10)))
        .show_separator_line(false)
        .show(ui, |ui| {
            let width = (ui.available_width() - 32.0).max(0.0);
            ui.horizontal(|ui| {
                ui.add_space(16.0);
                ui.set_max_width(width + 16.0);
                ui.label(RichText::new(welcome.drop_hint).color(p.text_muted));
                if crate::frame::MAC {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if super::link(ui, welcome.protected_link, 14.0).clicked() {
                            clicked = Some(WelcomeClick::ProtectedFolders);
                        }
                    });
                }
            });
        });
    egui::ScrollArea::vertical()
        .auto_shrink(false)
        .show(ui, |ui| {
            let width = (ui.available_width() - 32.0).max(0.0);
            let side = 16.0;
            let indent = |ui: &mut Ui| ui.add_space(side);
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                indent(ui);
                ui.vertical(|ui| {
                    ui.set_max_width(width);
                    ui.spacing_mut().item_spacing.y = 6.0;
                    ui.label(RichText::new(welcome.title).font(theme::text::headline()));
                    ui.set_max_width(width.min(welcome.blurb_width));
                    ui.label(
                        RichText::new(welcome.blurb)
                            .font(theme::text::lede())
                            .color(p.text_muted),
                    );
                });
            });
            ui.add_space(26.0);

            section_label(ui, side, welcome.places_label);
            for (i, place) in welcome.places.iter().enumerate() {
                ui.horizontal(|ui| {
                    indent(ui);
                    if place_row(ui, place, width).clicked() {
                        clicked = Some(WelcomeClick::Place(i));
                    }
                });
                ui.add_space(10.0);
            }

            if !welcome.recent.is_empty() {
                ui.add_space(20.0);
                section_label(ui, side, "Recent");
                for (i, scan) in welcome.recent.iter().enumerate() {
                    ui.horizontal(|ui| {
                        indent(ui);
                        if recent_row(ui, &scan.name, &scan.path, &scan.value, &scan.when, width)
                            .clicked()
                        {
                            clicked = Some(WelcomeClick::Recent(i));
                        }
                    });
                }
            }
            ui.add_space(24.0);
        });
    clicked
}
