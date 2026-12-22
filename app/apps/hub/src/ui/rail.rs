//! The column of sections on the hub's left: an icon and a name that says what each does,
//! and at the foot how much space the startup disk has left.

use super::Section;
use eframe::egui::{self, Align2, RichText, Sense, Ui, vec2};
use kit::widgets::icons;
use kit::{format, theme};

/// The rail's width; each section is a square-ish tile this wide.
pub const WIDTH: f32 = 80.0;
const TILE_HEIGHT: f32 = 62.0;

/// The startup disk's size and free space, in bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Space {
    pub total: u64,
    pub free: u64,
}

/// Draws the rail; returns the section clicked, if one was.
pub fn rail(ui: &mut Ui, current: Section, space: Option<Space>) -> Option<Section> {
    let p = theme::palette(ui.ctx());
    let mut picked = None;
    ui.spacing_mut().item_spacing.y = 4.0;
    for section in Section::ALL {
        let on = section == current;
        let (rect, response) = ui.allocate_exact_size(vec2(WIDTH, TILE_HEIGHT), Sense::click());
        let response = response.on_hover_text(section.blurb());
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Button, true, on, section.label())
        });
        let painter = ui.painter();
        if on {
            painter.rect_filled(rect, p.r_control, p.selection);
        } else if response.hovered() {
            painter.rect_filled(rect, p.r_control, p.hover);
        }
        let ink = if on { p.text } else { p.text_muted };
        let icon = egui::Rect::from_center_size(rect.center() - vec2(0.0, 10.0), vec2(20.0, 20.0));
        icons::paint(painter, icon, section.icon(), ink);
        let font = if on {
            theme::bold(11.0)
        } else {
            theme::medium(11.0)
        };
        painter.text(
            rect.center() + vec2(0.0, 13.0),
            Align2::CENTER_CENTER,
            section.label(),
            font,
            ink,
        );
        if response.clicked() {
            picked = Some(section);
        }
    }
    if let Some(space) = space {
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
            ui.set_width(WIDTH);
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(
                RichText::new("free")
                    .font(theme::regular(11.0))
                    .color(p.text_muted),
            );
            ui.label(RichText::new(format::bytes(space.free)).font(theme::bold(11.0)));
            ui.add_space(3.0);
            let (bar, _) = ui.allocate_exact_size(vec2(44.0, 6.0), Sense::hover());
            let used = 1.0 - space.free as f32 / space.total.max(1) as f32;
            kit::widgets::paint_usage(ui.painter(), bar, used, p);
        });
    }
    picked
}
