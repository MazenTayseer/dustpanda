//! Where something is, as a path of parts.

use super::icons::{self, Icon};
use crate::theme;
use egui::{self, Color32, Sense, Ui, vec2};

/// A path as parts with small chevrons between them, the last one in bold, fitted to the
/// space left in `ui`: the first part and as many of the last as fit, with "…" between.
/// `parts` pairs each name with whether it can be clicked. Returns the index clicked.
pub fn breadcrumbs(ui: &mut Ui, parts: &[(String, bool)]) -> Option<usize> {
    let p = theme::palette_in(ui);
    let width_of = |text: &str, bold: bool| {
        let font = if bold {
            theme::bold(14.0)
        } else {
            theme::text::row()
        };
        ui.painter()
            .layout_no_wrap(text.to_string(), font, Color32::PLACEHOLDER)
            .size()
            .x
            + 20.0
    };
    let room = ui.available_width();
    let fits = |keep: usize| {
        let tail = &parts[parts.len() - keep..];
        let head = if keep < parts.len() {
            width_of(&parts[0].0, false) + 20.0
        } else {
            0.0
        };
        head + tail
            .iter()
            .enumerate()
            .map(|(i, (name, _))| width_of(name, i == tail.len() - 1))
            .sum::<f32>()
            <= room
    };
    let mut keep = parts.len().min(4);
    while keep > 1 && !fits(keep) {
        keep -= 1;
    }
    // (index into parts, or None for "…")
    let mut shown: Vec<Option<usize>> = Vec::new();
    if keep < parts.len() {
        if keep + 1 < parts.len() && fits(keep) {
            shown.push(Some(0));
        }
        shown.push(None);
    }
    shown.extend((parts.len() - keep..parts.len()).map(Some));

    let mut clicked = None;
    ui.spacing_mut().item_spacing.x = 6.0;
    for (i, part) in shown.iter().enumerate() {
        if i > 0 {
            let (r, _) = ui.allocate_exact_size(vec2(8.0, 12.0), Sense::hover());
            icons::paint(ui.painter(), r, Icon::Forward, p.text_muted);
        }
        let Some(index) = *part else {
            // None of the path is selectable: dragging it moves the window.
            let more = egui::RichText::new("…").color(p.text_muted);
            ui.add(egui::Label::new(more).selectable(false));
            continue;
        };
        let (name, clickable) = &parts[index];
        if i == shown.len() - 1 {
            ui.add(
                egui::Label::new(egui::RichText::new(name).font(theme::bold(14.0)))
                    .selectable(false)
                    .truncate(),
            );
            continue;
        }
        let label = egui::Label::new(
            egui::RichText::new(name)
                .font(theme::text::row())
                .color(p.text_muted),
        )
        .selectable(false);
        if *clickable {
            let response = ui
                .add(label.sense(Sense::click()))
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if response.hovered() {
                ui.painter().hline(
                    response.rect.x_range(),
                    response.rect.bottom() + 0.5,
                    egui::Stroke::new(1.0, p.text_muted),
                );
            }
            if response.clicked() {
                clicked = Some(index);
            }
        } else {
            ui.add(label);
        }
    }
    clicked
}

/// The parts of `path` for `breadcrumbs`, none clickable, with the startup disk's
/// root ("/") named `disk`.
pub fn path_parts(path: &std::path::Path, disk: &str) -> Vec<(String, bool)> {
    path.iter()
        .map(|part| {
            let name = part.to_string_lossy().into_owned();
            (if name == "/" { disk.to_string() } else { name }, false)
        })
        .collect()
}
