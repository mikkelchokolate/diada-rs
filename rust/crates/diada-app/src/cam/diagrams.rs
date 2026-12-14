use super::sheet::Sheet;
use super::*;
use egui::{Pos2, Rect, Sense};
use std::f64::consts::TAU;

const GRID: Color32 = Color32::from_rgb(225, 232, 237);

fn axis_label(s: &mut Sheet, p: Pos2, symbol: &str, index: &str, c: Color32) {
    let a = s.text(p, Align2::LEFT_CENTER, symbol, 17., c);
    let b = s.text(
        a.right_center() + vec2(0., 4.),
        Align2::LEFT_CENTER,
        index,
        11.,
        c,
    );
    s.text(
        pos2(b.right() + 1., p.y),
        Align2::LEFT_CENTER,
        ", м",
        13.,
        c,
    );
}

fn end(c: Cycle, full: bool) -> f64 {
    if full { TAU } else { c.work() }
}

fn pick(ui: &mut Ui, r: Rect, span: f64, degrees: &mut f64) {
    let response = ui
        .interact(r, ui.id().with("cam_plot"), Sense::click_and_drag())
        .on_hover_cursor(egui::CursorIcon::Crosshair);
    if (response.clicked() || response.dragged())
        && let Some(p) = response.interact_pointer_pos()
    {
        *degrees = span.to_degrees() * ((p.x - r.left()) / r.width()).clamp(0., 1.) as f64;
    }
}

fn phase_marks(sheet: &mut Sheet, r: Rect, c: Cycle, x: impl Fn(f64) -> f32, span: f64) {
    let y = r.top() - 15.;
    let limits = [
        0.,
        c.rise.to_radians(),
        (c.rise + c.dwell).to_radians(),
        c.work(),
        TAU,
    ];
    for (i, pair) in limits.windows(2).enumerate() {
        let (a, b) = (pair[0], pair[1]);
        if b > span + 1e-10 || b - a < 1e-10 {
            continue;
        }
        let w = x(b) - x(a);
        let at = pos2((x(a) + x(b)) * 0.5, y);
        let name = ["φу", "φдв", "φс", "φбв"][i];
        let value = if w > 104. {
            format!("{name} = {}°", num((b - a).to_degrees()))
        } else {
            name.to_string()
        };
        if w > 40. {
            sheet.text(at, Align2::CENTER_CENTER, value, 13., MUTED);
        }
        let s = Stroke::new(0.9, LIGHT);
        sheet.line(pos2(x(a), y - 6.), pos2(x(a), r.bottom()), s);
        sheet.line(pos2(x(b), y - 6.), pos2(x(b), r.bottom()), s);
    }
}

fn radians(s: &mut Sheet, r: Rect, span: f64, reverse: bool) {
    let steps = if r.width() > 520. { 8 } else { 4 };
    let axis = if reverse { r.top() } else { r.bottom() };
    let dir = if reverse { -1. } else { 1. };
    for i in 0..=steps {
        let k = i as f64 / steps as f64;
        let x = r.left() + k as f32 * r.width();
        let p = pos2(x, axis);
        s.line(p, p + vec2(0., dir * 4.), Stroke::new(1., MUTED));
        s.text(
            p + vec2(0., dir * 14.),
            Align2::CENTER_CENTER,
            num(if reverse { span * (1. - k) } else { span * k }),
            12.,
            MUTED,
        );
    }
    let mid = pos2(r.center().x, axis + dir * 31.);
    s.text(
        mid,
        Align2::CENTER_CENTER,
        if reverse {
            "φрев, рад"
        } else {
            "φ₁, рад"
        },
        14.,
        INK,
    );
    s.arrow(
        mid + vec2(dir * 37., 0.),
        mid + vec2(dir * 64., 0.),
        Stroke::new(1.05, INK),
    );
}

