//! Dev Sweep's mark, drawn in code so it stays sharp at any size.

use eframe::egui::epaint::CubicBezierShape;
use eframe::egui::{self, Color32, Pos2, Rect, Shape, Stroke, pos2, vec2};

/// The app's mark, like the icon: git branches drawn as the tracks of a sorting yard on
/// the slate shell, each carrying build output in bin colors, the top train striped as
/// gathered for Cleanup. It keeps the icon's colors in every theme. Sizes are on the
/// icon's own scale, where the tile runs from 100 to 924.
pub fn paint_mark(painter: &egui::Painter, rect: Rect) {
    let rgb = |v: u32| Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8);
    let s = rect.width() / 824.0;
    let p = |x: f32, y: f32| rect.min + vec2(x - 100.0, y - 100.0) * s;
    let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(p(x, y), vec2(w, h) * s);
    let (slate, light, muted) = (rgb(0x22302b), rgb(0xe8edea), rgb(0x8b9a94));

    painter.rect_filled(rect, 185.0 * s, slate);

    // The tracks: one straight on, one curving up, one curving down.
    let track = Stroke::new(18.0 * s, muted);
    painter.line_segment([p(250.0, 512.0), p(820.0, 512.0)], track);
    for end_y in [330.0, 694.0] {
        let curve: [Pos2; 4] = [
            p(250.0, 512.0),
            p(330.0, 512.0),
            p(330.0, end_y),
            p(420.0, end_y),
        ];
        painter.add(CubicBezierShape::from_points_stroke(
            curve,
            false,
            Color32::TRANSPARENT,
            track,
        ));
        painter.line_segment([p(420.0, end_y), p(820.0, end_y)], track);
    }

    // The cars, the top train striped.
    let radius = 14.0 * s;
    for x in [452.0, 620.0] {
        let car = at(x, 284.0, 150.0, 92.0);
        painter.rect_filled(car, radius, rgb(0x2668c0));
        let striped = painter.with_clip_rect(car);
        let mut sx = car.left() - car.height();
        while sx < car.right() {
            striped.add(Shape::line_segment(
                [pos2(sx, car.bottom()), pos2(sx + car.height(), car.top())],
                Stroke::new(10.0 * s, light.gamma_multiply(0.55)),
            ));
            sx += 30.0 * s;
        }
    }
    painter.rect_filled(at(452.0, 466.0, 150.0, 92.0), radius, rgb(0x2a7f46));
    painter.rect_filled(at(620.0, 466.0, 100.0, 92.0), radius, rgb(0x2a7f46));
    painter.rect_filled(at(452.0, 648.0, 120.0, 92.0), radius, rgb(0xf2c12e));

    // The commit the branches leave from.
    painter.circle_filled(p(236.0, 512.0), 52.0 * s, light);
    painter.circle_filled(p(236.0, 512.0), 22.0 * s, slate);
}
