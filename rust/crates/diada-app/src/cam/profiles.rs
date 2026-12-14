use super::sheet::{Scale, Sheet};
use super::*;
use egui::{Pos2, Vec2};
use std::f64::consts::{PI, TAU};

const GUIDE: Color32 = Color32::from_rgb(122, 169, 205);
const ROLLER: Color32 = Color32::from_rgb(213, 134, 91);

fn rocker_spring(pivot: Pos2, rest: Pos2, raised: Pos2, b: Pos2) -> (Pos2, Pos2) {
    let (a, z) = (rest - pivot, raised - pivot);
    // A vertical spring cannot meet the arm on both sides of the vertical.
    let along = if a.x.min(z.x) > a.length() * 0.35 {
        Vec2::X
    } else {
        (a + z).normalized()
    };
    let normal = along.rot90();
    let reach = (a.dot(along) * 0.22).min(z.dot(along) * 0.55);
    let at = |arm: Vec2| reach * arm.dot(normal) / arm.dot(along);
    let base = pivot + along * reach;
    let foot = base + normal * (at(a) - 18.).min(-13.);
    (base + normal * at(b - pivot), foot)
}

fn translating_spring(b: Pos2, top: Pos2, roller: f32, axis: f64) -> (Pos2, Pos2) {
    let offset = if axis >= 0. { 22. } else { -22. };
    (b + vec2(offset, -roller - 8.), top + vec2(offset, 1.))
}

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

fn phase_angles(s: &mut Sheet, c: Cycle, map: &Scale, radius: f32, start: f64, sign: f64) {
    let o = map.origin;
    let base = Stroke::new(1.05, MUTED);
    let inner = radius * 0.53;
    let outer = (inner + (radius * 0.17).clamp(16., 44.)).min(radius * 0.88);
    let mut angle = start;
    let mut dimension = |a: f64, sweep: f64, r: f32, name: &str| {
        if sweep.abs() < 1e-9 {
            return;
        }
        let u = Vec2::angled(-(a + sweep * 0.5) as f32);
        let b = o + u * r;
        let outside = if sweep.abs() * f64::from(r) > 44. {
            14.
        } else {
            30.
        };
        if r > 5. {
            s.arc_dimension(o, r, a, sweep, base, true);
        }
        s.note(b, u * outside, name, INK);
    };
    for (degrees, symbol) in [(c.rise, "φу"), (c.dwell, "φдв"), (c.fall, "φс")] {
        let arc = sign * degrees.to_radians();
        dimension(angle, arc, inner, symbol);
        angle += arc;
    }
    dimension(start, sign * c.work(), outer, "φр");
    let ray = |a: f64| o + Vec2::angled(-a as f32) * radius;
    for a in [start, angle] {
        s.line(o, ray(a), Stroke::new(1.15, MUTED));
    }
}

fn rotation_marks(s: &mut Sheet, spec: Spec, o: Pos2, r: f32, initial: f64) {
    let rocker = spec.follower.swing(spec.cycle.lift) > 0.;
    let sense = spec.sign();
    let radius = r + if rocker { 19. } else { 23. };
    let width = (65. / radius as f64).clamp(0.08, 0.37);
    for returning in [false, true] {
        if returning && !spec.reversible {
            continue;
        }
        let sign = if returning { -sense } else { sense };
        let phase = if rocker {
            let from = if returning { 0.72 } else { 0.27 };
            PI - sense * from
        } else {
            initial + sense * if returning { 0.95 } else { 2.13 }
        };
        let r = |a: f64| Vec2::angled(-(a + phase) as f32);
        let mid = o + r(0.) * radius;
        let half = sign * width * 0.5;
        if [-half, 0., half]
            .into_iter()
            .all(|a| s.rect.shrink(5.).contains(o + r(a) * radius))
        {
            s.arc_dimension(
                o,
                radius,
                phase - half,
                2. * half,
                Stroke::new(1.4, TEAL),
                false,
            );
            s.note(
                mid,
                r(0.) * 19.,
                if returning {
                    "ω₁рев"
                } else {
                    "ω₁осн"
                },
                TEAL,
            );
        } else {
            let place = s.rect.shrink(27.).clamp(mid);
            s.rotation_label(
                place,
                sign < 0.,
                if returning {
                    "ω₁рев"
                } else {
                    "ω₁осн"
                },
            );
        }
    }
}

