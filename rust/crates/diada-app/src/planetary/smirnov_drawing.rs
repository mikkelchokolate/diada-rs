use super::{Layout, Stage, VelocityPlan, number};
use eframe::egui::{
    self, Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2, pos2, vec2,
};
use std::cell::RefCell;
use std::f32::consts::{FRAC_PI_2, TAU};
#[path = "smirnov_details.rs"]
mod details;
#[path = "smirnov_labels.rs"]
mod labels;
use labels::{Label, Labels, Outline};

const WHEEL: Color32 = Color32::from_rgb(204, 0, 96);
const FIXED: Color32 = Color32::from_rgb(0, 131, 61);
const PLANET: Color32 = Color32::from_rgb(113, 48, 152);
const CARRIER: Color32 = Color32::from_rgb(5, 107, 177);
const AXIS: Color32 = Color32::from_rgb(71, 133, 34);
const INK: Color32 = Color32::from_rgb(26, 30, 30);
const DIM: Color32 = Color32::from_rgb(86, 93, 92);

fn f(value: f64) -> String {
    number(value).replace('.', ",")
}

// All three views use one uniform page transform. Lengths and slope angles
// on the front elevation remain measurable when the drawer changes size.
struct Sheet {
    p: Painter,
    origin: Pos2,
    zoom: f32,
    labels: RefCell<Option<Labels>>,
}

impl Sheet {
    fn at(&self, pt: Pos2) -> Pos2 {
        self.origin + pt.to_vec2() * self.zoom
    }
    fn line(&self, a: Pos2, b: Pos2, color: Color32, width: f32) {
        self.outline(Outline::Edge(a, b), color);
        self.p.line_segment(
            [self.at(a), self.at(b)],
            Stroke::new(width * self.zoom, color),
        );
    }
    fn dash(&self, a: Pos2, b: Pos2, color: Color32) {
        self.outline(Outline::Edge(a, b), color);
        self.p.add(Shape::dashed_line(
            &[self.at(a), self.at(b)],
            Stroke::new(self.zoom, color),
            4.0 * self.zoom,
            3.0 * self.zoom,
        ));
    }
    fn circle(&self, at: Pos2, r: f32, color: Color32) {
        self.outline(Outline::Circle(at, r), color);
        self.p.circle_stroke(
            self.at(at),
            r * self.zoom,
            Stroke::new(1.35 * self.zoom, color),
        );
    }
    fn text(&self, at: Pos2, align: Align2, value: &str, size: f32, color: Color32) {
        if self.labels.borrow().is_some() {
            self.note(at, at, align, value, size, color);
            return;
        }
        self.p.text(
            self.at(at),
            align,
            value,
            FontId::proportional(size * self.zoom),
            color,
        );
    }
    fn outline(&self, outline: Outline, color: Color32) {
        if let Some(notes) = self.labels.borrow_mut().as_mut() {
            notes.outlines.push((outline, color));
        }
    }
    fn note(&self, anchor: Pos2, at: Pos2, align: Align2, value: &str, size: f32, color: Color32) {
        let galley = self.p.layout_no_wrap(
            value.to_owned(),
            FontId::proportional(size * self.zoom),
            color,
        );
        let preferred = align.anchor_size(at, galley.size() / self.zoom).expand(1.0);
        self.labels.borrow_mut().as_mut().unwrap().text.push(Label {
            anchor,
            preferred,
            galley,
            color,
            badge: false,
        });
    }
    fn diagram<T>(
        &mut self,
        bounds: Rect,
        draw: impl FnOnce(&Self) -> T,
    ) -> (T, Vec<(Outline, Color32)>) {
        *self.labels.get_mut() = Some(Labels::new(bounds));
        let value = draw(self);
        let mut labels = self.labels.get_mut().take().unwrap();
        labels.paint(self);
        (value, labels.outlines)
    }
    fn fit_line(&self, at: Pos2, value: &str, size: f32, width: f32, color: Color32) {
        let galley = self.p.layout_no_wrap(
            value.to_owned(),
            FontId::proportional(size * self.zoom),
            color,
        );
        let fit = (width * self.zoom / galley.size().x).min(1.0);
        self.text(at, Align2::LEFT_CENTER, value, size * fit, color);
    }
    fn dot(&self, at: Pos2, color: Color32) {
        if let Some(notes) = self.labels.borrow_mut().as_mut() {
            notes.pins.push(Rect::from_center_size(at, vec2(6.0, 6.0)));
        }
        self.p.circle_filled(self.at(at), 2.3 * self.zoom, color);
    }
    fn arrow(&self, a: Pos2, b: Pos2, color: Color32) {
        self.line(a, b, color, 1.15);
        let v = b - a;
        if v.length() < 2.0 {
            return;
        }
        let tip = v.normalized() * v.length().min(5.5);
        self.line(b, b - tip + tip.rot90() * 0.43, color, 1.2);
        self.line(b, b - tip - tip.rot90() * 0.43, color, 1.2);
    }
    fn arc(&self, center: Pos2, radius: f32, angle: f32, color: Color32, label: &str, shift: Vec2) {
        let at = |t: f32| center + Vec2::angled(-FRAC_PI_2 + angle * t) * radius;
        let points: Vec<_> = (0..=32).map(|i| self.at(at(i as f32 / 32.0))).collect();
        for i in 0..12 {
            self.outline(
                Outline::Edge(at(i as f32 / 12.0), at((i + 1) as f32 / 12.0)),
                color,
            );
        }
        self.p
            .add(Shape::line(points, Stroke::new(self.zoom, color)));
        self.arrow(at(0.82), at(1.0), color);
        self.note(
            at(0.57),
            at(0.57) + shift,
            Align2::CENTER_CENTER,
            label,
            14.0,
            color,
        );
    }
    fn bubble(&self, at: Pos2, label: &str, color: Color32) {
        let galley = self.p.layout_no_wrap(
            label.to_owned(),
            FontId::proportional(13.0 * self.zoom),
            INK,
        );
        self.labels.borrow_mut().as_mut().unwrap().text.push(Label {
            anchor: at,
            preferred: Rect::from_center_size(at, vec2(20.0, 20.0)),
            galley,
            color,
            badge: true,
        });
    }
    fn fraction(&self, x: f32, y: f32, top: &str, bottom: &str, width: f32) {
        self.text(pos2(x, y - 3.0), Align2::CENTER_BOTTOM, top, 17.0, INK);
        self.line(pos2(x - width / 2.0, y), pos2(x + width / 2.0, y), INK, 1.0);
        self.text(pos2(x, y + 3.0), Align2::CENTER_TOP, bottom, 17.0, INK);
    }
}

