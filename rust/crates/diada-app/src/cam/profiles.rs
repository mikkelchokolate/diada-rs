use super::sheet::{Scale, Sheet};
use super::*;
use egui::{Pos2, Vec2};
use std::f64::consts::{PI, TAU};

const GUIDE: Color32 = Color32::from_rgb(122, 169, 205);
const ROLLER: Color32 = Color32::from_rgb(213, 134, 91);

fn spring(s: &mut Sheet, start: Pos2, end: Pos2) {
    let dir = (end - start).normalized();
    let mut pts = vec![start];
    for i in 0..=10 {
        let v = if i == 0 || i == 10 {
            0.
        } else if i % 2 == 0 {
            4.5
        } else {
            -4.5
        };
        pts.push(start.lerp(end, 0.12 + i as f32 * 0.076) + dir.rot90() * v);
    }
    pts.push(end);
    s.path(pts, Stroke::new(1.05, MUTED), false);
    s.line(
        end - dir.rot90() * 10.,
        end + dir.rot90() * 10.,
        Stroke::new(1.35, INK),
    );
    for i in -1..=1 {
        let p = end + dir.rot90() * (i as f32 * 6.);
        s.line(p, p + dir * 4. - dir.rot90() * 3., Stroke::new(0.9, MUTED));
    }
}

fn construction_lines(s: &mut Sheet, spec: Spec, sol: &Solution, map: &Scale) {
    let l = sol.layout;
    let c = spec.cycle;
    let o = map.origin;
    let p = |v: Point| map.map(v);
    let len = |v: f64| map.k * v as f32;
    let r0 = len(l.r0);
    let start = l.position(0.);
    let side = -l.sign;
    let thin = Stroke::new(0.9, GUIDE);
    let base = Stroke::new(0.95, LIGHT);
    let roller = len(sol.roller);
    s.arc(o, r0, 0., TAU, base, false);
    s.arc(
        o,
        len(l.r0 - sol.roller).max(0.1),
        0.,
        TAU,
        Stroke::new(0.85, LIGHT),
        true,
    );
    if let Follower::Rocker { .. } = l.follower {
        s.arc(
            o,
            len(l.axis()),
            PI,
            side * c.work(),
            Stroke::new(1.15, GUIDE),
            false,
        );
    } else if l.axis().abs() > 0. {
        s.arc(o, len(l.axis().abs()), 0., TAU, base, true);
    }
    let mut labels = Vec::new();
    for (i, q) in c.stations().enumerate() {
        let angle = q * side;
        let m = c.at(q);
        let b = p(l.profile(q, m).pitch);
        let initial = p(start.rotate(angle));
        s.line(o, initial, base);
        let guide = match l.follower {
            Follower::Rocker { arm } => {
                let pivot = p(pt(-l.axis(), 0.).rotate(angle));
                s.line(pivot, initial, thin);
                if m.s > 0. {
                    s.arc(
                        pivot,
                        len(arm),
                        l.initial_angle() + angle,
                        m.s / arm,
                        Stroke::new(1.2, TEAL),
                        false,
                    );
                }
                s.dot(pivot, 1.95, BLUE);
                pivot
            }
            Follower::Translating { .. } => {
                let axis = pt(l.axis(), 0.).rotate(angle);
                let toward = p(axis);
                s.line(toward, initial, thin);
                s.line(initial, b, Stroke::new(1.25, TEAL));
                b
            }
        };
        s.dot(initial, 1.9, BLUE);
        if roller > 0. {
            s.arc(b, roller, 0., TAU, Stroke::new(0.95, ROLLER), true);
        }
        s.dot(b, 2.25, INK);
        if i > 0 && (TAU - q).abs() >= 1e-8 {
            labels.push((
                guide,
                (guide - o).normalized()
                    * (if matches!(l.follower, Follower::Rocker { .. }) {
                        14.
                    } else {
                        roller + 13.
                    }),
                i,
            ));
        }
    }
    let mut angle = start.angle();
    let ring = if spec.follower.swing(c.lift) > 0. {
        r0 * 0.56
    } else {
        r0 * 0.65
    };
    for (phase, symbol) in [
        (c.rise, "φу"),
        (c.dwell, "φдв"),
        (c.fall, "φс"),
        (360. - c.work().to_degrees(), "φбв"),
    ] {
        let arc = side * phase.to_radians();
        if arc.abs() > 1e-8 {
            let at = p(unit(angle) * (ring / map.k) as f64);
            s.line(o, at, base);
            s.arc(o, ring, angle, arc, Stroke::new(0.95, MUTED), false);
            if arc.abs() * ring as f64 > 32. {
                let v = Vec2::angled(-(angle + arc / 2.) as f32);
                s.note(o + v * ring, v * 12., symbol, MUTED);
            }
        }
        angle += arc;
    }
    for (point, offset, i) in labels {
        s.note(point, offset, i.to_string(), BLUE);
    }
    let a = start.angle() + l.sign * (TAU - c.work()) * 0.48;
    for (r, angle, symbol) in [(l.r0, a - 0.24, "r₀"), (l.r0 - sol.roller, a + 0.29, "R₀")] {
        if r <= 0. || (symbol == "R₀" && roller == 0.) {
            continue;
        }
        let v = Vec2::angled(-angle as f32);
        let b = o + v * len(r);
        s.arrow(o, b, Stroke::new(1.05, MUTED));
        s.note(b.lerp(o, 0.28), v.rot90() * 11., symbol, INK);
    }
}

