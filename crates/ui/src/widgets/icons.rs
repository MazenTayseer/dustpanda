//! Small line icons, drawn in a 16 x 16 grid and scaled to the given square.

use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, pos2};
use std::f32::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Back,
    Forward,
    Up,
    Rescan,
    Disk,
    Home,
    Folder,
    Trash,
    Settings,
    Close,
    Chevron,
    ChevronOpen,
    Link,
    /// A sort arrow pointing up (ascending).
    SortUp,
    /// A sort arrow pointing down (descending).
    SortDown,
    /// A tick, for checkboxes and the Cleanup badge.
    Check,
    /// A short dash, for a checkbox that is partly ticked.
    Dash,
    /// A padlock: something shown but kept, never cleared.
    Lock,
    /// A terminal prompt: cleared by a tool's own command.
    Terminal,
    /// Three filled stars: the AI helper.
    Sparkle,
    /// A plus: start something new.
    Plus,
}

/// Paints `icon` centered in `rect`.
pub fn paint(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let size = rect.width().min(rect.height());
    let scale = size / 16.0;
    let origin = rect.center() - egui::vec2(8.0, 8.0) * scale;
    let p = |x: f32, y: f32| origin + egui::vec2(x, y) * scale;
    let stroke = Stroke::new(1.4 * scale.max(0.9), color);
    let line = |points: &[Pos2]| {
        painter.add(Shape::line(points.to_vec(), stroke));
    };

    match icon {
        Icon::Back => line(&[p(10.0, 3.5), p(5.5, 8.0), p(10.0, 12.5)]),
        Icon::Forward => line(&[p(6.0, 3.5), p(10.5, 8.0), p(6.0, 12.5)]),
        Icon::Check => line(&[p(3.5, 8.5), p(6.5, 11.5), p(12.5, 4.5)]),
        Icon::Dash => line(&[p(4.0, 8.0), p(12.0, 8.0)]),
        Icon::Up => line(&[p(3.5, 10.0), p(8.0, 5.5), p(12.5, 10.0)]),
        Icon::Chevron => line(&[p(6.0, 3.5), p(10.5, 8.0), p(6.0, 12.5)]),
        Icon::ChevronOpen => line(&[p(3.5, 6.0), p(8.0, 10.5), p(12.5, 6.0)]),
        Icon::Close => {
            line(&[p(4.0, 4.0), p(12.0, 12.0)]);
            line(&[p(12.0, 4.0), p(4.0, 12.0)]);
        }
        Icon::Rescan => {
            line(&arc(p(8.0, 8.0), 5.0 * scale, -0.25 * PI, 1.5 * PI));
            line(&[p(13.0, 2.5), p(13.0, 5.5), p(10.0, 5.5)]);
        }
        Icon::Disk => {
            painter.rect_stroke(
                Rect::from_min_max(p(1.75, 4.0), p(14.25, 12.0)),
                2.0 * scale,
                stroke,
                egui::StrokeKind::Middle,
            );
            line(&[p(4.5, 8.0), p(7.5, 8.0)]);
            painter.circle_filled(p(11.0, 8.0), 0.8 * scale, color);
        }
        Icon::Home => {
            line(&[p(2.5, 7.2), p(8.0, 2.75), p(13.5, 7.2)]);
            line(&[p(3.75, 6.5), p(3.75, 13.25), p(12.25, 13.25), p(12.25, 6.5)]);
        }
        Icon::Folder => {
            painter.add(Shape::closed_line(
                vec![
                    p(1.75, 3.25),
                    p(6.15, 3.25),
                    p(7.65, 4.75),
                    p(14.25, 4.75),
                    p(14.25, 12.75),
                    p(1.75, 12.75),
                ],
                stroke,
            ));
        }
        Icon::Trash => {
            line(&[p(2.5, 4.5), p(13.5, 4.5)]);
            line(&[p(6.0, 4.5), p(6.0, 3.0), p(10.0, 3.0), p(10.0, 4.5)]);
            line(&[p(3.75, 4.5), p(4.5, 13.6), p(11.5, 13.6), p(12.25, 4.5)]);
        }
        Icon::Settings => {
            // A gear: one outline with eight square teeth, and the hole in the middle.
            // (Separate spokes read as a sun at toolbar size.)
            painter.circle_stroke(p(8.0, 8.0), 2.1 * scale, stroke);
            let at = |r: f32, a: f32| p(8.0 + r * a.cos(), 8.0 + r * a.sin());
            let (outer, inner) = (6.6, 4.9);
            let outline: Vec<Pos2> = (0..8)
                .flat_map(|i| {
                    let a = i as f32 * PI / 4.0;
                    [
                        at(inner, a - 0.30),
                        at(outer, a - 0.21),
                        at(outer, a + 0.21),
                        at(inner, a + 0.30),
                    ]
                })
                .collect();
            painter.add(Shape::closed_line(outline, stroke));
        }
        Icon::SortUp => {
            line(&[p(8.0, 13.0), p(8.0, 3.5)]);
            line(&[p(4.5, 7.0), p(8.0, 3.5), p(11.5, 7.0)]);
        }
        Icon::SortDown => {
            line(&[p(8.0, 3.0), p(8.0, 12.5)]);
            line(&[p(4.5, 9.0), p(8.0, 12.5), p(11.5, 9.0)]);
        }
        Icon::Lock => {
            painter.rect_stroke(
                Rect::from_min_max(p(3.5, 7.25), p(12.5, 13.5)),
                1.5 * scale,
                stroke,
                egui::StrokeKind::Middle,
            );
            line(&arc(p(8.0, 5.5), 2.5 * scale, PI, 2.0 * PI));
            line(&[p(5.5, 5.5), p(5.5, 7.25)]);
            line(&[p(10.5, 5.5), p(10.5, 7.25)]);
        }
        Icon::Terminal => {
            painter.rect_stroke(
                Rect::from_min_max(p(1.75, 2.75), p(14.25, 13.25)),
                2.0 * scale,
                stroke,
                egui::StrokeKind::Middle,
            );
            line(&[p(4.5, 6.2), p(6.5, 8.0), p(4.5, 9.8)]);
            line(&[p(8.5, 10.0), p(11.5, 10.0)]);
        }
        Icon::Plus => {
            line(&[p(8.0, 3.0), p(8.0, 13.0)]);
            line(&[p(3.0, 8.0), p(13.0, 8.0)]);
        }
        Icon::Sparkle => {
            // One big four-pointed star and two small ones, filled.
            star(painter, p(6.5, 8.0), 4.5 * scale, color);
            star(painter, p(12.0, 3.5), 2.0 * scale, color);
            star(painter, p(12.0, 12.2), 1.6 * scale, color);
        }
        Icon::Link => {
            line(&[p(6.5, 9.5), p(9.5, 6.5)]);
            line(&[
                p(7.5, 4.5),
                p(8.6, 3.4),
                p(12.3, 3.4),
                p(12.6, 7.1),
                p(11.2, 8.2),
            ]);
            line(&[
                p(8.5, 11.5),
                p(7.4, 12.6),
                p(3.7, 12.6),
                p(3.4, 8.9),
                p(4.8, 7.8),
            ]);
        }
    }
}

/// A filled four-pointed star of `radius` around `center`, its sides curving in.
/// Drawn as eight triangles from the middle, since egui fills only convex shapes.
fn star(painter: &Painter, center: Pos2, radius: f32, color: Color32) {
    let waist = radius * 0.38;
    let points: Vec<Pos2> = (0..8)
        .map(|i| {
            let a = i as f32 * PI / 4.0 - PI / 2.0;
            let r = if i % 2 == 0 { radius } else { waist };
            pos2(center.x + r * a.cos(), center.y + r * a.sin())
        })
        .collect();
    for i in 0..8 {
        painter.add(Shape::convex_polygon(
            vec![center, points[i], points[(i + 1) % 8]],
            color,
            Stroke::NONE,
        ));
    }
}

/// Points along a circle from angle `a0` to `a1` (radians, 0 = right, clockwise on screen).
fn arc(center: Pos2, radius: f32, a0: f32, a1: f32) -> Vec<Pos2> {
    let steps = 24;
    (0..=steps)
        .map(|i| {
            let a = a0 + (a1 - a0) * i as f32 / steps as f32;
            pos2(center.x + radius * a.cos(), center.y + radius * a.sin())
        })
        .collect()
}
