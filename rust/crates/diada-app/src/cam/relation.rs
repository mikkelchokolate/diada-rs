use super::sheet::{Scale, Sheet, graduation, tick_label};
use super::synthesis::{Boundary, Region};
use super::*;
use egui::{Pos2, Rect, Vec2};
use std::f64::consts::FRAC_PI_2;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Domain {
    Counterclockwise,
    Clockwise,
    Common,
}

impl Domain {
    fn region(self, sol: &Solution) -> &Region {
        match (self, &sol.directions) {
            (Self::Counterclockwise, Some([r, _])) | (Self::Clockwise, Some([_, r])) => r,
            _ => &sol.region,
        }
    }

    fn includes(self, spec: Spec, returning: bool) -> bool {
        if !spec.reversible {
            return !returning;
        }
        self == Self::Common || (self == Self::Clockwise) == (spec.clockwise != returning)
    }
}

fn clip_region(mut poly: Vec<Pos2>, rect: Rect) -> Vec<Pos2> {
    for (p, n) in [
        (rect.min, -Vec2::X),
        (rect.min, -Vec2::Y),
        (rect.max, Vec2::X),
        (rect.max, Vec2::Y),
    ] {
        let Some(mut a) = poly.last().copied() else {
            break;
        };
        let mut out = Vec::new();
        for b in poly {
            let (u, v) = ((a - p).dot(n), (b - p).dot(n));
            if (u <= 0.) != (v <= 0.) {
                out.push(a.lerp(b, u / (u - v)));
            }
            if v <= 0. {
                out.push(b);
            }
            a = b;
        }
        poly = out;
    }
    poly
}

fn shade(s: &mut Sheet, map: &Scale, region: &Region, color: Color32, outline: bool) {
    let area = s.rect.shrink(10.);
    let poly = clip_region(region.polygon.iter().map(|&v| map.map(v)).collect(), area);
    if poly.len() < 3 {
        return;
    }
    s.fill(poly.clone(), color);
    let inside =
        (poly.iter().fold(Vec2::ZERO, |t, p| t + p.to_vec2()) / poly.len() as f32).to_pos2();
    let mut last = *poly.last().unwrap();
    let mut gap = 3.;
    for at in poly {
        let v = at - last;
        let mid = last.lerp(at, 0.5);
        if area.shrink(0.25).contains(mid) && v.length() > 0.01 {
            let width = if outline { 1.65 } else { 0.8 };
            s.line(
                last,
                at,
                Stroke::new(width, if outline { INK } else { MUTED }),
            );
            if outline {
                let t = v.normalized();
                let mut n = t.rot90();
                if (inside - mid).dot(n) > 0. {
                    n = -n;
                }
                while gap < v.length() {
                    let p = last + t * gap;
                    s.line(p, p + n * 6. + t * 3., Stroke::new(0.95, MUTED));
                    gap += 5.;
                }
                gap -= v.length();
            }
        }
        last = at;
    }
}

fn clipped(s: &mut Sheet, from: Pos2, to: Pos2, stroke: Stroke) {
    let frame = s.rect.shrink(3.);
    let delta = to - from;
    let mut t = 1_f32;
    for (lo, hi, x, v) in [
        (frame.left(), frame.right(), from.x, delta.x),
        (frame.top(), frame.bottom(), from.y, delta.y),
    ] {
        if v > 0. {
            t = t.min((hi - x) / v);
        }
        if v < 0. {
            t = t.min((lo - x) / v);
        }
    }
    if t > 0. {
        s.line(from, from + delta * t, stroke);
    }
}