pub(super) fn sheet(ui: &mut egui::Ui, plan: &VelocityPlan, stage: &Stage, direction: f64) {
    let width = ui.available_width();
    let zoom = width / 960.0;
    let (page, _) = ui.allocate_exact_size(vec2(width, 442.0 * zoom), egui::Sense::hover());
    let mut s = Sheet {
        p: ui.painter_at(page),
        origin: page.min,
        zoom,
        labels: RefCell::default(),
    };
    s.p.rect_filled(page, 0.0, Color32::WHITE);
    s.text(
        pos2(480.0, 7.0),
        Align2::CENTER_TOP,
        "Кинематическое исследование планетарного механизма",
        21.0,
        INK,
    );
    let title = match stage.layout {
        Layout::Simple => "Однорядный планетарный механизм",
        Layout::Mixed => "Двухрядный механизм со смешанным зацеплением",
        Layout::Internal => "Двухрядный механизм с двумя внутренними зацеплениями",
        Layout::External => "Двухрядный механизм с двумя внешними зацеплениями",
    };
    s.text(pos2(15.0, 37.0), Align2::LEFT_TOP, title, 17.0, WHEEL);
    s.line(pos2(15.0, 60.0), pos2(945.0, 60.0), WHEEL, 1.1);
    s.text(
        pos2(15.0, 69.0),
        Align2::LEFT_TOP,
        "D — МЦС сателлита",
        14.0,
        INK,
    );
    s.text(pos2(46.0, 90.0), Align2::LEFT_TOP, "vD = 0", 15.0, INK);

    let extent = plan
        .b
        .max(plan.d)
        .max(plan.c + 0.8 * f64::from(stage.teeth.planet.max(stage.second_planet())));
    let k = (131.0 / extent as f32).min(137.0 / plan.vb.abs().max(plan.vc.abs()) as f32);
    s.diagram(
        Rect::from_min_max(pos2(7.0, 108.0), pos2(208.0, 383.0)),
        |s| axial(s, plan, stage, direction, k),
    );
    dimensions(&s, plan, k);
    let (contacts, outlines) = s.diagram(
        Rect::from_min_max(pos2(277.0, 66.0), pos2(609.0, 383.0)),
        |s| front(s, plan, stage, direction, k),
    );
    s.text(
        pos2(92.0, 395.0),
        Align2::CENTER_CENTER,
        "Осевая схема",
        14.0,
        INK,
    );
    formulas(&s, plan, stage, direction);
    s.text(
        pos2(422.0, 395.0),
        Align2::CENTER_CENTER,
        "Делительные окружности и план скоростей",
        14.0,
        INK,
    );
    let teeth = stage
        .wheels()
        .map(|(index, z)| format!("z{index} = {z}"))
        .collect::<Vec<_>>()
        .join("    ");
    let diameters = stage
        .wheels()
        .map(|(_, z)| f(stage.module_mm * f64::from(z)))
        .collect::<Vec<_>>()
        .join(" / ");
    s.line(
        pos2(15.0, 412.0),
        pos2(945.0, 412.0),
        Color32::LIGHT_GRAY,
        1.0,
    );
    s.fit_line(
        pos2(15.0, 425.0),
        &format!(
            "m = {} мм     k = {}     {teeth}     d = m z = {diameters} мм     a = {} мм",
            f(stage.module_mm),
            stage.planets,
            f(stage.module_mm * f64::from(stage.span()) / 2.0)
        ),
        14.0,
        930.0,
        INK,
    );
    details::show(ui, &contacts, &outlines, k, zoom);
}

