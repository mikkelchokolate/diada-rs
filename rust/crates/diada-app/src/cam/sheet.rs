use super::*;
use egui::{FontId, Painter, Pos2, Rect, Vec2};
use std::fmt::Write;

pub(super) fn graduation(minimum: f64) -> f64 {
    let decade = 10_f64.powf(minimum.log10().floor());
    [1., 2., 5., 10.]
        .into_iter()
        .map(|n| n * decade)
        .find(|&v| v >= minimum * (1. - 1e-10))
        .unwrap_or(decade * 10.)
}

pub(super) fn tick_label(step: f64, tick: isize) -> String {
    if tick == 0 {
        return "0".into();
    }
    let v = tick as f64 * step;
    if step < 1e-5 || v.abs() >= 1e5 {
        return format!("{v:.1e}").replace('.', ",");
    }
    fmt(v, (-step.log10() - 1e-10).ceil().max(0.) as usize)
}

pub struct Scale {
    pub origin: Pos2,
    pub k: f32,
}

impl Scale {
    pub fn fit(rect: Rect, points: impl IntoIterator<Item = Point>, max_k: Option<f32>) -> Self {
        let mut r = Rect::NOTHING;
        for v in points {
            r.extend_with(pos2(v.x as f32, -v.y as f32));
        }
        let mut k =
            (rect.width() / r.width().max(0.001)).min(rect.height() / r.height().max(0.001));
        if let Some(max) = max_k {
            k = k.min(max);
            let ten = 10_f32.powf((k / 3.).log10().floor());
            k = [8., 6., 5., 4., 2.5, 2., 1.5, 1.]
                .into_iter()
                .map(|n| 3. * n * ten)
                .find(|n| *n <= k + 1e-5)
                .unwrap_or(k);
        }
        Self {
            origin: rect.center() - r.center().to_vec2() * k,
            k,
        }
    }

    pub fn map(&self, v: Point) -> Pos2 {
        self.origin + vec2(v.x as f32, -v.y as f32) * self.k
    }
}

pub struct Sheet {
    pub p: Painter,
    pub rect: Rect,
    pub svg: Option<String>,
    pub paper: bool,
    reserved: Vec<Rect>,
    edges: Vec<[Pos2; 2]>,
    notes: Vec<Note>,
}

struct Note {
    at: Pos2,
    offset: Vec2,
    text: String,
    color: Color32,
    shelf: bool,
}

fn crosses(r: Rect, a: Pos2, b: Pos2) -> bool {
    let n = (b - a).rot90();
    r.intersects(Rect::from_two_pos(a, b))
        && n.dot(r.center() - a).abs() <= n.abs().dot(r.size()) / 2.
}

fn color(c: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
}

impl Sheet {
    pub fn new(ui: &Ui, rect: Rect) -> Self {
        Self {
            p: ui.painter_at(rect),
            rect,
            svg: None,
            paper: false,
            reserved: Vec::new(),
            edges: Vec::new(),
            notes: Vec::new(),
        }
    }

    pub fn panel(&mut self, rect: Rect) {
        self.rect = rect;
        self.reserved.clear();
        self.edges.clear();
    }

    pub fn path(&mut self, points: Vec<Pos2>, stroke: Stroke, dash: bool) {
        if points.len() < 2 {
            return;
        }
        if stroke.width >= 0.95 && !dash {
            self.edges.extend(points.windows(2).map(|p| [p[0], p[1]]));
        }
        if let Some(svg) = &mut self.svg {
            let pattern = if dash {
                r#" stroke-dasharray="5 4""#
            } else {
                ""
            };
            write!(
                svg,
                r#"<polyline fill="none" stroke="{}" stroke-width="{}"{} points=""#,
                color(stroke.color),
                stroke.width,
                pattern
            )
            .unwrap();
            for p in points {
                write!(svg, "{:.2},{:.2} ", p.x, p.y).unwrap();
            }
            svg.push_str("\"/>\n");
        } else if dash {
            self.p
                .extend(egui::Shape::dashed_line(&points, stroke, 5., 4.));
        } else {
            self.p.line(points, stroke);
        }
    }

    pub fn line(&mut self, a: Pos2, b: Pos2, stroke: Stroke) {
        self.path(vec![a, b], stroke, false);
    }