fn family(s: &mut Sheet, map: &Scale, spec: Spec, apex: Point, edge: Boundary, side: f64) {
    let d = map.map(edge.d);
    let a = map.map(apex);
    let hue = if side > 0. { TEAL } else { RED };
    let theta = side * spec.limit.to_radians();
    let angle = |line: Boundary| line.angle + FRAC_PI_2 * side;
    let up = angle(edge) - theta;
    let direction = |line: Boundary| Vec2::angled(-angle(line) as f32);
    let label_r = (map.k * 11.).clamp(17., 34.);
    for b in edge.family(spec, side) {
        if b.q == edge.q {
            continue;
        }
        let from = map.map(b.d);
        let v = direction(b);
        let end = from + v * (a - from).dot(v);
        let stroke = Stroke::new(1.05, Color32::from_rgb(120, 139, 158));
        clipped(s, from, end, stroke);
        clipped(s, from, from + v * label_r * 0.78, stroke);
        s.dot(from, 1.9, MUTED);
    }
    let top = Vec2::angled(-up as f32);
    let dir = direction(edge);
    let stroke = Stroke::new(1.45, hue);
    clipped(s, d, d + dir * (label_r + 9.), stroke);
    clipped(s, d, a - dir * 22., stroke);
    s.path(
        vec![d, d + top * (label_r + 11.)],
        Stroke::new(1., MUTED),
        true,
    );
    s.arc_dimension(d, label_r, up, theta, Stroke::new(1.1, INK), true);
    s.dot(d, 3., hue);
    s.note(d, (dir + top).normalized() * (label_r + 14.), "[θ]", INK);
    s.note(
        d,
        vec2(-side as f32 * 16., 10.),
        if side > 0. { "D₁" } else { "D₂" },
        hue,
    );
}

fn radius_points(region: &Region, b0: Point) -> [Point; 41] {
    let start = (b0 - region.apex).angle();
    let sweep = if b0.x - region.apex.x > 0. { 1.1 } else { -1.1 };
    std::array::from_fn(|i| region.apex + unit(start + i as f64 * sweep / 40.) * region.r_min)
}

fn dimensions(
    s: &mut Sheet,
    scale: &Scale,
    sol: &Solution,
    region: &Region,
    apex_name: &str,
    chosen: bool,
) {
    let l = sol.layout;
    let f = l.follower;
    let g = scale.origin;
    let p = |v: Point| scale.map(v);
    let b0 = f.b(0.);
    let start = p(b0);
    let a = p(region.apex);
    let o = if chosen { p(l.center) } else { a };
    let arc = radius_points(region, b0);
    if a.distance(start) > 36. {
        s.path(
            arc.into_iter().map(p).collect(),
            Stroke::new(1.05, MUTED),
            false,
        );
        let b = p(arc[31]);
        s.arrow(a, b, Stroke::new(1., MUTED));
        let out = (b - a).normalized().rot90();
        s.note(a.lerp(b, 0.64), out * 15., "r₀min", MUTED);
    }
    s.path(vec![start, a], Stroke::new(1., MUTED), true);
    if chosen {
        s.line(start, o, Stroke::new(1.5, INK));
    }
    if matches!(f, Follower::Rocker { .. }) {
        s.line(g, start, Stroke::new(1.55, INK));
        s.path(vec![g, a], Stroke::new(1., MUTED), true);
        s.line(g, o, Stroke::new(1.5, INK));
        s.support(g);
        if !chosen {
            s.dimension(g, a, -27., "aw min");
        } else if g.distance(o) > 205. && a.distance(o) < 62. && s.rect.height() > 350. {
            let gap = (a - o).dot((a - g).normalized().rot90()).max(0.);
            s.dimension(g, a, -18. - gap, "aw min");
            let gap = (o - a).dot((o - g).normalized().rot90()).max(0.);
            s.dimension(g, o, -63. - gap, "aw");
        } else {
            s.dimension(g, o, -26., "aw");
        }
        s.note(g, vec2(-14., -16.), "O₂", INK);
        s.note(g.lerp(start, 0.37), vec2(0., 14.), "lт", INK);
        let r = (g.distance(start) * 0.32).min(76.);
        let phi = if chosen {
            l.initial_angle()
        } else {
            -region.apex.angle()
        };
        s.arc_dimension(g, r, 0., -phi, Stroke::new(1.1, MUTED), true);
        s.note(g, Vec2::angled(phi as f32 * 0.5) * (r + 14.), "φ₂₀", MUTED);
    } else {
        let base = pos2(start.x, o.y);
        s.path(vec![start, base], Stroke::new(1., MUTED), true);
        s.dimension(start, base, 27., "S₀");
        if (base.x - o.x).abs() > 0.5 {
            s.dimension(o, base, 26. * (base.x - o.x).signum(), "e");
        }
    }
    s.dot(a, 3., INK);
    s.note(a, vec2(42., -15.), apex_name, INK);
    if chosen {
        s.dot(o, 4., TEAL);
        s.note(start.lerp(o, 0.47), vec2(16., 0.), "r₀", INK);
        s.note(o, vec2(19., 13.), "O₁", TEAL);
    }
    s.note(start, vec2(-12., 15.), "B₀", INK);
}