fn rotation(s: &mut Sheet, o: Pos2, r: f32, sign: f64) {
    let start = if sign > 0. { PI * 1.08 } else { PI * 1.92 };
    let angle = sign * PI * 0.65;
    let stroke = Stroke::new(1.8, TEAL);
    let p = |a: f64| o + Vec2::angled(-a as f32) * r;
    let end = p(start + angle);
    let tangent = (end - o).normalized().rot90() * sign as f32;
    s.arc(o, r, start, angle - sign * (5. / r as f64), stroke, false);
    s.arrow(end - tangent * 9., end, stroke);
    s.note(p(start + angle / 2.), vec2(0., 15.), "ω₁", TEAL);
}

pub(super) fn mechanism(
    s: &mut Sheet,
    spec: Spec,
    sol: &Solution,
    q: f64,
    build: bool,
    reverse: bool,
) -> f32 {
    let c = spec.cycle;
    let l = sol.layout;
    let r = l.position(c.lift).len();
    let axis = l.axis();
    let rocker = matches!(l.follower, Follower::Rocker { .. });
    let extent = r + sol.roller;
    let mut samples = c.samples(720);
    samples.dedup_by(|a, b| a.0 == b.0);
    let half = pt(sol.roller, sol.roller);
    let mut bounds = if build {
        let mut points = vec![pt(-l.r0, -l.r0), pt(l.r0, l.r0)];
        points.extend(samples.iter().map(|&(a, m)| l.profile(a, m).pitch));
        for a in c.stations() {
            let pos = l.profile(a, c.at(a)).pitch;
            points.extend([pos - half, pos + half]);
        }
        points
    } else {
        let mut points = vec![pt(-r, -r), pt(r, r)];
        for i in 0..=24 {
            let pos = l.position(c.lift * i as f64 / 24.);
            points.extend([pos - half, pos + half]);
        }
        points
    };
    if rocker {
        bounds.push(pt(-axis, 0.));
        if build {
            for i in 0..=120 {
                bounds.push(pt(-axis, 0.).rotate(-l.sign * c.work() * i as f64 / 120.));
            }
        }
    } else {
        bounds.push(pt(axis, extent + r * 0.52));
    }
    let margins = if build {
        vec2(39., 37.)
    } else {
        vec2(36., 46.)
    };
    let map = Scale::fit(s.rect.shrink2(margins), bounds, s.paper.then_some(6.));
    let o = map.origin;
    let p = |v: Point| map.map(v);
    let len = |v: f64| map.k * v as f32;
    let roller = len(sol.roller);
    let base = len(l.r0);
    let q0 = if build { 0. } else { q };
    let b = p(l.position(c.at(q0).s));
    let m = c.at(q);
    let f = l.profile(q, m);
    let mech_angle = if build { 0. } else { l.sign * q };
    let marker = p(f.pitch.rotate(mech_angle));
    let contact = p(f.contact(l.sign, sol.roller).rotate(mech_angle));
    if build {
        construction_lines(s, spec, sol, &map);
    } else {
        s.arc(o, base, 0., TAU, Stroke::new(1., LIGHT), true);
        let rad = Vec2::angled(-(l.position(0.).angle() + mech_angle) as f32);
        s.path(vec![o, o + rad * base], Stroke::new(1.05, MUTED), true);
        let a = rad * len(l.r0 - sol.roller) * 0.78;
        s.dot(o + a, 2.6, TEAL);
    }
    let mut pitch = Vec::with_capacity(721);
    let mut actual = Vec::with_capacity(721);
    let can_draw = sol.can_draw_contact(spec);
    for (a, m) in samples {
        let curve = l.profile(a, m);
        pitch.push(p(curve.pitch.rotate(mech_angle)));
        if can_draw && roller > 0. {
            actual.push(p(curve.contact(l.sign, sol.roller).rotate(mech_angle)));
        }
    }
    s.path(
        pitch,
        Stroke::new(if roller > 0. { 1.7 } else { 2.6 }, PURPLE),
        false,
    );
    s.path(actual, Stroke::new(2.5, INK), false);
    let ink = Stroke::new(2.15, INK);
    if rocker {
        let pivot = p(pt(-axis, 0.));
        let arm = pivot.lerp(b, 0.22);
        let foot = pivot + vec2((arm - pivot).x, 13.);
        if foot.y - arm.y > 16. {
            spring(s, arm, foot);
        }
        s.line(pivot, b, ink);
        s.support(pivot);
        s.note(pivot, vec2(-13., -16.), "O₂", INK);
        s.dimension(pivot, o, -34., "aw");
        s.note(pivot.lerp(b, 0.48), vec2(-6., -15.), "2", INK);
        if !build {
            s.arc(
                pivot,
                pivot.distance(b),
                l.initial_angle(),
                l.follower.swing(c.lift),
                Stroke::new(1.1, GUIDE),
                true,
            );
        }
    } else {
        let top = p(pt(axis, extent + r * 0.5));
        s.line(b, top, ink);
        for side in [-1., 1.] {
            let end = top + vec2(side * 6., 4.);
            s.line(end, end + vec2(0., 24.), Stroke::new(1.45, INK));
            for j in 0..=4 {
                let a = end + vec2(0., 6. * j as f32);
                s.line(a, a + vec2(5. * side, -3.), Stroke::new(0.9, INK));
            }
        }
        let offset = if axis >= 0. { 22. } else { -22. };
        let hook = b.lerp(top, 0.33);
        s.line(hook, hook + vec2(offset, 0.), Stroke::new(1., INK));
        spring(s, hook + vec2(offset, 0.), top + vec2(offset, 1.));
        if axis.abs() > 1e-6 {
            let foot = pos2(b.x, o.y);
            s.path(vec![b, foot], Stroke::new(1., MUTED), true);
            s.dimension(o, foot, -28. * axis.signum() as f32, "e");
        }
        s.note(top, vec2(-20., 12.), "2", INK);
    }
    s.support(o);
    s.note(o, vec2(-18., -13.), "O₁", INK);
    if roller > 0. {
        s.circle(b, roller, Color32::WHITE, Stroke::new(2., TEAL));
        s.circle(
            b,
            roller.min(13.) * 0.42,
            Color32::WHITE,
            Stroke::new(1.4, INK),
        );
        s.note(b, vec2(roller + 13., -8.), "3", INK);
    } else {
        s.dot(b, 3.8, TEAL);
    }
    s.note(
        b,
        vec2(-11., -roller - 12.),
        if build { "B₀" } else { "B" },
        INK,
    );
    if build && roller > 12. {
        let dir = Vec2::angled(-0.67);
        s.arrow(b, b + dir * roller, Stroke::new(1., TEAL));
        s.note(b + dir * (roller * 0.65), vec2(-5., -12.), "rр", TEAL);
    }
    if can_draw && roller > 0. {
        let dir = (marker - contact).normalized();
        s.path(
            vec![contact - dir * 15., marker + dir * 24.],
            Stroke::new(1.3, RED),
            true,
        );
        s.dot(contact, 3.5, RED);
        s.note(contact, dir * (-16.) + vec2(8., 0.), "K", RED);
        s.note(marker + dir * 24., dir * 11., "n", RED);
        if !build {
            let angle = l.initial_angle() + l.follower.swing(m.s);
            let u = vec2(-angle.sin() as f32, -angle.cos() as f32);
            s.arrow(b, b + u * (roller + 35.), Stroke::new(1.45, GREEN));
            let sweep = (u.y * dir.x - u.x * dir.y).atan2(u.dot(dir)) as f64;
            s.arc(
                b,
                roller + 10.,
                -u.angle() as f64,
                sweep,
                Stroke::new(1., GREEN),
                false,
            );
            s.note(b + u * (roller + 35.), u * 12., "τ", GREEN);
        }
    }
    if build && can_draw && roller > 0. {
        for (f, label, dir, color) in [(0.30, "ЦПК", 1., PURPLE), (0.66, "КПК", -1., INK)] {
            let angle = c.work() + (TAU - c.work()) * f;
            let curve = l.profile(angle, c.at(angle));
            let at = p(if dir > 0. {
                curve.pitch
            } else {
                curve.contact(l.sign, sol.roller)
            });
            s.note(at, (at - o).normalized() * (dir * 28.), label, color);
        }
    }
    if !build {
        rotation(s, o, len(r) + 11., if reverse { -l.sign } else { l.sign });
    }
    s.labels();
    map.k
}