fn indexed(index: usize, upper: bool) -> String {
    let digits = if upper {
        "⁰¹²³⁴⁵⁶⁷⁸⁹"
    } else {
        "₀₁₂₃₄₅₆₇₈₉"
    };
    index
        .to_string()
        .chars()
        .filter_map(|ch| digits.chars().nth(ch.to_digit(10)? as usize))
        .collect()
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
    let thin = Stroke::new(1.1, GUIDE);
    let base = Stroke::new(
        1.05,
        if s.paper {
            Color32::from_rgb(144, 162, 177)
        } else {
            LIGHT
        },
    );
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
    let last = c.stations().count() - 1;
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
        s.dot(initial, 2.25, BLUE);
        if i == last && matches!(l.follower, Follower::Rocker { .. }) {
            s.note(
                b,
                (b - o).normalized() * 17.,
                format!("B{}", indexed(i, false)),
                INK,
            );
        }
        if roller > 0. && i > 0 && (TAU - q).abs() >= 1e-8 {
            s.arc(b, roller, 0., TAU, Stroke::new(1.1, ROLLER), true);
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
    let angle = start.angle();
    phase_angles(s, c, map, r0, angle, side);
    rotation_marks(
        s,
        spec,
        o,
        if matches!(l.follower, Follower::Rocker { .. }) {
            len(l.axis())
        } else {
            r0
        },
        angle,
    );
    for (point, offset, i) in labels {
        let label = if i == last && matches!(l.follower, Follower::Rocker { .. }) {
            format!("O₂{}", indexed(i, true))
        } else if i == last {
            format!("B{}", indexed(i, false))
        } else {
            i.to_string()
        };
        s.note(point, offset, label, BLUE);
    }
    let near = TAU - c.work();
    let free = if near < 0.75 { PI * 0.8 } else { near };
    for (r, t, symbol) in [(l.r0, 0.25, "r₀"), (l.r0 - sol.roller, 0.79, "R₀")] {
        if r <= 0. || (symbol == "R₀" && roller == 0.) {
            continue;
        }
        let ray = Vec2::angled(-(angle + l.sign * free * t) as f32);
        let b = o + ray * len(r);
        s.arrow(o, b, Stroke::new(1.15, MUTED));
        s.note(b.lerp(o, 0.32), ray.rot90() * 13., symbol, INK);
    }
}

fn rotation(s: &mut Sheet, o: Pos2, r: f32, sign: f64) {
    let start = if sign > 0. { PI * 1.08 } else { PI * 1.92 };
    let angle = sign * PI * 0.65;
    let stroke = Stroke::new(1.8, TEAL);
    let p = |a: f64| o + Vec2::angled(-a as f32) * r;
    s.arc_dimension(o, r, start, angle, stroke, false);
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
        let (seat, foot) = rocker_spring(pivot, p(l.position(0.)), p(l.position(c.lift)), b);
        spring(s, seat, foot);
        s.line(pivot, b, ink);
        s.support(pivot);
        s.note(
            pivot,
            vec2(-13., -16.),
            if build { "O₂⁰" } else { "O₂" },
            INK,
        );
        if build {
            s.callout(pivot, vec2(-25., 19.), "0", INK);
            s.note(pivot, vec2(-21., -36.), "O₂¹В", INK);
            s.note(pivot.lerp(b, 0.25), vec2(-8., -16.), "lт", INK);
        }
        s.dimension(pivot, o, if build { -52. } else { -34. }, "aw");
        if build {
            s.callout(pivot.lerp(b, 0.48), vec2(34., 38.), "2", INK);
        } else {
            s.note(pivot.lerp(b, 0.48), vec2(-6., -15.), "2", INK);
        }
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
        let mut top = p(pt(axis, extent + r * 0.5));
        top.y = top.y.min(p(l.position(c.lift)).y - roller - 41.);
        s.line(b, top, ink);
        for side in [-1., 1.] {
            let end = top + vec2(side * 6., 4.);
            s.line(end, end + vec2(0., 24.), Stroke::new(1.45, INK));
            for j in 0..=4 {
                let a = end + vec2(0., 6. * j as f32);
                s.line(a, a + vec2(5. * side, -3.), Stroke::new(0.9, INK));
            }
        }
        let (seat, foot) = translating_spring(b, top, roller, axis);
        s.line(pos2(b.x, seat.y), seat, Stroke::new(1., INK));
        spring(s, seat, foot);
        if axis.abs() > 1e-6 {
            let foot = pos2(b.x, o.y);
            s.path(vec![b, foot], Stroke::new(1., MUTED), true);
            s.dimension(o, foot, -28. * axis.signum() as f32, "e");
        }
        if build {
            s.callout(top + vec2(0., 36.), vec2(-36., 11.), "2", INK);
            s.callout(top, vec2(40., -14.), "0", INK);
        } else {
            s.note(top, vec2(-20., 12.), "2", INK);
        }
    }
    s.support(o);
    s.note(o, vec2(-18., -13.), if build { "O₁В" } else { "O₁" }, INK);
    if roller > 0. {
        s.circle(
            b,
            roller,
            if build {
                Color32::TRANSPARENT
            } else {
                Color32::WHITE
            },
            Stroke::new(2., TEAL),
        );
        s.circle(
            b,
            roller.min(13.) * 0.42,
            Color32::WHITE,
            Stroke::new(1.4, INK),
        );
        if build {
            s.callout(b - vec2(roller, 0.), vec2(-39., -25.), "3", INK);
        } else {
            s.note(b + vec2(roller, 0.), vec2(13., -12.), "3", INK);
        }
    } else {
        s.dot(b, 3.8, TEAL);
    }
    s.note(
        b,
        if build {
            vec2(21., -17.)
        } else {
            vec2(-11., -roller - 12.)
        },
        if build { "B₀" } else { "B" },
        INK,
    );
    if build {
        s.note(b, vec2(-10., 20.), "B₁В", INK);
    }
    if build && roller > 12. {
        let dir = Vec2::angled(0.25);
        s.arrow(b, b + dir * roller, Stroke::new(1., TEAL));
        s.note(b + dir * (roller * 0.65), vec2(-5., -12.), "rр", TEAL);
    }
    if can_draw && roller > 0. {
        let dir = (marker - contact).normalized();
        let angle = l.initial_angle() + l.follower.swing(m.s) - if build { l.sign * q } else { 0. };
        let u = vec2(-angle.sin() as f32, -angle.cos() as f32);
        let reach = if build { roller + 39. } else { 24. };
        let tip = marker + dir * reach;
        let outside = contact - dir * if build { 25. } else { 15. };
        s.path(vec![outside, tip], Stroke::new(1.3, RED), true);
        s.dot(contact, 3.5, RED);
        s.note(
            contact,
            dir * (-16.) + vec2(8., 0.),
            if build { "K₄л" } else { "K" },
            RED,
        );
        s.note(tip, dir * 11., "n", RED);
        let sweep = (u.y * dir.x - u.x * dir.y).atan2(u.dot(dir)) as f64;
        if build {
            let r = roller + 21.;
            s.note(outside, dir.rot90() * 12., "n", RED);
            s.line(
                marker - u * roller.min(20.),
                marker + u * reach,
                Stroke::new(1.1, MUTED),
            );
            if rocker && roller > 12. {
                let v = u.rot90();
                let a = marker + v * 10.;
                s.line(marker, marker + v * roller, Stroke::new(1.1, MUTED));
                s.path(
                    vec![a, a - u * 10., marker - u * 10.],
                    Stroke::new(1., MUTED),
                    false,
                );
            }
            if sweep.abs() > 1e-5 {
                s.arc_dimension(
                    marker,
                    r,
                    -u.angle() as f64,
                    sweep,
                    Stroke::new(1.05, INK),
                    true,
                );
                let mid = Vec2::angled(u.angle() - sweep as f32 / 2.);
                s.note(marker + mid * r, mid * 17., "θ", INK);
            }
        } else {
            s.arrow(b, b + u * (roller + 35.), Stroke::new(1.45, GREEN));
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
    if build {
        let free = if TAU - c.work() > 0.7 {
            TAU - c.work()
        } else {
            TAU
        };
        for (f, label, dir, color) in [
            (0.42, "ЦПК", 1., PURPLE),
            (0.48, "КПК", -1., INK),
            (0.62, "1", -1., INK),
        ] {
            if dir < 0. && (!can_draw || roller == 0.) && label != "1" {
                continue;
            }
            let angle = TAU - free * (1. - f);
            let curve = l.profile(angle, c.at(angle));
            let at = p(if dir > 0. || !can_draw {
                curve.pitch
            } else {
                curve.contact(l.sign, sol.roller)
            });
            let axis = (at - o).normalized();
            s.callout(at, (axis * dir + axis.rot90() * 0.7) * 38., label, color);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rocker_spring_stays_on_its_guide_for_a_full_turn() {
        let spec = condition::spec_75v();
        let layout = calculate(spec).unwrap().layout;
        let pivot = pos2(170., 250.);
        let swing = spec.follower.swing(spec.cycle.lift) as f32;
        for start in [layout.initial_angle() as f32, 0.02, 1.45, 1.9] {
            let point = |angle: f32| pivot + Vec2::angled(-angle) * 260.;
            let rest = point(start);
            let raised = point(start + swing);
            let seat = |b| rocker_spring(pivot, rest, raised, b);
            let (initial, base) = seat(rest);
            let direction = (initial - base).normalized();
            if start < 1. {
                assert_eq!(initial.x, base.x);
            }
            assert!(seat(raised).0.distance(base) > initial.distance(base));
            for step in 0..=1440 {
                let q = TAU * step as f64 / 1440.;
                let b = point(start + spec.follower.swing(spec.cycle.at(q).s) as f32);
                let (contact, foot) = seat(b);
                assert_eq!(base, foot);
                assert!((contact - foot).dot(direction.rot90()).abs() < 0.0001);
                let arm = (b - pivot).normalized();
                assert!((contact - pivot).dot(arm.rot90()).abs() < 0.0001);
                assert!((0.0..260.).contains(&(contact - pivot).dot(arm)));
            }
        }
    }

    #[test]
    fn translating_spring_takes_the_entire_stroke_on_either_side() {
        for axis in [-15., 0., 15.] {
            let top = pos2(150., 50.);
            let at = |dy| translating_spring(pos2(150., 170. - dy), top, 24., axis);
            let (initial, base) = at(0.);
            for dy in 0..=64 {
                let (contact, foot) = at(dy as f32);
                assert_eq!(base, foot);
                assert_eq!(contact.x, base.x);
                assert_eq!(initial.y - contact.y, dy as f32);
            }
        }
    }
}