fn dimensions(s: &Sheet, p: &VelocityPlan, k: f32) {
    let center = pos2(422.0, 248.0);
    let mut radii = [("AB", p.b), ("AC", p.c), ("AD", p.d)];
    radii.sort_by(|a, b| a.1.total_cmp(&b.1));
    let witness = Color32::from_gray(170);
    // The datum and all three witnesses end on the same ordinates as the construction points.
    s.dash(pos2(221.0, center.y), center, witness);
    for (row, (name, radius)) in radii.into_iter().enumerate() {
        let x = 272.0 - 23.0 * row as f32;
        let y = center.y - radius as f32 * k;
        s.dash(pos2(x - 3.0, y), pos2(center.x, y), witness);
        let mid = pos2(x, (y + center.y) * 0.5);
        s.arrow(mid, pos2(x, y), DIM);
        s.arrow(mid, pos2(x, center.y), DIM);
        let galley = s.p.layout_no_wrap(
            format!("{name} = {} мм", f(radius)),
            FontId::proportional(12.0 * s.zoom),
            INK,
        );
        let length = galley.size().x / s.zoom;
        let label_y = if length + 10.0 < center.y - y {
            mid.y
        } else {
            center.y + 9.0 + length * 0.5
        };
        if label_y > center.y {
            s.line(
                pos2(x, center.y + 3.0),
                pos2(x, center.y + length + 10.0),
                witness,
                0.65,
            );
        }
        let at = s.at(pos2(x - 8.5, label_y));
        let size = galley.size();
        s.p.rect_filled(
            Rect::from_center_size(at, vec2(size.y, size.x)),
            0.0,
            Color32::WHITE,
        );
        let text = egui::epaint::TextShape::new(at - size * 0.5, galley, INK)
            .with_angle_and_anchor(-FRAC_PI_2, Align2::CENTER_CENTER);
        s.p.add(Shape::Text(text));
    }
}