    pub fn fill(&mut self, points: Vec<Pos2>, c: Color32) {
        if points.len() < 3 {
            return;
        }
        if let Some(svg) = &mut self.svg {
            write!(svg, r#"<polygon fill="{}" points=""#, color(c)).unwrap();
            for p in points {
                write!(svg, "{:.2},{:.2} ", p.x, p.y).unwrap();
            }
            svg.push_str("\"/>\n");
        } else {
            self.p
                .add(egui::Shape::convex_polygon(points, c, Stroke::NONE));
        }
    }

    pub fn circle(&mut self, center: Pos2, r: f32, fill: Color32, stroke: Stroke) {
        if r <= 0. {
            return;
        }
        if let Some(svg) = &mut self.svg {
            let brush = if fill == Color32::TRANSPARENT {
                "none".to_owned()
            } else {
                color(fill)
            };
            writeln!(svg,r#"<circle cx="{:.2}" cy="{:.2}" r="{r:.2}" fill="{brush}" stroke="{}" stroke-width="{}"/>"#,center.x,center.y,color(stroke.color),stroke.width).unwrap();
        } else {
            self.p.circle(center, r, fill, stroke);
        }
        if r > 10. && stroke.width >= 1. {
            let polygon = (0..=48)
                .map(|i| center + Vec2::angled(std::f32::consts::TAU * i as f32 / 48.) * r)
                .collect::<Vec<_>>();
            self.edges.extend(polygon.windows(2).map(|v| [v[0], v[1]]));
        }
        if r <= 10. {
            self.reserved
                .push(Rect::from_center_size(center, Vec2::splat(2. * r)));
        }
    }

    pub fn dot(&mut self, p: Pos2, r: f32, c: Color32) {
        self.circle(p, r, c, Stroke::NONE);
    }

    pub fn arrow(&mut self, a: Pos2, b: Pos2, stroke: Stroke) {
        let u = (b - a).normalized();
        let k = (b - a).length().min(7. + stroke.width);
        self.line(a, b - u * (0.6 * k), stroke);
        self.fill(
            vec![
                b,
                b - u * k + u.rot90() * k * 0.32,
                b - u * k - u.rot90() * k * 0.32,
            ],
            stroke.color,
        );
    }

    pub fn arc_dimension(
        &mut self,
        o: Pos2,
        r: f32,
        start: f64,
        angle: f64,
        stroke: Stroke,
        both: bool,
    ) {
        let span = r as f64 * angle.abs();
        if span < 1. {
            return;
        }
        let t = (7. / span).min(0.35);
        let point = |f: f64| o + Vec2::angled(-(start + f * angle) as f32) * r;
        let skip = if both { t * 0.6 } else { 0. };
        self.arc(
            o,
            r,
            start + skip * angle,
            angle * (1. - skip - t * 0.6),
            stroke,
            false,
        );
        if both {
            self.arrow(point(t), point(0.), stroke);
        }
        self.arrow(point(1. - t), point(1.), stroke);
    }

    pub fn rotation_label(&mut self, at: Pos2, clockwise: bool, label: &str) {
        let (start, delta) = if clockwise {
            (2.45, -1.76)
        } else {
            (0.69, 1.76)
        };
        self.arc_dimension(
            at + vec2(0., 4.),
            20.,
            start,
            delta,
            Stroke::new(1.05, INK),
            false,
        );
        self.text(at + vec2(0., 4.), Align2::CENTER_CENTER, label, 14., INK);
        self.reserved
            .push(Rect::from_center_size(at, vec2(43., 33.)));
    }

    pub fn arc(
        &mut self,
        center: Pos2,
        r: f32,
        start: f64,
        angle: f64,
        stroke: Stroke,
        dash: bool,
    ) {
        let n = ((angle.abs() * r as f64 / 4.).ceil() as usize).clamp(8, 512);
        self.path(
            (0..=n)
                .map(|i| center + Vec2::angled(-(start + angle * i as f64 / n as f64) as f32) * r)
                .collect(),
            stroke,
            dash,
        );
    }

    pub fn text(
        &mut self,
        p: Pos2,
        align: Align2,
        text: impl ToString,
        size: f32,
        c: Color32,
    ) -> Rect {
        let s = text.to_string();
        let galley = self
            .p
            .layout_no_wrap(s.clone(), FontId::proportional(size), c);
        let rect = align.anchor_size(p, galley.size());
        if let Some(svg) = &mut self.svg {
            let x = rect.center().x;
            let y = rect.center().y + size * 0.34;
            let escaped = s
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;");
            writeln!(svg,r#"<text x="{x:.2}" y="{y:.2}" fill="{}" font-size="{size}" text-anchor="middle">{escaped}</text>"#,color(c)).unwrap();
        } else {
            self.p.galley(rect.min, galley, c);
        }
        self.reserved.push(rect.expand(1.));
        rect
    }

    pub fn note(&mut self, at: Pos2, offset: Vec2, text: impl ToString, c: Color32) {
        self.notes.push(Note {
            at,
            offset,
            text: text.to_string(),
            color: c,
            shelf: false,
        });
    }

    pub fn callout(&mut self, at: Pos2, offset: Vec2, text: &str, color: Color32) {
        self.notes.push(Note {
            at,
            offset,
            text: text.into(),
            color,
            shelf: true,
        });
    }

    pub fn labels(&mut self) {
        for note in std::mem::take(&mut self.notes) {
            self.place(note);
        }
    }

    fn place(&mut self, note: Note) {
        let Note {
            at,
            offset,
            text,
            color: c,
            shelf,
        } = note;
        let font = if self.paper { 16. } else { 14. };
        let size = self
            .p
            .layout_no_wrap(text.clone(), FontId::proportional(font), c)
            .size()
            + vec2(5., 3.);
        let endpoint = |r: Rect| {
            if !shelf {
                r.clamp(at)
            } else if at.x < r.center().x {
                r.left_bottom()
            } else {
                r.right_bottom()
            }
        };
        let preferred = at + offset;
        let mut best = None;
        let mut score = f32::INFINITY;
        for step in 0..=24 {
            if step as f32 * 6. > score {
                break;
            }
            for i in 0..if step == 0 { 1 } else { 12 } {
                let pos = preferred
                    + Vec2::angled(std::f32::consts::TAU * i as f32 / 12.) * (step as f32 * 6.);
                let r = Rect::from_center_size(pos, size);
                if !self.rect.shrink(1.).contains_rect(r)
                    || self.reserved.iter().any(|a| a.intersects(r))
                {
                    continue;
                }
                let collisions = self
                    .edges
                    .iter()
                    .filter(|[a, b]| crosses(r, *a, *b))
                    .count();
                let end = endpoint(r);
                let blocked = (shelf || end.distance(at) > 18.)
                    && self
                        .reserved
                        .iter()
                        .any(|a| !a.contains(at) && crosses(*a, at, end));
                let cost = pos.distance(preferred)
                    + collisions as f32 * 48.
                    + if shelf && (at.x - r.center().x).abs() < size.x * 0.5 + 7. {
                        78.
                    } else {
                        0.
                    }
                    + if blocked { 95. } else { 0. };
                if cost < score {
                    score = cost;
                    best = Some(r);
                }
            }
        }
        if let Some(r) = best {
            let end = endpoint(r);
            if shelf || end.distance(at) > 18. {
                let pen = Stroke::new(1., MUTED);
                self.line(at, end, pen);
                if shelf {
                    self.line(r.left_bottom(), r.right_bottom(), pen);
                }
            }
            self.text(r.center(), Align2::CENTER_CENTER, text, font, c);
        }
    }

    pub fn support(&mut self, p: Pos2) {
        let s = Stroke::new(1.5, INK);
        for side in [-1., 1.] {
            self.line(p, p + vec2(side * 9., 14.), s);
        }
        let base = p + vec2(0., 14.);
        self.line(base - vec2(14., 0.), base + vec2(14., 0.), s);
        for i in -2..=2 {
            let a = base + vec2(6. * i as f32, 0.);
            self.line(a, a + vec2(-4., 5.), Stroke::new(1., INK));
        }
        self.circle(p, 4.2, Color32::WHITE, s);
        self.reserved
            .push(Rect::from_two_pos(p - vec2(14., 0.), base + vec2(14., 6.)));
    }

    pub fn has_room(&self, area: Rect) -> bool {
        self.rect.contains_rect(area)
            && !self.reserved.iter().any(|r| r.intersects(area))
            && !self.edges.iter().any(|[a, b]| crosses(area, *a, *b))
    }

    pub fn dimension(&mut self, a: Pos2, b: Pos2, offset: f32, label: &str) {
        let u = (b - a).normalized();
        let n = u.rot90() * offset.signum();
        let s = Stroke::new(0.95, MUTED);
        let p = a + n * offset.abs();
        let q = b + n * offset.abs();
        self.line(a + n * 3., p + n * 5., s);
        self.line(b + n * 3., q + n * 5., s);
        let mid = p.lerp(q, 0.5);
        let size = self
            .p
            .layout_no_wrap(label.to_string(), FontId::proportional(14.), MUTED)
            .size()
            + vec2(8., 4.);
        let area = Rect::from_center_size(mid, size);
        let half = (size.x / u.x.abs().max(0.001)).min(size.y / u.y.abs().max(0.001)) * 0.5;
        if p.distance(q) > 2. * half + 28. && self.has_room(area) {
            self.arrow(mid - u * half, p, s);
            self.arrow(mid + u * half, q, s);
            self.text(mid, Align2::CENTER_CENTER, label, 14., MUTED);
        } else {
            self.arrow(mid, p, s);
            self.arrow(mid, q, s);
            self.note(mid, n * 15., label, MUTED);
        }
    }
}
