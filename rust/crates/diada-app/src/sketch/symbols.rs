use eframe::egui::{self, Color32, Painter, Pos2, Stroke, Vec2, vec2};

pub(super) fn axis(degrees: f64) -> Vec2 {
    let (sin, cos) = degrees.to_radians().sin_cos();
    vec2(cos as f32, -sin as f32)
}

pub(super) fn arrow(p: &Painter, start: Pos2, end: Pos2, stroke: Stroke) {
    let length = end.distance(start);
    if length < 1. {
        return;
    }
    let head = (end - start) / length * (length * 0.38).min(4.5 * stroke.width);
    p.line_segment([start, end - head * 0.65], stroke);
    let base = end - head;
    let wing = head.rot90() * 0.42;
    p.add(egui::Shape::convex_polygon(
        vec![end, base + wing, base - wing],
        stroke.color,
        Stroke::NONE,
    ));
}

pub(super) struct Symbols<'a> {
    pub p: &'a Painter,
    pub stroke: Stroke,
    pub scale: f32,
}

impl Symbols<'_> {
    fn rail(&self, center: Pos2, u: Vec2, half: f32, fixed: bool) {
        let v = u * self.scale;
        self.p
            .line_segment([center - v * half, center + v * half], self.stroke);
        if fixed {
            let count = (half * self.scale / 8.).round().clamp(2., 7.) as i32;
            let hatch = Stroke::new((self.stroke.width * 0.56).max(0.9), self.stroke.color);
            for i in -count..=count {
                let t = center + v * (i as f32 * (half - 4.) / count as f32);
                self.p.line_segment([t, t - v * 5. - v.rot90() * 6.], hatch);
            }
        }
    }

    pub fn support(&self, at: Pos2, normal: Vec2) {
        let foot = at + normal * 20. * self.scale;
        let edge = normal.rot90() * 12. * self.scale;
        self.p.line(vec![foot - edge, at, foot + edge], self.stroke);
        self.rail(foot, normal.rot90(), 19., true);
    }

    pub fn carriage(&self, at: Pos2, dir: Vec2, fixed: bool) {
        let x = dir * (30. * self.scale);
        let y = dir.rot90() * (16. * self.scale);
        self.p.add(egui::Shape::closed_line(
            vec![at - x - y, at + x - y, at + x + y, at - x + y],
            self.stroke,
        ));
        let gap = -dir.rot90() * (20. * self.scale);
        self.rail(at + gap, dir, 60., fixed);
        if !fixed {
            self.rail(at - gap, dir, 60., false);
        }
    }

    pub fn pin(&self, center: Pos2, radius: f32, paper: Color32) {
        self.p
            .circle(center, radius * self.scale, paper, self.stroke);
    }
}
