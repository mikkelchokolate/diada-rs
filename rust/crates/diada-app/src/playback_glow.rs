use eframe::egui::{
    Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2, lerp, vec2,
};
use std::f32::consts::TAU;

const SPECTRUM: [Color32; 7] = [
    Color32::from_rgb(255, 51, 112),
    Color32::from_rgb(255, 139, 43),
    Color32::from_rgb(255, 216, 53),
    Color32::from_rgb(71, 223, 121),
    Color32::from_rgb(32, 215, 241),
    Color32::from_rgb(84, 121, 255),
    Color32::from_rgb(194, 75, 255),
];

fn sparkle(painter: &Painter, center: Pos2, size: f32, tint: Color32) {
    let up = vec2(0.0, size);
    let right = vec2(size, 0.0);
    for (tip, waist) in [(up, right * 0.22), (right * 0.8, up * 0.22)] {
        painter.add(Shape::convex_polygon(
            vec![center - tip, center + waist, center + tip, center - waist],
            tint,
            Stroke::NONE,
        ));
    }
}

pub fn paint(painter: &Painter, button: Rect, angle: f32) {
    let center = button.center();
    let half = button.size() * 0.5;
    let mut ribbons = Mesh::default();
    for (arm, length) in [122.0, 94.0, 108.0].into_iter().enumerate() {
        let heading = angle + TAU * arm as f32 / 3.0;
        for (band, color) in SPECTRUM.iter().enumerate() {
            for step in 0..=16 {
                let t = step as f32 / 16.0;
                let fade = color.gamma_multiply(1.0 - t * t);
                let i = ribbons.vertices.len() as u32;
                for edge in [band, band + 1] {
                    let across = edge as f32 / SPECTRUM.len() as f32 - 0.5;
                    let direction = Vec2::angled(heading + t * 1.05 + across * (0.36 + t * 0.12));
                    let rim = 1.0 / (direction.x.abs() / half.x).max(direction.y.abs() / half.y);
                    let radius = lerp(rim + 1.0..=length, t);
                    ribbons.colored_vertex(center + direction * radius, fade);
                }
                if step != 0 {
                    ribbons.add_triangle(i - 2, i - 1, i);
                    ribbons.add_triangle(i, i - 1, i + 1);
                }
            }
        }
    }
    painter.add(Shape::mesh(ribbons));

    let tint = SPECTRUM[((angle.rem_euclid(TAU) / TAU * 7.0) as usize) % SPECTRUM.len()];
    for (spread, opacity) in [(6.0, 0.12), (3.3, 0.26), (1.2, 0.9)] {
        painter.rect_stroke(
            button.expand(spread),
            5.0 + spread,
            Stroke::new(spread + 0.5, tint.gamma_multiply(opacity)),
            StrokeKind::Inside,
        );
    }
    for i in 0..12 {
        let offset = i as f32 * 2.40;
        let direction = Vec2::angled(angle + offset);
        let radius = 32.0 + ((i * 23) % 70) as f32;
        let pos = center + direction * radius;
        let size = 2.5 + 2.5 * (1.0 + (angle * 2.0 + offset).sin());
        if !button.expand(size).contains(pos) {
            sparkle(painter, pos, size + 1.2, SPECTRUM[i % SPECTRUM.len()]);
            sparkle(painter, pos, size * 0.67, Color32::WHITE);
        }
    }
}