fn grid_span(x: f64, step: f64) -> f64 {
    ((x / step - 1e-10).ceil().max(1.)) * step
}

fn axes(s: &mut Sheet, map: &Scale, spec: Spec, domain: Domain, spacing: f64, velocity_step: f64) {
    let c = spec.cycle;
    let f = spec.follower;
    let start = map.map(f.b(0.));
    let graduated = s.rect.height() >= 350. && s.rect.width() >= 430.;
    let extent = if graduated {
        grid_span(c.lift, spacing)
    } else {
        c.lift
    };
    let extent = if extent >= c.lift
        && f.swing(extent) < std::f64::consts::PI
        && s.rect.shrink(27.).contains(map.map(f.b(extent)))
    {
        extent
    } else {
        c.lift
    };
    let end = map.map(f.b(extent));
    let dir = Vec2::angled(-(f.swing(extent) + FRAC_PI_2) as f32);
    let arrow = end + dir * 23.;
    let grid = Stroke::new(
        if s.paper { 1.05 } else { 0.85 },
        Color32::from_rgb(157, 183, 205),
    );
    let tick = Stroke::new(1.05, BLUE);
    s.path(
        (0..=80)
            .map(|i| map.map(f.b(extent * i as f64 / 80.)))
            .collect(),
        Stroke::new(1.6, BLUE),
        false,
    );
    s.arrow(end, arrow, Stroke::new(1.5, BLUE));
    s.note(arrow, vec2(16., -9.), "SB, м", BLUE);
    s.note(start, vec2(0., 13.), "0", MUTED);
    let mut width = [0.; 2];
    for returning in [false, true] {
        if !domain.includes(spec, returning) {
            continue;
        }
        let sign = (if returning { spec.sign() } else { -spec.sign() }) as f32;
        let edge = if sign > 0. {
            s.rect.right() - start.x
        } else {
            start.x - s.rect.left()
        };
        let law = if returning { c.down } else { c.up };
        let peak = c.branch(returning, law.spans().0).1.v.abs();
        let ticks = (grid_span(peak, velocity_step) / velocity_step).round() as usize;
        let last = (ticks as f64 * velocity_step) as f32 * map.k;
        let reach = if sign < 0. && matches!(f, Follower::Rocker { .. }) {
            (start.x - map.origin.x + 36.).max(last + 29.)
        } else {
            last + 32.
        }
        .min(edge - 10.);
        if reach < 22. {
            continue;
        }
        let tip = start + vec2(sign * reach, 0.);
        s.arrow(start, tip, Stroke::new(1.1, BLUE));
        let label = if !spec.reversible {
            "vqB, м"
        } else if returning {
            "vqB рев, м"
        } else {
            "vqB осн, м"
        };
        s.note(tip, vec2(-sign * 12., -18.), label, BLUE);
        if !graduated {
            continue;
        }
        let direction = (sign > 0.) as usize;
        width[direction] = sign * last.min(reach - 9.);
        for i in 1..=ticks {
            let value = i as f64 * velocity_step;
            let x = value as f32 * map.k;
            if x > reach - 9. {
                break;
            }
            let point = start + vec2(sign * x, 0.);
            let gridline: Vec<_> = (0..=48)
                .map(|j| {
                    let s_b = extent * j as f64 / 48.;
                    map.map(f.b(s_b) + unit(f.swing(s_b)) * (sign as f64 * value))
                })
                .collect();
            s.path(gridline, grid, false);
            s.line(point, point + vec2(0., 5.), tick);
            s.note(
                point,
                vec2(0., 15.),
                tick_label(velocity_step / 1000., i as isize),
                MUTED,
            );
        }
        let above = end + Vec2::angled(-f.swing(extent) as f32) * width[direction] * 0.73;
        let x = (above.x + sign * 14.).clamp(s.rect.left() + 40., s.rect.right() - 40.);
        let y = (above.y - 36.).max(s.rect.top() + 19.);
        s.rotation_label(
            pos2(x, y),
            spec.clockwise != returning,
            if returning {
                "ω₁рев"
            } else {
                "ω₁осн"
            },
        );
    }
    if graduated {
        for i in 1..=(extent / spacing + 1e-9).floor() as usize {
            let v = spacing * i as f64;
            let b = map.map(f.b(v));
            let radial = Vec2::angled(-f.swing(v) as f32);
            for x in width {
                clipped(s, b, b + radial * x, grid);
            }
            s.line(b - radial * 3., b + radial * 3., tick);
            let edge = b + radial * width[1];
            s.note(
                edge,
                radial * 22.,
                tick_label(spacing / 1000., i as isize),
                MUTED,
            );
        }
    }
}