pub(super) fn plots(s: &mut Sheet, c: Cycle, q: Option<f64>, full: bool) -> Rect {
    let span = end(c, full);
    let r = Rect::from_min_max(s.rect.min + vec2(61., 30.), s.rect.max - vec2(25., 44.));
    let x = |a: f64| r.left() + r.width() * (a / span) as f32;
    phase_marks(s, r, c, x, span);
    let samples = c.samples(1440);
    let curves = [("a", "qB", RED), ("v", "qB", GREEN), ("S", "B", BLUE)];
    let height = r.height() / 3.;
    for (id, (name, index, color)) in curves.into_iter().enumerate() {
        let value = |m: Motion| [m.a, m.v, m.s][id];
        let max = samples
            .iter()
            .map(|(_, m)| value(*m).abs())
            .fold(1e-12, f64::max);
        let top = r.top() + id as f32 * height;
        let zero = if id < 2 {
            top + height * 0.55
        } else {
            r.bottom()
        };
        let scale = (if id < 2 {
            height * 0.355
        } else {
            height * 0.76
        }) / max as f32;
        let y = |v: f64| zero - v as f32 * scale;
        let axis = Stroke::new(1.05, MUTED);
        let origin = pos2(r.left(), zero);
        axis_label(
            s,
            pos2(
                s.rect.left() + 2.,
                if height < 146. {
                    zero - if id == 2 { height * 0.19 } else { 0. }
                } else {
                    top + 7.
                },
            ),
            name,
            index,
            color,
        );
        for q in c.stations().skip(1).take_while(|q| *q < c.work()) {
            let at = x(q);
            let v = value(c.at(q));
            s.line(
                pos2(at, top + 9.),
                pos2(at, top + height),
                Stroke::new(0.7, GRID),
            );
            s.line(pos2(at, zero), pos2(at, y(v)), Stroke::new(0.85, LIGHT));
        }
        for tick in if id == 2 {
            vec![0., max / 2., max]
        } else {
            vec![-max, 0., max]
        } {
            let at = pos2(r.left(), y(tick));
            if tick != 0. {
                s.line(at, pos2(r.right(), at.y), Stroke::new(0.8, GRID));
            }
            s.text(
                at - vec2(6., 0.),
                Align2::RIGHT_CENTER,
                fmt(tick / 1000., 4),
                12.,
                MUTED,
            );
        }
        s.arrow(origin, pos2(r.right() + 12., zero), axis);
        s.arrow(pos2(r.left(), top + height), pos2(r.left(), top + 2.), axis);
        let mut points = Vec::new();
        for &(a, m) in &samples {
            if a > span + 1e-10 {
                break;
            }
            points.push(pos2(x(a), y(value(m))));
        }
        s.path(points, Stroke::new(2., color), false);
        if id == 2 {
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
    }
    if let Some(q) = q.filter(|q| *q <= span) {
        s.path(
            vec![pos2(x(q), r.top()), pos2(x(q), r.bottom())],
            Stroke::new(1.15, HIGHLIGHT),
            true,
        );
    }
    radians(s, r, span, false);
    r
}

pub(super) fn kinematics(ui: &mut Ui, c: Cycle, degrees: &mut f64, full: bool) {
    let rect = ui.available_rect_before_wrap();
    let mut sheet = Sheet::new(ui, rect);
    let plot = plots(&mut sheet, c, Some(degrees.to_radians()), full);
    pick(ui, plot, end(c, full), degrees);
}

pub(super) fn sizes(ui: &mut Ui, spec: Spec, sol: &Solution) {
    let l = sol.layout;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 12.;
        let axis = match l.follower {
            Follower::Rocker { .. } => "aw",
            _ => "e",
        };
        for (symbol, v) in [
            (axis, Some(l.axis())),
            ("r₀", Some(l.r0)),
            ("rр", sol.roller_found.then_some(sol.roller)),
            (
                "R₀",
                sol.can_draw_contact(spec).then_some(l.r0 - sol.roller),
            ),
        ] {
            let Some(v) = v else { continue };
            ui.label(
                RichText::new(format!("{symbol} = {} мм", num(v)))
                    .color(INK)
                    .size(15.),
            );
        }
        if let Some(b) = sol.bearing {
            ui.colored_label(TEAL, format!("Подшипник {}", b.id))
                .on_hover_text(format!(
                    "d × D × B = {} × {} × {} мм",
                    num(b.bore),
                    num(b.diameter),
                    num(b.width)
                ));
        }
    });
}

