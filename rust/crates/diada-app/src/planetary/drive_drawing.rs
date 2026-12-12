use super::{Drive, Kind, f};
use eframe::egui::{self, Align2, Color32, FontId, Shape, Stroke, Vec2, vec2};
use std::f32::consts::TAU;

const BLUE: Color32 = Color32::from_rgb(0, 100, 169);
const RED: Color32 = Color32::from_rgb(188, 17, 93);
const GREEN: Color32 = Color32::from_rgb(0, 117, 77);

pub(super) fn show(ui: &mut egui::Ui, drive: &Drive) {
    let w = ui.available_width();
    let k = w / 410.0;
    let (page, _) = ui.allocate_exact_size(vec2(w, 245.0 * k), egui::Sense::hover());
    let p = ui.painter_at(page);
    p.rect_filled(page, 5.0, Color32::WHITE);
    let at = |x, y| page.min + vec2(x, y) * k;
    let label = |x, y, text: &str, color| {
        p.text(
            at(x, y),
            Align2::LEFT_CENTER,
            text,
            FontId::proportional(14.0 * k),
            color,
        );
    };
    let line = |a, b, color| {
        p.line_segment([a, b], Stroke::new(k * 1.25, color));
    };
    let axis = |a, b| {
        p.add(Shape::dashed_line(
            &[a, b],
            Stroke::new(0.9 * k, Color32::GRAY),
            6.0 * k,
            3.0 * k,
        ));
    };
    if drive.kind == Kind::Wave {
        let wave = &drive.wave;
        let center = at(115.0, 114.0);
        let ellipse = |rx: f32, ry: f32, color, width| {
            let points = (0..180)
                .map(|i| {
                    let angle = TAU * i as f32 / 180.0;
                    center + vec2(rx * angle.cos(), ry * angle.sin()) * k
                })
                .collect();
            p.add(Shape::closed_line(points, Stroke::new(width * k, color)));
        };
        ellipse(94.0, 94.0, GREEN, 2.0);
        ellipse(86.0, 86.0, GREEN, 1.0);
        for i in 0..wave.rigid {
            let angle = TAU * i as f32 / wave.rigid as f32;
            let ray = Vec2::angled(angle) * k;
            line(center + ray * 86.0, center + ray * 82.0, GREEN);
        }
        ellipse(80.0, 61.0, RED, 2.6);
        ellipse(74.0, 55.0, BLUE, 2.0);
        for i in 0..wave.flex {
            let angle = TAU * i as f32 / wave.flex as f32;
            let point = center + vec2(80.0 * angle.cos(), 61.0 * angle.sin()) * k;
            line(point, point + Vec2::angled(angle) * k * 3.0, RED);
        }
        for i in 0..20 {
            let angle = TAU * i as f32 / 20.0;
            let point = center + vec2(66.0 * angle.cos(), 47.0 * angle.sin()) * k;
            p.circle_stroke(point, 6.0 * k, Stroke::new(1.0 * k, BLUE));
        }
        ellipse(58.0, 39.0, BLUE, 1.4);
        ellipse(16.0, 16.0, BLUE, 1.5);
        axis(at(10.0, 114.0), at(220.0, 114.0));
        axis(at(115.0, 10.0), at(115.0, 218.0));
        for (i, (color, name, state)) in [
            (BLUE, "H   Генератор волн", "вход"),
            (
                RED,
                "1   Гибкое колесо",
                if wave.fixed_flex {
                    "закреплено"
                } else {
                    "выход"
                },
            ),
            (
                GREEN,
                "2   Жёсткое колесо",
                if wave.fixed_flex {
                    "выход"
                } else {
                    "закреплено"
                },
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 48.0 + i as f32 * 54.0;
            label(235.0, y, name, color);
            label(256.0, y + 18.0, state, Color32::DARK_GRAY);
        }
        label(
            15.0,
            230.0,
            "Две зоны зацепления · деформация увеличена",
            Color32::DARK_GRAY,
        );
    } else {
        let worm = &drive.worm;
        let ratio = worm.q as f32 / worm.teeth as f32;
        let r = (88.0 / (1.0 + ratio)).min(69.0);
        let shaft = r * ratio;
        let x = 156.0;
        let y = 22.0 + r;
        let cy = y + r + shaft;
        let center = at(x, y);
        let pitch = TAU * r / worm.teeth as f32;
        let depth = (pitch * 0.25).min(4.0);
        let mut points = Vec::new();
        for tooth in 0..worm.teeth {
            for (shift, radius) in [
                (0.0, r - depth),
                (0.22, r + depth),
                (0.65, r + depth),
                (0.87, r - depth),
            ] {
                let angle = TAU * (tooth as f32 + shift) / worm.teeth as f32;
                points.push(center + Vec2::angled(angle) * radius * k);
            }
        }
        p.add(Shape::closed_line(points, Stroke::new(1.4 * k, GREEN)));
        for radius in [r * 0.24, r * 0.76, r] {
            p.circle_stroke(center, radius * k, Stroke::new(k, GREEN));
        }
        axis(at(x, 9.0), at(x, 207.0));
        let left = x - 102.0;
        let right = x + 102.0;
        for side in [-1.0, 1.0] {
            let level = cy + side * shaft;
            line(at(left, level), at(right, level), RED);
        }
        line(at(left, cy - shaft), at(left, cy + shaft), RED);
        line(at(right, cy - shaft), at(right, cy + shaft), RED);
        let shift = 2.0 * shaft * worm.lead_angle().tan() as f32;
        let mut pos = left + pitch * 0.5;
        while pos + shift < right {
            line(at(pos, cy - shaft), at(pos + shift, cy + shaft), RED);
            pos += pitch;
        }
        for level in [y, cy] {
            axis(at(20.0, level), at(285.0, level));
        }
        let mid = at(32.0, (y + cy) * 0.5);
        for level in [y, cy] {
            p.arrow(mid, at(32.0, level) - mid, Stroke::new(k, BLUE));
        }
        label(13.0, (y + cy) * 0.5, "a", BLUE);
        label(272.0, 51.0, "2   Колесо", GREEN);
        label(272.0, 73.0, &format!("z₂ = {}", worm.teeth), GREEN);
        label(272.0, 126.0, "1   Червяк", RED);
        label(272.0, 148.0, &format!("z₁ = {}", worm.starts), RED);
        label(
            17.0,
            227.0,
            &format!(
                "a = {} мм     γ = {}°",
                f(worm.center()),
                f(worm.lead_angle().to_degrees())
            ),
            BLUE,
        );
    }
}
