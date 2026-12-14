use super::super::sheet::Sheet;
use super::super::*;
use super::{
    GRID,
    axes::{Scale, ordinate},
    end,
};
use egui::{Pos2, Rect};

fn dimensions(s: &mut Sheet, r: Rect, c: Cycle, x: impl Fn(f64) -> f32, full: bool) {
    let boundaries = [
        0.,
        c.rise.to_radians(),
        (c.rise + c.dwell).to_radians(),
        c.work(),
        std::f64::consts::TAU,
    ];
    let room = if s.paper { 31. } else { 23. };
    let p = |q| pos2(x(q), r.top());
    let names = ["φу", "φдв", "φс", "φбв"];
    for (i, pair) in boundaries.windows(2).enumerate() {
        let (a, b) = (pair[0], pair[1]);
        if b - a < 1e-10 || (i == 3 && !full) {
            continue;
        }
        let length = x(b) - x(a);
        let name = names[i];
        let caption = if !s.paper && length > 136. {
            format!("{name} = {}°", num((b - a).to_degrees()))
        } else {
            name.to_string()
        };
        if length > 24. {
            s.dimension(p(a), p(b), room, &caption);
        } else {
            let at = p(a).lerp(p(b), 0.5) - vec2(0., room);
            s.note(at, vec2(15., 14.), caption, MUTED);
            s.line(p(a), p(a) - vec2(0., room + 3.), Stroke::new(1., MUTED));
            s.line(p(b), p(b) - vec2(0., room + 3.), Stroke::new(1., MUTED));
        }
    }
    if s.paper {
        s.dimension(p(0.), p(c.work()), room + 29., "φр");
    }
}

fn marks(
    s: &mut Sheet,
    c: Cycle,
    id: usize,
    r: Rect,
    x: impl Fn(f64) -> f32,
    y: impl Fn(f64) -> f32,
) {
    let label = |s: &mut Sheet, q: f64, value: f64, name: &str, shift: f32| {
        let at = x(q);
        let x1 = (at + shift).clamp(r.left() + 2., r.right() - 2.);
        if (x1 - at).abs() > 1. {
            s.line(
                pos2(at, y(value)),
                pos2(x1, y(value)),
                Stroke::new(0.9, MUTED),
            );
        }
        let offset = if x1 + 68. < r.right() { 36. } else { -36. };
        ordinate(s, pos2(x1, y(0.)), pos2(x1, y(value)), name, offset);
    };
    if id == 2 {
        label(s, (c.rise + c.dwell * 0.5).to_radians(), c.lift, "hB", 0.);
        return;
    }
    let mirrored = c.up == c.down && (c.rise - c.fall).abs() < 1e-10;
    for (returning, law) in [(false, c.up), (true, c.down)] {
        let (p, b) = law.spans();
        let at = |u| c.branch(returning, u);
        if id == 1 {
            let (q, m) = at(p + 0.5 * (1. - p - b));
            label(s, q, m.v, if returning { "vqmax₂" } else { "vqmax₁" }, 0.);
            continue;
        }
        if law.shape == Shape::Uniform {
            continue;
        }
        if law.shape == Shape::Trapezoid {
            let range = (x(at(0.).0) - x(at(1.).0)).abs();
            let shift = (range * p.min(b) as f32 * 0.18).min(20.);
            let mut labels = ["aq₁", "aq₂", "aq₃", "aq₄"];
            if returning && !mirrored {
                labels = ["aq₅", "aq₆", "aq₇", "aq₈"];
            }
            let points = [
                (0., at(0.).1.a),
                (p, at(p - 1e-10).1.a),
                (1. - b, at(1. - b).1.a),
                (1., at(1.).1.a),
            ];
            for (i, (u, a)) in points.into_iter().enumerate() {
                if returning && mirrored && (i == 2 || (i == 3 && c.dwell == 0.)) {
                    continue;
                }
                let (q, _) = at(u);
                label(s, q, a, labels[i], if i == 3 { 0. } else { shift });
            }
        } else {
            let k = match law.shape {
                Shape::Linear | Shape::Cosine => 0.,
                _ => 0.5,
            };
            for (i, u) in [p * k, 1. - b * k].into_iter().enumerate() {
                let (q, m) = at(u);
                let name = if returning {
                    ["aq₄", "aq₃"][i]
                } else {
                    ["aq₁", "aq₂"][i]
                };
                let shift = if k == 0. {
                    if q < 1e-9 { 16. } else { -16. }
                } else {
                    0.
                };
                label(s, q, m.a, name, shift);
            }
        }
    }
}

fn curve(
    s: &mut Sheet,
    samples: &[(f64, Motion)],
    value: impl Fn(Motion) -> f64,
    x: impl Fn(f64) -> f32,
    y: impl Fn(f64) -> f32,
    color: Color32,
) {
    let mut pts: Vec<Pos2> = Vec::new();
    for &(q, m) in samples {
        let p = pos2(x(q), y(value(m)));
        if let Some(&last) = pts.last()
            && last.x == p.x
            && (last.y - p.y).abs() > 1.
        {
            s.path(std::mem::take(&mut pts), Stroke::new(2., color), false);
            s.path(vec![last, p], Stroke::new(1.05, MUTED), true);
        }
        pts.push(p);
    }
    s.path(pts, Stroke::new(2., color), false);
}