pub(super) fn overview(
    ui: &mut Ui,
    spec: Spec,
    sol: &Solution,
    degrees: &mut f64,
    full: &mut bool,
    reverse: bool,
) {
    let wide = ui.available_width() >= 755.;
    ui.horizontal(|ui| {
        ui.label(RichText::new("Кинематические диаграммы").size(18.).strong());
        ui.checkbox(full, "Весь оборот");
        if wide {
            ui.separator();
            ui.colored_label(TEAL, format!("ω₁ = {} рад/с", num(spec.cycle.omega())));
        }
    });
    sizes(ui, spec, sol);
    ui.separator();
    let c = spec.cycle;
    let space = ui.available_rect_before_wrap();
    let mut r = space;
    r.max.y -= 32.;
    let mut left = r;
    if wide {
        left.max.x = r.left() + r.width() * 0.49;
        let right = Rect::from_min_max(pos2(left.right() + 9., r.top()), r.max);
        let mut scheme = Sheet::new(ui, right);
        profiles::mechanism(&mut scheme, spec, sol, degrees.to_radians(), false, reverse);
    }
    let mut d = Sheet::new(ui, left);
    let plot = plots(&mut d, c, Some(degrees.to_radians()), *full);
    pick(ui, plot, end(c, *full), degrees);
    let m = c.at(degrees.to_radians());
    let row = format!(
        "aqB = {} м      {} = {} м      SB = {} м",
        fmt(m.a / 1000., 5),
        if reverse { "vрев" } else { "vqB" },
        fmt((if reverse { -m.v } else { m.v }) / 1000., 5),
        fmt(m.s / 1000., 5)
    );
    ui.painter().text(
        space.left_bottom() - vec2(0., 4.),
        Align2::LEFT_BOTTOM,
        row,
        egui::FontId::proportional(14.),
        INK,
    );
    if wide {
        ui.painter().text(
            space.right_bottom() - vec2(4., 4.),
            Align2::RIGHT_BOTTOM,
            format!(
                "max |θ| = {}°     [θ] = {}°",
                num(sol.peak.1.to_degrees().abs()),
                num(spec.limit)
            ),
            egui::FontId::proportional(14.),
            if sol.peak.1.abs().to_degrees() > spec.limit {
                RED
            } else {
                TEAL
            },
        );
    }
}