fn traces(s: &mut Sheet, map: &Scale, spec: Spec, returning: bool, leg: &[(f64, Motion)]) {
    let f = spec.follower;
    for i in 0..=6 {
        let (_, m) = spec.cycle.branch(returning, i as f64 / 6.);
        let b = map.map(f.b(m.s));
        let d = map.map(f.d(m, spec.sign()));
        if matches!(f, Follower::Rocker { .. }) {
            s.line(
                map.origin,
                b,
                Stroke::new(0.85, Color32::from_rgb(151, 183, 226)),
            );
        }
        if b.distance(d) > 0.1 {
            s.line(b, d, Stroke::new(1.15, Color32::from_rgb(221, 99, 134)));
        }
        s.dot(b, 1.9, BLUE);
    }
    s.path(
        leg.iter()
            .map(|(_, m)| map.map(f.d(*m, spec.sign())))
            .collect(),
        Stroke::new(2.2, PURPLE),
        false,
    );
}

pub(super) fn draw(
    s: &mut Sheet,
    spec: Spec,
    sol: &Solution,
    q: Option<f64>,
    domain: Domain,
) -> f32 {
    let c = spec.cycle;
    let f = spec.follower;
    let region = domain.region(sol);
    let common = spec.reversible && domain == Domain::Common;
    let samples = c.samples(720);
    let chosen = !spec.reversible || common;
    let mut dots = vec![pt(0., 0.), f.b(0.), f.b(c.lift), region.apex];
    if chosen {
        dots.push(sol.layout.center);
    }
    dots.extend(radius_points(region, f.b(0.)));
    let mut legs = Vec::new();
    for returning in [false, true] {
        if !domain.includes(spec, returning) {
            continue;
        }
        let leg = c.moving(&samples, returning);
        dots.extend(
            leg.iter()
                .flat_map(|(_, m)| [f.b(m.s), f.d(*m, spec.sign())]),
        );
        legs.push((returning, leg));
    }
    let w = s.rect.width();
    let h = s.rect.height();
    if w < 140. || h < 140. {
        return 0.;
    }
    let rect = Rect::from_min_max(
        s.rect.min + vec2(60., 60.),
        s.rect.max - vec2(53., (h * 0.19).clamp(54., 115.)),
    );
    let maximum = s.paper.then_some(3.);
    let mut map = Scale::fit(rect, dots.iter().copied(), maximum);
    let spacing = graduation(25. / f64::from(map.k));
    let velocity_step = graduation(51. / f64::from(map.k));
    if h >= 350. && w >= 430. {
        let extent = grid_span(c.lift, spacing);
        for (returning, leg) in &legs {
            let sign = if *returning {
                spec.sign()
            } else {
                -spec.sign()
            };
            let peak = leg.iter().map(|(_, m)| m.v.abs()).fold(0., f64::max);
            let reach = sign * grid_span(peak, velocity_step);
            for i in 0..=48 {
                let height = extent * i as f64 / 48.;
                dots.push(f.b(height) + unit(f.swing(height)) * reach);
            }
        }
        let reserved = Rect::from_min_max(
            s.rect.min + vec2(54., 37.),
            s.rect.max - vec2(44., (h * 0.15).clamp(50., 96.)),
        );
        map = Scale::fit(reserved, dots, maximum);
    }
    let p = |v: Point| map.map(v);
    let a = p(region.apex);
    let cw = if spec.reversible {
        domain == Domain::Clockwise
    } else {
        spec.clockwise
    };
    let blue = Color32::from_rgb(220, 234, 251);
    let orange = Color32::from_rgb(255, 235, 219);
    let (apex_name, name, tint) = if common {
        if let Some([first, second]) = &sol.directions {
            for (r, fill, hue, label) in [(first, blue, BLUE, "O I"), (second, orange, RED, "O II")]
            {
                shade(s, &map, r, fill, false);
                let top = p(r.apex);
                if s.rect.shrink(5.).contains(top) && top.distance(a) > 20. {
                    s.dot(top, 2.7, hue);
                    s.note(
                        top,
                        vec2(if hue == BLUE { -21. } else { 21. }, 6.),
                        label,
                        hue,
                    );
                }
            }
        }
        ("O₁min", "ОДР III", Color32::from_rgb(223, 216, 245))
    } else if cw {
        ("O II", "ОДР II", orange)
    } else {
        ("O I", "ОДР I", blue)
    };
    shade(s, &map, region, tint, true);
    axes(s, &map, spec, domain, spacing, velocity_step);
    for (returning, leg) in legs {
        traces(s, &map, spec, returning, &leg);
    }
    for (edge, side) in region.borders.into_iter().zip([1., -1.]) {
        family(s, &map, spec, region.apex, edge, side);
    }
    dimensions(s, &map, sol, region, apex_name, chosen);
    let mid = f.swing(c.lift) * 0.5;
    let inside = Vec2::angled((FRAC_PI_2 - mid) as f32);
    let label = a + inside * ((s.rect.bottom() - a.y) * 0.72).min(83.);
    s.note(label, Vec2::ZERO, name, if common { PURPLE } else { INK });
    if let Some(q) = q.filter(|&q| {
        let returning = q > c.rise.to_radians();
        spec.constrained(q)
            && q <= c.work()
            && (!returning || q >= (c.rise + c.dwell).to_radians())
            && domain.includes(spec, returning)
    }) {
        let m = c.at(q);
        let b = p(f.b(m.s));
        let d = p(f.d(m, spec.sign()));
        if b.distance(d) > 6. {
            s.arrow(b, d, Stroke::new(2., HIGHLIGHT));
            s.dot(d, 3.2, HIGHLIGHT);
            if region
                .borders
                .iter()
                .all(|edge| p(edge.d).distance(d) > 16.)
            {
                s.note(d, vec2(0., -17.), "D", HIGHLIGHT);
            }
            s.note(b, vec2(-10., -14.), "B", HIGHLIGHT);
        }
    }
    s.labels();
    map.k
}