pub(in crate::cam) fn plots(s: &mut Sheet, c: Cycle, q: Option<f64>, full: bool) -> Rect {
    let span = end(c, full);
    let paper = s.paper;
    let left = if paper { 89. } else { 65. };
    let (cap, gap, bottom) = if paper {
        (100., 96., 55.)
    } else {
        (39., 38., 46.)
    };
    let area = Rect::from_min_max(s.rect.min + vec2(left, cap), s.rect.max - vec2(20., bottom));
    let height = ((area.height() - 2. * gap) / 3.).max(20.);
    let horizontal = Scale::radians(span, area.width());
    let x = |a: f64| horizontal.x(area, a);
    dimensions(s, area, c, x, full);
    let samples = c.samples(1440);
    let points = &samples[..samples.partition_point(|(q, _)| *q <= span + 1e-10)];
    let curves = [
        ("aqB, м", "Аналог ускорения точки B", RED),
        ("vqB, м", "Аналог скорости точки B", GREEN),
        ("SB, м", "Перемещение точки B", BLUE),
    ];
    for (id, (name, title, color)) in curves.into_iter().enumerate() {
        let value = |m: Motion| [m.a, m.v, m.s][id];
        let max = points
            .iter()
            .map(|(_, m)| value(*m).abs())
            .fold(0., f64::max);
        let signed = id < 2;
        let target = if signed {
            (height / 56.).clamp(2., 3.8)
        } else {
            (height / 37.).clamp(2., 5.)
        };
        let vertical = Scale::fit(if max > 0. { max / 1000. } else { 1. }, target as f64);
        let top = area.top() + id as f32 * (height + gap);
        let r = Rect::from_min_size(pos2(area.left(), top), vec2(area.width(), height));
        let baseline = if signed { r.center().y } else { r.bottom() };
        let scale = (baseline - r.top()) as f64 / vertical.max() / 1000.;
        let y = |v: f64| baseline - (v * scale) as f32;
        let grid = Stroke::new(
            if paper { 0.95 } else { 0.8 },
            if paper { LIGHT } else { GRID },
        );
        let axis = Stroke::new(1.05, MUTED);
        if paper {
            s.text(
                r.center_top() - vec2(0., if id == 0 { 87. } else { 26. }),
                Align2::CENTER_CENTER,
                title,
                19.,
                INK,
            );
        }
        for i in 0..=horizontal.ticks {
            let at = x(i as f64 * horizontal.step);
            s.line(pos2(at, r.top()), pos2(at, r.bottom()), grid);
        }
        let n = vertical.ticks as isize;
        let first = if signed { -n } else { 0 };
        for tick in first..=n {
            let at = pos2(r.left(), y(1000. * vertical.step * tick as f64));
            s.line(
                at,
                pos2(r.right(), at.y),
                if tick == 0 { axis } else { grid },
            );
            if (max > 0. || tick == 0) && (height >= 115. || tick == 0 || tick.abs() == n) {
                s.text(
                    at - vec2(6., 0.),
                    Align2::RIGHT_CENTER,
                    vertical.label(tick),
                    if paper { 15. } else { 12. },
                    MUTED,
                );
            }
        }
        s.line(r.left_top(), r.left_bottom(), axis);
        if paper {
            let at = pos2(r.left() - 62., r.center().y);
            s.arrow(at + vec2(0., 32.), at - vec2(0., 32.), axis);
            s.note(at - vec2(0., 53.), egui::Vec2::ZERO, name, INK);
        } else {
            s.text(
                pos2(r.left() - 6., r.top() - 19.),
                Align2::RIGHT_CENTER,
                name,
                13.,
                color,
            );
            s.arrow(r.left_bottom(), r.left_top() - vec2(0., 5.), axis);
            s.arrow(
                pos2(r.right(), baseline),
                pos2(r.right() + 10., baseline),
                axis,
            );
        }
        curve(s, points, value, x, y, color);
        if paper {
            marks(s, c, id, r, x, y);
        } else if id == 2 {
            for a in c.stations() {
                s.circle(
                    pos2(x(a), y(c.at(a).s)),
                    2.35,
                    Color32::WHITE,
                    Stroke::new(1.15, BLUE),
                );
            }
        }
        if let Some(q) = q.filter(|q| *q <= span) {
            s.dot(pos2(x(q), y(value(c.at(q)))), 3.8, HIGHLIGHT);
        }
        if id == 2 || paper {
            horizontal.draw_axis(s, r, 0., horizontal.max(), false);
        }
    }
    if let Some(q) = q.filter(|q| *q <= span) {
        s.path(
            vec![pos2(x(q), area.top()), pos2(x(q), area.bottom())],
            Stroke::new(1.15, HIGHLIGHT),
            true,
        );
    }
    s.labels();
    horizontal.active(area, span)
}