pub(super) fn view(
    ui: &mut Ui,
    spec: Spec,
    sol: &Solution,
    q: f64,
    build: &mut bool,
    reverse: bool,
) {
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(build, true, "Обращение движения");
        ui.selectable_value(build, false, "Движение механизма");
        ui.separator();
        ui.colored_label(PURPLE, "ЦПК")
            .on_hover_text("Центровой профиль кулачка");
        if sol.can_draw_contact(spec) {
            ui.colored_label(INK, "КПК")
                .on_hover_text("Конструктивный профиль кулачка");
        }
    });
    diagrams::sizes(ui, spec, sol);
    let m = spec.cycle.at(q);
    let f = sol.layout.profile(q, m);
    let k = f.contact(spec.sign(), sol.roller);
    ui.horizontal_wrapped(|ui| {
        ui.colored_label(
            PURPLE,
            format!("P ({}, {}) мм", num(f.pitch.x), num(f.pitch.y)),
        );
        if sol.can_draw_contact(spec) {
            ui.label(format!("K ({}, {}) мм", num(k.x), num(k.y)));
        }
        ui.colored_label(TEAL, format!("ρmin = {} мм", num(sol.rho)));
    });
    ui.separator();
    let mut sheet = Sheet::new(ui, ui.available_rect_before_wrap());
    mechanism(&mut sheet, spec, sol, q, *build, reverse);
}
