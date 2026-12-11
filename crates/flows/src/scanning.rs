//! Shown while a new scan runs: the size found so far and live counters.

use egui::{self, Align2, Rect, RichText, Ui, pos2, vec2};
use kit::{format, theme};
use sweep::scan::session::ScanStatus;

/// The scanning screen for `status`: fills the space it is given.
pub fn scanning(ui: &mut Ui, status: &ScanStatus) {
    let p = theme::palette(ui.ctx());
    let area = ui.max_rect();

    // A thin bar sliding across the top while the scan runs.
    let t = ui.input(|i| i.time) as f32;
    let track = Rect::from_min_size(area.min, vec2(area.width(), 2.0));
    ui.painter().rect_filled(track, 0, p.track);
    let phase = (t / 1.4).fract();
    let ease = phase * phase * (3.0 - 2.0 * phase);
    let width = area.width() * 0.3;
    let x = area.left() - width + ease * (area.width() + width);
    let slider = Rect::from_min_max(
        pos2(x.max(area.left()), area.top()),
        pos2((x + width).min(area.right()), area.top() + 2.0),
    );
    ui.painter().rect_filled(slider, 0, p.accent);
    ui.ctx().request_repaint();

    ui.vertical_centered(|ui| {
        ui.add_space((area.height() * 0.32 - 60.0).max(24.0));
        let (value, unit) = format::split_bytes(status.bytes);
        ui.horizontal(|ui| {
            let value_width = ui
                .painter()
                .layout_no_wrap(value.clone(), theme::medium(88.0), p.text)
                .size()
                .x;
            let unit_width = ui
                .painter()
                .layout_no_wrap(unit.into(), theme::medium(32.0), p.text)
                .size()
                .x;
            ui.add_space((ui.available_width() - value_width - unit_width - 8.0) / 2.0);
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.label(RichText::new(value).font(theme::medium(88.0)));
            ui.label(
                RichText::new(unit)
                    .font(theme::medium(32.0))
                    .color(p.text_muted),
            );
        });
        ui.label(RichText::new("found so far").color(p.text_muted));
        ui.add_space(32.0);

        let stats = [
            (format::count(status.files), "files"),
            (format::count(status.dirs), "folders"),
            (format!("{:.1} s", status.elapsed.as_secs_f32()), "elapsed"),
        ];
        let (rect, _) = ui.allocate_exact_size(vec2(440.0, 48.0), egui::Sense::hover());
        for (i, (value, label)) in stats.iter().enumerate() {
            let x = rect.left() + rect.width() * (i as f32 + 0.5) / 3.0;
            ui.painter().text(
                pos2(x, rect.top() + 12.0),
                Align2::CENTER_CENTER,
                value,
                theme::medium(20.0),
                p.text,
            );
            ui.painter().text(
                pos2(x, rect.top() + 36.0),
                Align2::CENTER_CENTER,
                *label,
                theme::regular(12.0),
                p.text_muted,
            );
        }
        if status.errors > 0 {
            ui.add_space(20.0);
            ui.label(
                RichText::new(format!(
                    "{} could not be read so far",
                    format::plural(status.errors, "item")
                ))
                .color(p.text_muted),
            );
        }
    });
}