fn axial(s: &Sheet, p: &VelocityPlan, stage: &Stage, dir: f64, k: f32) {
    let y0 = 248.0;
    let y = |r: f64| y0 - r as f32 * k;
    let (yb, yc, yd) = (y(p.b), y(p.c), y(p.d));
    let simple = stage.layout == Layout::Simple;
    let (x1, x2) = match stage.layout {
        Layout::Simple => (85.0, 85.0),
        Layout::External => (118.0, 82.0),
        _ => (85.0, 117.0),
    };
    let label = |at, offset, name| s.note(at, at + offset, Align2::LEFT_CENTER, name, 13.0, INK);
    s.dash(pos2(11.0, y0), pos2(184.0, y0), DIM);
    // Axial projection of the two gear planes and the rigid planet block.
    let first_web = if stage.layout.first_internal() {
        56.0
    } else {
        x1
    };
    let fixed_web = if simple {
        55.0
    } else if stage.layout.last_internal() {
        138.0
    } else {
        x2
    };
    s.line(pos2(12.0, y0), pos2(first_web, y0), WHEEL, 1.7);
    for (plane, web, r, color) in [(x1, first_web, p.b, WHEEL), (x2, fixed_web, p.d, FIXED)] {
        if color == FIXED {
            // The through shaft passes through the bore of the grounded member.
            for side in [-1.0, 1.0] {
                s.line(
                    pos2(web, y(side * r)),
                    pos2(web, y0 - side as f32 * 6.0),
                    color,
                    1.5,
                );
            }
        } else {
            s.line(pos2(web, y(r)), pos2(web, y(-r)), color, 1.5);
        }
        for level in [y(r), y(-r)] {
            if web != plane {
                s.line(pos2(web, level), pos2(plane, level), color, 1.5);
                s.line(
                    pos2(plane, level - 3.0),
                    pos2(plane, level + 3.0),
                    color,
                    1.25,
                );
            } else {
                s.line(
                    pos2(plane - 4.0, level),
                    pos2(plane + 4.0, level),
                    color,
                    1.4,
                );
            }
        }
    }
    for side in [1.0, -1.0]
        .into_iter()
        .take(if stage.planets % 2 == 0 { 2 } else { 1 })
    {
        let pin = side * p.c;
        let yp = y(pin);
        for (x, r) in [(x1, (p.b - p.c).abs()), (x2, (p.d - p.c).abs())]
            .into_iter()
            .take(if simple { 1 } else { 2 })
        {
            let top = y(pin + r);
            let bottom = y(pin - r);
            s.line(pos2(x, top), pos2(x, yp - 3.5), PLANET, 1.6);
            s.line(pos2(x, yp + 3.5), pos2(x, bottom), PLANET, 1.6);
            for level in [top, bottom] {
                s.line(pos2(x - 5.0, level), pos2(x + 5.0, level), PLANET, 1.4);
            }
        }
        s.line(pos2(x1.min(x2) - 6.0, yp), pos2(152.0, yp), CARRIER, 1.6);
        s.line(pos2(152.0, yp), pos2(152.0, y0), CARRIER, 1.6);
        for yy in [yp - 3.5, yp + 3.5] {
            s.line(
                pos2(x1.min(x2) - if simple { 6.0 } else { 0.0 }, yy),
                pos2(x1.max(x2) + if simple { 6.0 } else { 0.0 }, yy),
                PLANET,
                1.5,
            );
        }
    }
    s.line(pos2(152.0, y0), pos2(198.0, y0), CARRIER, 1.7);
    let mount = if stage.layout == Layout::External {
        56.0
    } else {
        fixed_web
    };
    for sign in [-1.0, 1.0] {
        let level = y0 + sign * 6.0;
        s.line(pos2(fixed_web, level), pos2(mount, level), FIXED, 1.4);
        s.line(
            pos2(mount, level),
            pos2(mount, level + sign * 9.0),
            DIM,
            1.0,
        );
        for j in 0..3 {
            let y = level + sign * (1.0 + j as f32 * 3.0);
            s.line(pos2(mount, y), pos2(mount - 3.0, y + sign * 2.0), DIM, 0.8);
        }
    }
    let far = if simple { "z₃" } else { "z₄" };
    label(pos2(x1, y(-p.b)), vec2(4.0, -7.0), "z₁");
    label(pos2(x1, yc - (yc - yb).abs()), vec2(-19.0, -10.0), "z₂");
    if !simple {
        label(pos2(x2, yc + (yc - yd).abs()), vec2(5.0, 7.0), "z₃");
    }
    label(pos2(x2, y(-p.d)), vec2(5.0, -7.0), far);
    for (at, name, offset) in [
        (pos2(x1, y0), "A", vec2(5.0, -9.0)),
        (pos2(x1, yb), "B", vec2(5.0, -9.0)),
        (pos2(x1.max(x2), yc), "C", vec2(7.0, -11.0)),
        (pos2(x2, yd), "D", vec2(6.0, -9.0)),
        (pos2(165.0, y0), "O", vec2(-7.0, 13.0)),
    ] {
        label(at, offset, name);
    }
    label(
        pos2(first_web, (y0 + y(-p.b)) * 0.5),
        vec2(-20.0, 16.0),
        "1",
    );
    label(pos2(x1, (yc + yb) * 0.5), vec2(-24.0, -10.0), "2");
    label(pos2(fixed_web, (y0 + y(-p.d)) * 0.5), vec2(15.0, 13.0), "3");
    label(pos2(152.0, (yc + y0) * 0.5), vec2(8.0, -7.0), "H");
    for (x, omega, name) in [(20.0, p.vb * dir, "ω₁"), (189.0, p.vc * dir, "ωH")] {
        let arc = |i: f32| {
            let a = (i * 1.6 - 0.8) * std::f32::consts::PI;
            pos2(
                x + 6.0 * a.sin() * omega.signum() as f32,
                y0 - 10.0 * a.cos(),
            )
        };
        for i in 0..14 {
            s.line(arc(i as f32 / 14.0), arc((i + 1) as f32 / 14.0), DIM, 1.0);
        }
        s.arrow(arc(0.82), arc(1.0), DIM);
        label(pos2(x, y0 - 10.0), vec2(-8.0, -10.0), name);
    }
    for x in [42.0, 168.0] {
        for side in [-1.0, 1.0] {
            let level = y0 + side * 4.5;
            s.line(pos2(x - 8.0, level), pos2(x + 8.0, level), DIM, 1.05);
            for j in 0..4 {
                let xx = x - 7.0 + j as f32 * 4.0;
                s.line(
                    pos2(xx, level),
                    pos2(xx + 2.5, level + side * 2.5),
                    DIM,
                    0.8,
                );
            }
        }
    }
    // Dimension the carrier offset between the shaft centreline and the planet pin.
    let dimension_x = 207.0;
    for (start, yy) in [(156.0, yc), (201.0, y0)] {
        s.line(pos2(start, yy), pos2(dimension_x + 3.0, yy), DIM, 0.8);
    }
    let mid = pos2(dimension_x, (y0 + yc) * 0.5);
    s.arrow(mid, pos2(dimension_x, yc), DIM);
    s.arrow(mid, pos2(dimension_x, y0), DIM);
    s.note(
        mid,
        mid - vec2(4.0, 0.0),
        Align2::RIGHT_CENTER,
        "a",
        14.0,
        INK,
    );
}

