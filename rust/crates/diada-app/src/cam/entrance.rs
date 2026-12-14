use super::*;
use egui::{LayerId, Order, Painter, Pos2, Rect, Vec2, emath::Rot2};
use std::f32::consts::{PI, TAU};

const DURATION: f32 = 1.55;
const YELLOW: Color32 = Color32::from_rgb(255, 199, 61);
const PINK: Color32 = Color32::from_rgb(230, 61, 109);

fn ramp(t: f32, a: f32, b: f32) -> f32 {
    ((t - a) / (b - a)).clamp(0., 1.)
}
fn ease(t: f32) -> f32 {
    t * t * (3. - 2. * t)
}

struct Pose {
    center: Pos2,
    scale: Vec2,
    angle: f32,
}

impl Pose {
    fn at(r: Rect, t: f32) -> Self {
        if t >= DURATION {
            return Self {
                center: r.center(),
                scale: Vec2::splat(1.),
                angle: 0.,
            };
        }
        let start = ease(ramp(t, 0.22, 0.46));
        let toss = ramp(t, 0.59, 1.08);
        let hit = ramp(t, 1.08, DURATION);
        let windup = (ramp(t, 0.38, 0.59) * PI).sin();
        let hop = (PI * toss).sin();
        let spring = (1. - hit).powi(2) * (hit * PI * 4.5).cos();
        let tilt = (1. - toss) * (1. - start) * 0.45;
        let x = 0.5 + (1. - start) * 0.26 + hop * 0.15 * (TAU * toss).cos() + 0.045 * spring * toss;
        let y = 0.5 + (1. - toss) * (0.08 + 0.35 * (1. - start) + 0.085 * windup)
            - 0.37 * hop
            - 0.09 * spring * toss;
        let size = 0.29 * start + 0.71 * ease(toss);
        let squash = 0.09 * spring * toss - 0.21 * windup;
        Self {
            center: r.min + vec2(x * r.width(), y * r.height()),
            scale: vec2(size * (1. - squash * 0.5), size * (1. + squash)),
            angle: tilt - 0.16 * windup + TAU * (ease(toss) - 1.) + 0.13 * spring * toss,
        }
    }

    fn map(&self, r: Rect, p: Pos2) -> Pos2 {
        self.center + Rot2::from_angle(self.angle) * ((p - r.center()) * self.scale)
    }

    fn border(&self, r: Rect) -> Vec<Pos2> {
        [
            r.left_top(),
            r.right_top(),
            r.right_bottom(),
            r.left_bottom(),
        ]
        .map(|p| self.map(r, p))
        .to_vec()
    }
}

fn launcher(p: &Painter, from: Pos2, r: Rect, t: f32) {
    let flight = ramp(t, 0., 0.36);
    let impact = ramp(t, 0.59, 0.9);
    let h = r.height();
    let target = r.center_bottom() - vec2(0., h * (0.133 - 0.48 * impact.powi(2)));
    let o =
        from.lerp(target, ease(flight)) + vec2(-0.15 * r.width(), -0.21 * h) * (flight * PI).sin();
    let size = h * 0.079 * (0.32 + 0.68 * flight);
    let spin = TAU * (flight * 1.6 + 1.85 * t) + PI;
    let u = Vec2::angled(-spin);
    let rim = o + u * size * 0.48;
    let spring = ramp(t, 0.36, 0.59);
    let y = (size.powi(2) - (rim.x - o.x).powi(2)).max(0.).sqrt();
    let contact = pos2(o.x, rim.y - y);
    let axle = contact - vec2(0., size * 0.23);
    let rod = Vec2::Y * size * (0.98 - 0.6 * (spring * PI).sin() + impact * 1.8);
    let cap = axle - rod;
    let outline = Stroke::new(3., INK);
    for (i, c) in [PINK, YELLOW, TEAL].into_iter().enumerate() {
        let off = Vec2::angled(-spin + 0.28 * (3 - i) as f32) * size * 0.48;
        p.circle_filled(o + off, size, c);
    }
    p.circle(rim, size, YELLOW, outline);
    p.line_segment([o, o + u * size * 1.12], Stroke::new(3., INK));
    p.circle_filled(o + u * size * 1.12, size * 0.11, INK);
    p.circle(o, size * 0.22, Color32::WHITE, outline);
    p.line_segment([axle, cap], Stroke::new(6., INK));
    p.line_segment(
        [cap - vec2(size * 1.25, 0.), cap + vec2(size * 1.25, 0.)],
        Stroke::new(7., INK),
    );
    p.line(
        (0..=14)
            .map(|i| {
                axle.lerp(cap, i as f32 / 14.)
                    + vec2(if i % 2 == 0 { -size * 0.3 } else { size * 0.3 }, 0.)
            })
            .collect(),
        Stroke::new(2.4, TEAL),
    );
    p.circle(axle, size * 0.235, Color32::WHITE, outline);
    p.circle_filled(axle, size * 0.07, INK);
    if impact > 0. {
        for i in 0..21 {
            let v = Vec2::angled(PI * (i as f32 + 0.5) / 21.);
            let d = impact * h * (0.31 + 0.16 * (i as f32 * 2.7).sin());
            let a = r.center_bottom() - v * d;
            p.line_segment(
                [a, a - v * size * (1. - impact)],
                Stroke::new(4., [PINK, TEAL, YELLOW][i % 3]),
            );
        }
    }
}