pub(super) fn view(ui: &mut Ui, spec: Spec, sol: &Solution, q: f64, domain: &mut Domain) {
    ui.label(
        RichText::new("Диаграмма кинематических отношений")
            .size(18.)
            .strong(),
    );
    if spec.reversible {
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(domain, Domain::Counterclockwise, "I  Против часовой");
            ui.selectable_value(domain, Domain::Clockwise, "II  По часовой");
            ui.selectable_value(domain, Domain::Common, "III  Пересечение");
        });
    } else {
        *domain = Domain::Common;
    }
    let region = domain.region(sol);
    let mut line = format!(
        "O₁min ({}, {} мм)    r₀min = {} мм",
        num(region.apex.x),
        num(region.apex.y),
        num(region.r_min)
    );
    if matches!(spec.follower, Follower::Rocker { .. }) {
        line.push_str(&format!("    aw min = {} мм", num(region.apex.len())));
    }
    ui.label(line);
    if *domain == Domain::Common {
        diagrams::sizes(ui, spec, sol);
        if sol.r_limit.is_finite() {
            let range = match sol.r_upper {
                Some(hi) => format!("{} ≤ r₀ ≤ {} мм", fmt(sol.r_limit, 3), fmt(hi, 3)),
                None => format!("r₀ ≥ {} мм", fmt(sol.r_limit, 3)),
            };
            ui.colored_label(
                if sol.peak.1.abs().to_degrees() > spec.limit + 1e-6 {
                    RED
                } else {
                    TEAL
                },
                format!("Допустимые радиусы для выбранной оси     {range}"),
            );
        } else {
            ui.colored_label(
                RED,
                "При заданном межосевом расстоянии окружность не пересекает ОДР.",
            );
        }
    }
    let [a, b] = region.borders;
    ui.label(format!(
        "D₁ при {}°     D₂ при {}°     [θ] = {}°",
        num(a.q.to_degrees()),
        num(b.q.to_degrees()),
        num(spec.limit)
    ));
    ui.separator();
    let mut sheet = Sheet::new(ui, ui.available_rect_before_wrap());
    draw(&mut sheet, spec, sol, Some(q), *domain);
}
