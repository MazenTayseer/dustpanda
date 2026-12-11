//! Disk Sweep's mark, drawn in code so it stays sharp at any size.

use eframe::egui::{self, Color32, Rect, Stroke, vec2};

/// The app's mark, like the icon: the disk drawn as the app's sunburst, sorted into bin
/// colors as far as the scan has swept and slate ahead of it. It keeps the icon's colors
/// in every theme. Sizes are on the icon's own scale, where the disk's radius is 334.
pub fn paint_mark(painter: &egui::Painter, rect: Rect) {
    /// Where the sweep line is, in degrees clockwise from the top.
    const SWEEP: f32 = 250.0;
    /// (from, to, color) per ring, in the order the app colors folders, biggest first.
    const INNER: [(f32, f32, u32); 5] = [
        (0.0, 140.0, 0x2668c0),
        (140.0, 215.0, 0x2a7f46),
        (215.0, 280.0, 0xf2c12e),
        (280.0, 325.0, 0x925f2d),
        (325.0, 360.0, 0x7b5ea7),
    ];
    const OUTER: [(f32, f32, u32); 7] = [
        (0.0, 80.0, 0x2668c0),
        (80.0, 140.0, 0x2668c0),
        (140.0, 190.0, 0x2a7f46),
        (190.0, 215.0, 0x2a7f46),
        (215.0, 262.0, 0xf2c12e),
        (280.0, 310.0, 0x925f2d),
        (325.0, 345.0, 0x7b5ea7),
    ];
    let rgb = |v: u32| Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8);
    let (disk, unscanned, light) = (rgb(0x17211d), rgb(0x33443d), rgb(0xe8edea));
    let center = rect.center();
    let unit = rect.width() / 2.0 / 334.0;
    let at = |r: f32, deg: f32| {
        let a = deg.to_radians();
        center + vec2(a.sin(), -a.cos()) * r * unit
    };

    // The fills as one mesh (no seams between pieces); the gaps drawn over it after.
    let mut mesh = egui::Mesh::default();
    let mut band = |r0: f32, r1: f32, a0: f32, a1: f32, color: Color32| {
        let steps = ((a1 - a0) / 3.0).ceil().max(1.0) as u32;
        for i in 0..steps {
            let b0 = a0 + (a1 - a0) * i as f32 / steps as f32;
            let b1 = a0 + (a1 - a0) * (i + 1) as f32 / steps as f32;
            let first = mesh.vertices.len() as u32;
            for pos in [at(r0, b0), at(r1, b0), at(r1, b1), at(r0, b1)] {
                mesh.colored_vertex(pos, color);
            }
            mesh.add_triangle(first, first + 1, first + 2);
            mesh.add_triangle(first, first + 2, first + 3);
        }
    };
    let rings = [
        (104.0, 212.0, 1.0, &INNER[..]),
        (222.0, 324.0, 0.78, &OUTER[..]),
    ];
    for (r0, r1, opacity, parts) in rings {
        for &(a0, a1, color) in parts {
            if a0 < SWEEP {
                band(
                    r0,
                    r1,
                    a0,
                    a1.min(SWEEP),
                    rgb(color).gamma_multiply(opacity),
                );
            }
            if a1 > SWEEP {
                band(r0, r1, a0.max(SWEEP), a1, unscanned);
            }
        }
    }
    // A soft trail behind the sweep line, in the accent blue.
    for (i, alpha) in [0.08, 0.14, 0.24].into_iter().enumerate() {
        let a0 = SWEEP - 30.0 + 10.0 * i as f32;
        band(
            0.0,
            330.0,
            a0,
            a0 + 10.0,
            rgb(0x6f9cf0).gamma_multiply(alpha),
        );
    }
    painter.circle_filled(center, 334.0 * unit, disk);
    painter.add(egui::Shape::mesh(mesh));

    // Gaps in the disk's color: around each ring, and between pieces.
    let gap = Stroke::new(10.0 * unit, disk);
    for r in [99.0, 217.0, 329.0] {
        painter.circle_stroke(center, r * unit, gap);
    }
    for (r0, r1, _, parts) in rings {
        for &(a0, a1, _) in parts {
            for a in [a0, a1] {
                painter.line_segment([at(r0, a), at(r1, a)], gap);
            }
        }
    }
    painter.line_segment(
        [at(96.0, SWEEP), at(334.0, SWEEP)],
        Stroke::new(12.0 * unit, light),
    );
    painter.circle_filled(center, 40.0 * unit, light);
}