fn front(
    s: &Sheet,
    p: &VelocityPlan,
    stage: &Stage,
    dir: f64,
    k: f32,
) -> [(&'static str, Pos2); 7] {
    let o = pos2(422.0, 248.0);
    let pt = |v: f64, r: f64| o + vec2(v as f32 * k, -(r as f32) * k);
    let (b, c, d) = (pt(0.0, p.b), pt(0.0, p.c), pt(0.0, p.d));
    let (vb, vc) = (dir * p.vb, dir * p.vc);
    let (bp, cp) = (pt(vb, p.b), pt(vc, p.c));
    let (extra, extra_label) = if p.compare_at_c {
        (pt(vb * p.c / p.b, p.c), "C''")
    } else {
        (pt(vc * p.b / p.c, p.b), "B''")
    };
    let orbit = p.c as f32 * k;
    s.outline(Outline::Circle(o, orbit), WHEEL.gamma_multiply(0.65));
    let orbit_points: Vec<_> = (0..=100)
        .map(|i| s.at(o + Vec2::angled(TAU * i as f32 / 100.0) * orbit))
        .collect();
    s.p.add(Shape::dashed_line(
        &orbit_points,
        Stroke::new(0.85 * s.zoom, WHEEL.gamma_multiply(0.65)),
        5.0 * s.zoom,
        4.0 * s.zoom,
    ));
    s.circle(o, p.b as f32 * k, WHEEL);
    s.circle(o, p.d as f32 * k, FIXED);
    for i in 0..stage.planets {
        let direction = Vec2::angled(-FRAC_PI_2 + TAU * i as f32 / stage.planets as f32);
        let pin = o + direction * orbit;
        s.line(o, pin, CARRIER, 1.35);
        if i == stage.planets - 1 {
            let arm = o.lerp(pin, 0.56);
            s.note(
                arm,
                arm + vec2(-9.0, -8.0),
                Align2::CENTER_CENTER,
                "H",
                13.0,
                CARRIER,
            );
        }
        s.circle(pin, (p.b - p.c).abs() as f32 * k, PLANET);
        if stage.layout != Layout::Simple {
            s.circle(pin, (p.d - p.c).abs() as f32 * k, PLANET);
        }
        s.circle(pin, 2.7, CARRIER);
        if i > 0 && i < 3 && stage.planets <= 5 {
            s.note(
                pin,
                pin + vec2(5.0, 12.0),
                Align2::LEFT_CENTER,
                if i == 1 { "2'" } else { "2''" },
                12.0,
                PLANET,
            );
        }
    }
    let fixed_radius = p.d as f32 * k;
    for i in -4..=4 {
        let radial = Vec2::angled(FRAC_PI_2 + i as f32 * 0.039);
        let on = o + radial * fixed_radius;
        s.line(on, on + vec2(-3.3, 4.0), DIM, 0.85);
    }
    let member = |r: f64, angle: f32, label: &str, color| {
        let v = Vec2::angled(angle);
        let at = o + v * (r as f32 * k);
        s.line(at, at + v * 12.0, color, 0.9);
        s.note(at, at + v * 21.0, Align2::CENTER_CENTER, label, 14.0, INK);
    };
    member(p.b, 2.83, "1 · z₁", WHEEL);
    member(
        p.d,
        2.10,
        if stage.layout == Layout::Simple {
            "3 · z₃"
        } else {
            "3 · z₄"
        },
        FIXED,
    );
    let rim = c + Vec2::angled(-0.74) * ((p.b - p.c).abs() as f32 * k);
    let legend = if stage.layout == Layout::Simple {
        "2 · z₂"
    } else {
        "2 · z₂, z₃"
    };
    let left_rim = pos2(2.0 * c.x - rim.x, rim.y);
    s.line(left_rim, left_rim + vec2(-16.0, -7.0), PLANET, 0.9);
    s.note(
        left_rim,
        left_rim + vec2(-17.0, -7.0),
        Align2::RIGHT_CENTER,
        legend,
        13.0,
        PLANET,
    );
    s.dash(pos2(208.0, c.y), pos2(220.0, c.y), DIM.gamma_multiply(0.64));
    s.arrow(o, pos2(o.x, 80.0), AXIS);
    s.arrow(o, pos2(587.0, o.y), AXIS);
    s.text(pos2(o.x + 6.0, 82.0), Align2::LEFT_CENTER, "r", 16.0, INK);
    s.text(pos2(590.0, o.y), Align2::LEFT_CENTER, "v", 16.0, INK);
    s.circle(o, 3.8, INK);
    for x in [-7.0, 7.0] {
        s.line(o + vec2(0.0, 3.5), o + vec2(x, 12.0), INK, 1.05);
    }
    s.line(o + vec2(-9.0, 12.0), o + vec2(9.0, 12.0), INK, 1.05);
    for x in [-6.0, -2.0, 2.0, 6.0] {
        s.line(o + vec2(x, 12.0), o + vec2(x - 2.0, 15.0), INK, 0.9);
    }
    s.text(o + vec2(-19.0, 19.0), Align2::CENTER_CENTER, "O", 13.0, INK);

    let planet_slope = (vc / (p.c - p.d)) as f32;
    s.line(
        d,
        d + vec2(planet_slope, -1.0).normalized() * 28.0,
        PLANET,
        1.1,
    );
    let slopes = [
        ((vb / p.b) as f32, o, WHEEL, "1"),
        ((vc / p.c) as f32, o, CARRIER, "H"),
        (planet_slope, d, PLANET, "2"),
    ];
    for (slope, origin, color, link) in slopes {
        let mut v = vec2(slope, -1.0).normalized();
        let (first, last) = match link {
            "1" => (o, bp),
            "H" => (o, cp),
            _ => (bp, cp),
        };
        if link == "2" {
            s.line(d, first, color, 1.55);
            s.line(d, last, color, 1.55);
        } else {
            s.line(first, last, color, 1.55);
        }
        // Continue the ray towards its link badge, beyond the furthest contact.
        let mut end = last;
        if link == "2" {
            end = if first.distance_sq(d) > last.distance_sq(d) {
                first
            } else {
                last
            };
            v = (end - origin).normalized();
        }
        // Put the link badge outside the gear envelope, along the actual velocity ray.
        let relative = end - o;
        let along = relative.dot(v);
        let disc = 148.0_f32.powi(2) - relative.length_sq() + along * along;
        let travel = (disc.max(0.0).sqrt() - along).max(16.0);
        let endpoint = end + v * travel;
        s.line(end, endpoint, color, 1.1);
        s.bubble(endpoint, link, color);
    }
    let a1 = (vb / p.b).atan() as f32;
    let ah = (vc / p.c).atan() as f32;
    s.arc(o, 153.0, a1, WHEEL, "ψ₁", vec2(11.0, -6.0));
    s.arc(o, 139.0, ah, CARRIER, "ψH", vec2(-10.0, -5.0));
    s.arc(
        d,
        25.0,
        planet_slope.atan(),
        PLANET,
        "ψ₂",
        vec2(-10.0, -6.0),
    );
    s.arrow(b, bp, WHEEL);
    s.arrow(c, cp, CARRIER);
    s.dash(if p.compare_at_c { c } else { b }, extra, DIM);
    for (at, label, offset) in [
        (o, "A", vec2(8.0, -8.0)),
        (c, "C", vec2(-12.0, 4.0)),
        (
            b,
            "B",
            vec2(
                -11.0,
                if (b - d).length() < 16.0 && b.y > d.y {
                    10.0
                } else {
                    -6.0
                },
            ),
        ),
        (
            d,
            "D",
            vec2(
                -11.0,
                if (b - d).length() < 16.0 && b.y < d.y {
                    10.0
                } else {
                    -8.0
                },
            ),
        ),
        (bp, "B'", vec2(8.0, 8.0)),
        (cp, "C'", vec2(10.0, -7.0)),
        (extra, extra_label, vec2(5.0, 12.0)),
    ] {
        s.dot(at, INK);
        s.note(at, at + offset, Align2::CENTER_CENTER, label, 13.0, INK);
    }
    for (from, to, label) in [(b, bp, "vB"), (c, cp, "vC")] {
        s.note(
            from.lerp(to, 0.57),
            from.lerp(to, 0.57) - vec2(0.0, 6.0),
            Align2::CENTER_BOTTOM,
            label,
            13.0,
            INK,
        );
    }
    [
        ("A", o),
        ("B", b),
        ("C", c),
        ("D", d),
        ("B'", bp),
        ("C'", cp),
        (extra_label, extra),
    ]
}

fn formulas(s: &Sheet, p: &VelocityPlan, stage: &Stage, dir: f64) {
    let [(num, v1), (den, v2)] = p.segments();
    let (input, output) = if p.carrier_input {
        ("H", "₁")
    } else {
        ("₁", "H")
    };
    s.text(
        pos2(624.0, 76.0),
        Align2::LEFT_TOP,
        "Метод Л. П. Смирнова",
        17.0,
        INK,
    );
    let frame = Rect::from_two_pos(s.at(pos2(614.0, 104.0)), s.at(pos2(947.0, 167.0)));
    s.p.rect_stroke(
        frame,
        6.0,
        Stroke::new(1.4 * s.zoom, FIXED),
        StrokeKind::Inside,
    );
    s.text(pos2(626.0, 136.0), Align2::LEFT_CENTER, "u", 24.0, INK);
    s.text(pos2(642.0, 128.0), Align2::LEFT_CENTER, "(3)", 12.0, INK);
    s.text(
        pos2(642.0, 146.0),
        Align2::LEFT_CENTER,
        if p.carrier_input { "H1" } else { "1H" },
        12.0,
        INK,
    );
    for x in [677.0, 751.0, 844.0] {
        s.text(pos2(x, 135.0), Align2::CENTER_CENTER, "=", 20.0, INK);
    }
    s.fraction(
        715.0,
        135.0,
        &format!("ω{input}"),
        &format!("ω{output}"),
        43.0,
    );
    s.fraction(
        798.0,
        135.0,
        &format!("tg ψ{input}"),
        &format!("tg ψ{output}"),
        58.0,
    );
    s.fraction(890.0, 135.0, num, den, 56.0);
    let mut y = 189.0;
    for (symbol, top, bot, val, r) in [
        (
            "tg ψ₁",
            "BB'",
            if p.compare_at_c {
                "AB = CC'' / AC"
            } else {
                "AB"
            },
            dir * p.vb,
            p.b,
        ),
        (
            "tg ψH",
            "CC'",
            if p.compare_at_c {
                "AC"
            } else {
                "AC = BB'' / AB"
            },
            dir * p.vc,
            p.c,
        ),
    ] {
        s.text(
            pos2(624.0, y),
            Align2::LEFT_CENTER,
            &format!("{symbol} = {top} / {bot}"),
            16.0,
            INK,
        );
        s.text(
            pos2(644.0, y + 23.0),
            Align2::LEFT_CENTER,
            &format!("= {} / {} ≈ {}", f(val), f(r), f(val / r)),
            15.0,
            INK,
        );
        y += 50.0;
    }
    let projection = if p.compare_at_c {
        format!(
            "CC'' = {} × {} / {} ≈ {} мм",
            f(dir * p.vb),
            f(p.c),
            f(p.b),
            f(dir * p.vb * p.c / p.b)
        )
    } else {
        format!(
            "BB'' = {} × {} / {} ≈ {} мм",
            f(dir * p.vc),
            f(p.b),
            f(p.c),
            f(dir * p.vc * p.b / p.c)
        )
    };
    s.fit_line(pos2(624.0, 289.0), &projection, 15.0, 318.0, INK);
    s.text(
        pos2(624.0, 309.0),
        Align2::LEFT_CENTER,
        &format!("u{input}{output} = {num} / {den}"),
        18.0,
        WHEEL,
    );
    s.text(
        pos2(624.0, 335.0),
        Align2::LEFT_CENTER,
        &format!("= {} / {} ≈ {}", f(dir * v1), f(dir * v2), f(p.ratio())),
        18.0,
        INK,
    );
    s.text(
        pos2(624.0, 366.0),
        Align2::LEFT_CENTER,
        "Длины отрезков на плане, мм",
        13.0,
        DIM,
    );
    if let Some(willis) = stage.ratio() {
        s.text(
            pos2(624.0, 392.0),
            Align2::LEFT_CENTER,
            &format!("По Виллису   u = {}", f(willis)),
            15.0,
            INK,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sheet_keeps_labels_separate_at_both_window_sizes_and_rotation_directions() {
        let ctx = egui::Context::default();
        for layout in Layout::ALL {
            for carrier_input in [false, true] {
                let mut stage = Stage::example(layout);
                stage.carrier_input = carrier_input;
                let plan = VelocityPlan::new(&stage).unwrap();
                for dir in [-1.0, 1.0] {
                    for width in [782.0, 1116.0] {
                        let input = egui::RawInput {
                            screen_rect: Some(Rect::from_min_size(
                                Pos2::ZERO,
                                vec2(width + 20.0, 1100.0),
                            )),
                            ..Default::default()
                        };
                        let mut output = ctx.run_ui(input, |ui| {
                            ui.set_width(width);
                            sheet(ui, &plan, &stage, dir);
                        });
                        output.textures_delta.clear();
                        let mut text = Vec::new();
                        for item in &output.shapes {
                            if let Shape::Text(glyph) = &item.shape {
                                let rect = glyph.visual_bounding_rect();
                                let name = glyph.galley.text();
                                for &(prev, other) in &text {
                                    assert!(
                                        !rect.shrink(0.35).intersects(other),
                                        "{prev:?} overlaps {name:?} on {}, input carrier={carrier_input} direction={dir} width={width}",
                                        layout.name()
                                    );
                                }
                                text.push((name, rect));
                            }
                        }
                        for required in ["B", "C", "D", "B'", "C'", "ψ₁", "ψ₂", "ψH", "ω₁", "ωH"]
                        {
                            assert!(
                                text.iter().any(|(t, _)| *t == required),
                                "missing {required}"
                            );
                        }
                        if matches!(layout, Layout::Internal | Layout::External) {
                            assert!(text.iter().any(|(t, _)| t.starts_with("Увеличенный узел")));
                        }
                    }
                }
            }
        }
    }
}