pub(super) fn pressure_plot(
    s: &mut Sheet,
    spec: Spec,
    sol: &Solution,
    q: Option<f64>,
    full: bool,
) -> Rect {
    let c = spec.cycle;
    let span = end(c, full);
    let r = Rect::from_min_max(s.rect.min + vec2(71., 57.), s.rect.max - vec2(71., 51.));
    let x = |q: f64| r.left() + r.width() * (q / span) as f32;
    let samples = c.samples(1440);
    let limit = spec.limit.to_radians();
    let max = samples
        .iter()
        .map(|(_, m)| sol.layout.pressure(*m).abs())
        .fold(limit, f64::max);
    let extent = ((max * 1.14) / 0.2).ceil() * 0.2;
    let y = |v: f64| r.center().y - r.height() * 0.5 * (v / extent) as f32;
    let active_end = if spec.reversible {
        r.right()
    } else {
        x(c.rise.to_radians())
    };
    for sign in [1., -1.] {
        let hatched = Rect::from_two_pos(
            pos2(r.left(), y(sign * limit)),
            pos2(active_end, y(sign * extent)),
        );
        let w = hatched.height();
        let mut dx = 0.;
        while dx < hatched.width() + w {
            let from = hatched.left_bottom()
                + vec2(dx.min(hatched.width()), -(dx - hatched.width()).max(0.));
            let to = hatched.left_bottom() + vec2((dx - w).max(0.), -dx.min(w));
            s.line(from, to, Stroke::new(0.9, Color32::from_rgb(223, 175, 169)));
            dx += 9.;
        }
        let a = pos2(r.left(), y(sign * limit));
        s.path(vec![a, pos2(active_end, a.y)], Stroke::new(1.2, RED), true);
        s.text(
            a - vec2(5., 0.),
            Align2::RIGHT_CENTER,
            if sign > 0. { "[θ]" } else { "−[θ]" },
            13.,
            RED,
        );
    }
    for i in -4..=4 {
        let v = extent * (i as f64 / 4.);
        let at = pos2(r.left(), y(v));
        let end = pos2(r.right(), y(v));
        s.line(
            at,
            end,
            Stroke::new(
                if i == 0 { 1.25 } else { 0.85 },
                if i == 0 { MUTED } else { GRID },
            ),
        );
        if (y(v.abs()) - y(limit)).abs() > 17. {
            s.text(at - vec2(6., 0.), Align2::RIGHT_CENTER, num(v), 13., MUTED);
        }
        if spec.reversible {
            s.text(end + vec2(6., 0.), Align2::LEFT_CENTER, num(-v), 13., MUTED);
        }
    }
    for i in 0..=8 {
        let x = x(span * i as f64 / 8.);
        s.line(
            pos2(x, r.top()),
            pos2(x, r.bottom()),
            if i == 0 || i == 8 {
                Stroke::new(1., MUTED)
            } else {
                Stroke::new(0.85, GRID)
            },
        );
    }
    s.text(
        r.left_top() + vec2(-55., -32.),
        Align2::LEFT_CENTER,
        "θосн, рад",
        14.,
        INK,
    );
    if spec.reversible {
        s.text(
            r.right_top() + vec2(55., -32.),
            Align2::RIGHT_CENTER,
            "θрев, рад",
            14.,
            INK,
        );
        radians(s, r, span, true);
    }
    radians(s, r, span, false);
    let mut path = Vec::new();
    for (a, m) in samples {
        if a > span + 1e-10 {
            break;
        }
        path.push(pos2(x(a), y(sol.layout.pressure(m))));
    }
    s.path(path, Stroke::new(2.2, INK), false);
    let peak = pos2(x(sol.peak.0), y(sol.peak.1));
    s.dot(peak, 4., PURPLE);
    s.note(
        peak,
        vec2(
            if peak.x > r.center().x { -47. } else { 47. },
            sol.peak.1.signum() as f32 * 23.,
        ),
        format!("{}°", num(sol.peak.1.to_degrees())),
        PURPLE,
    );
    if let Some(q) = q.filter(|q| *q <= span) {
        s.path(
            vec![pos2(x(q), r.top()), pos2(x(q), r.bottom())],
            Stroke::new(1., HIGHLIGHT),
            true,
        );
        s.dot(pos2(x(q), y(sol.layout.pressure(c.at(q)))), 4., HIGHLIGHT);
    }
    s.labels();
    r
}

pub(super) fn pressure(
    ui: &mut Ui,
    spec: Spec,
    sol: &Solution,
    degrees: &mut f64,
    full: &mut bool,
    reverse: bool,
) {
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Угол давления").size(18.).strong());
        ui.checkbox(full, "Весь оборот");
        if ui.button("К максимуму").clicked() {
            *degrees = sol.peak.0.to_degrees();
        }
    });
    let maximum = sol.peak.1.abs().to_degrees();
    let ok = maximum <= spec.limit + 1e-6;
    ui.colored_label(
        if ok { TEAL } else { RED },
        format!(
            "max |θ| = {}° {} [θ] = {}°     при φ₁ = {}°",
            num(maximum),
            if ok { "≤" } else { ">" },
            num(spec.limit),
            num(sol.peak.0.to_degrees())
        ),
    );
    let q = degrees.to_radians();
    let v = sol.layout.pressure(spec.cycle.at(q));
    let value = if reverse { -v } else { v };
    ui.label(format!(
        "{} = {} рад = {}°    ·    {}",
        if reverse { "θрев" } else { "θосн" },
        fmt(value, 5),
        num(value.to_degrees()),
        if reverse {
            "Реверс. Читайте верхнюю и правую шкалы."
        } else if spec.reversible {
            "Основное вращение. Читайте нижнюю и левую шкалы."
        } else {
            "Ограничение действует только на удалении."
        }
    ));
    let mut sheet = Sheet::new(ui, ui.available_rect_before_wrap());
    let r = pressure_plot(&mut sheet, spec, sol, Some(q), *full);
    pick(ui, r, end(spec.cycle, *full), degrees);
}
