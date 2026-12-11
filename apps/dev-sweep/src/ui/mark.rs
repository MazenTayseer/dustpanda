//! Dev Sweep's mark, drawn in code so it stays sharp at any size.

use eframe::egui::{self, Color32, Rect, Shape, Stroke, pos2, vec2};

/// The app's mark, like the icon: the app's treemap of projects in bin colors, the biggest
/// block of build junk striped as gathered for Cleanup. It keeps the icon's colors in every
/// theme. Sizes are on the icon's own scale, where the map is 600 across from 212.
pub fn paint_mark(painter: &egui::Painter, rect: Rect) {
    let rgb = |v: u32| Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8);
    let scale = rect.width() / 600.0;
    let at = |x: f32, y: f32, w: f32, h: f32| {
        Rect::from_min_size(
            rect.min + vec2(x - 212.0, y - 212.0) * scale,
            vec2(w, h) * scale,
        )
    };
    painter.rect_filled(rect, 40.0 * scale, rgb(0x17211d));
    let gathered = at(236.0, 236.0, 340.0, 552.0);
    painter.rect_filled(gathered, 16.0 * scale, rgb(0x2668c0));
    // The stripes, clipped to the block.
    let striped = painter.with_clip_rect(gathered.shrink(1.0));
    let light = rgb(0xe8edea).gamma_multiply(0.5);
    let step = 34.0 * scale;
    let mut x = gathered.left() - gathered.height();
    while x < gathered.right() {
        striped.add(Shape::line_segment(
            [
                pos2(x, gathered.bottom()),
                pos2(x + gathered.height(), gathered.top()),
            ],
            Stroke::new(12.0 * scale, light),
        ));
        x += step;
    }
    for (x, y, w, h, color) in [
        (596.0, 236.0, 192.0, 300.0, 0x2a7f46),
        (596.0, 556.0, 192.0, 130.0, 0xf2c12e),
        (596.0, 706.0, 90.0, 82.0, 0x17808a),
        (706.0, 706.0, 82.0, 82.0, 0x8a5a2b),
    ] {
        painter.rect_filled(at(x, y, w, h), 14.0 * scale, rgb(color));
    }
}
