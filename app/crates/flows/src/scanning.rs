//! Shown while a new scan runs: what is being scanned, the size found so far, a strip
//! of the size colors running across like a scanner's light, live counters, and Cancel.

use egui::{self, Align2, Rect, RichText, Ui, pos2, vec2};
use kit::widgets::{self, Kind};
use kit::{format, theme};
use sweep::scan::session::ScanStatus;

/// The scanning screen for `status`, filling the space it is given. Returns whether
/// Cancel was clicked.
pub fn scanning(ui: &mut Ui, status: &ScanStatus) -> bool {
    let p = theme::palette(ui.ctx());
    let area = ui.max_rect();
    let mut cancel = false;
    ui.ctx().request_repaint();

    ui.vertical_centered(|ui| {
        ui.add_space((area.height() * 0.3 - 90.0).max(24.0));
        let name = status.path.file_name().map_or_else(
            || status.path.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        );
        ui.label(
            RichText::new(format!("Scanning {name}"))
                .font(theme::medium(16.0))
                .color(p.text),
        );
        ui.add_space(4.0);
        let (value, unit) = format::split_bytes(status.bytes);
        ui.horizontal(|ui| {
            let value_width = ui
                .painter()
                .layout_no_wrap(value.clone(), theme::text::counter(), p.text)
                .size()
                .x;
            let unit_text = format!("{unit} found");
            let unit_width = ui
                .painter()
                .layout_no_wrap(unit_text.clone(), theme::bold(28.0), p.text)
                .size()
                .x;
            ui.add_space((ui.available_width() - value_width - unit_width - 14.0) / 2.0);
            ui.spacing_mut().item_spacing.x = 14.0;
            ui.label(RichText::new(value).font(theme::text::counter()));
            ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                ui.add_space(16.0);
                ui.label(RichText::new(unit_text).font(theme::bold(28.0)));
            });
        });
        ui.add_space(20.0);

        // The light: a run of squares, warm in the middle, sliding across.
        let count = 24;
        let side = 20.0;
        let gap = 3.0;
        let width = count as f32 * (side + gap) - gap;
        let (strip, _) = ui.allocate_exact_size(
            vec2(width.min(area.width() - 40.0), side + 4.0),
            egui::Sense::hover(),
        );
        let t = ui.input(|i| i.time) as f32;
        let center = ((t / 2.2).fract() * (count as f32 + 12.0)) - 6.0;
        for i in 0..count {
            let x = strip.left() + i as f32 * (side + gap);
            if x + side > strip.right() + 0.5 {
                break;
            }
            let distance = (i as f32 - center).abs();
            let step = (5.0 - distance).round().clamp(0.0, 5.0) as usize;
            let color = if distance > 5.5 { p.sunk } else { p.size[step] };
            ui.painter().rect_filled(
                Rect::from_min_size(pos2(x, strip.top() + 2.0), vec2(side, side)),
                2,
                color,
            );
        }
        ui.add_space(24.0);

        let stats = [
            (format::count(status.files), "files"),
            (format::count(status.dirs), "folders"),
            (format!("{:.1} s", status.elapsed.as_secs_f32()), "so far"),
        ];
        let (rect, _) = ui.allocate_exact_size(vec2(400.0, 48.0), egui::Sense::hover());
        for (i, (value, label)) in stats.iter().enumerate() {
            let x = rect.left() + rect.width() * (i as f32 + 0.5) / 3.0;
            ui.painter().text(
                pos2(x, rect.top() + 12.0),
                Align2::CENTER_CENTER,
                value,
                theme::bold(21.0),
                p.text,
            );
            ui.painter().text(
                pos2(x, rect.top() + 36.0),
                Align2::CENTER_CENTER,
                *label,
                theme::text::small(),
                p.text_muted,
            );
        }
        if status.errors > 0 {
            ui.add_space(16.0);
            ui.label(
                RichText::new(format!(
                    "{} could not be read so far",
                    format::plural(status.errors, "item")
                ))
                .color(p.text_muted),
            );
        }
        ui.add_space(20.0);
        ui.scope(|ui| {
            let width = 80.0;
            ui.set_max_width(width);
            if widgets::button(ui, "Cancel", Kind::Normal, true).clicked() {
                cancel = true;
            }
        });
    });
    cancel
}