impl Cam {
    pub(super) fn intro_time(&self, ctx: &egui::Context) -> Option<f32> {
        let start = self.opened_at?;
        let t = (ctx.input(|i| i.time) - start) as f32;
        (ctx.global_style().animation_time > 0. && t < DURATION).then_some(t)
    }

    pub fn entrance(&mut self, ctx: &egui::Context) {
        let Some(t) = self.intro_time(ctx) else {
            return;
        };
        let r = ctx.content_rect();
        let id = egui::Id::new("cam_launch");
        let layer = LayerId::new(Order::Foreground, id);
        ctx.memory_mut(|m| m.set_modal_layer(layer));
        ctx.request_repaint();
        let p = ctx.layer_painter(layer);
        p.rect_filled(
            r,
            0.,
            Color32::from_black_alpha((70. * ramp(t, 0., 0.3)) as u8),
        );
        if t < 0.92 {
            launcher(&p, self.origin, r, t);
        }
        if t <= 0.235 {
            return;
        }
        let pose = Pose::at(r, t);
        for (lag, c) in [(0.064, PINK), (0.039, YELLOW), (0.018, TEAL)] {
            if (0.56..1.44).contains(&t) {
                let past = Pose::at(r, t - lag);
                p.add(egui::Shape::convex_polygon(
                    past.border(r),
                    c,
                    Stroke::new(1.7, INK),
                ));
            }
        }
        let sheet_id = id.with("page");
        let sheet_layer = LayerId::new(Order::Middle, sheet_id);
        let mut ui = Ui::new(
            ctx.clone(),
            sheet_id,
            egui::UiBuilder::new().layer_id(sheet_layer).max_rect(r),
        );
        self.page(&mut ui);
        let list = ctx.graphics_mut(|layers| std::mem::take(layers.entry(sheet_layer)));
        let shapes = list.all_entries().cloned().collect();
        p.add(egui::Shape::convex_polygon(
            pose.border(r),
            Color32::WHITE,
            Stroke::new(3., INK),
        ));
        for primitive in ctx.tessellate(shapes, ctx.pixels_per_point()) {
            if let egui::epaint::Primitive::Mesh(mut mesh) = primitive.primitive {
                for vertex in &mut mesh.vertices {
                    vertex.pos = pose.map(r, primitive.clip_rect.clamp(vertex.pos));
                }
                p.add(egui::Shape::mesh(mesh));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn calculator_tumbles_overshoots_and_stops_square_to_the_screen() {
        let r = Rect::from_min_size(Pos2::ZERO, vec2(1320., 840.));
        assert!(Pose::at(r, 0.47).center.y > r.center().y);
        assert!(Pose::at(r, 0.85).center.y < r.center().y);
        assert!(Pose::at(r, 0.85).angle.cos() < 0.);
        assert!(Pose::at(r, 1.08).scale.y > 1.);
        let rest = Pose::at(r, DURATION);
        assert_eq!(rest.map(r, r.min), r.min);
        assert_eq!(rest.map(r, r.max), r.max);
    }
}
