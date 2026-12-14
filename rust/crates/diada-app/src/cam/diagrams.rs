mod axes;
mod kinematic;
use super::sheet::Sheet;
use super::*;
use axes::Scale;
use egui::{Rect, Sense};
pub(super) use kinematic::plots;
use std::f64::consts::TAU;

const GRID: Color32 = Color32::from_rgb(225, 232, 237);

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

fn direction(s: &mut Sheet, band: Rect, mid: f32, clockwise: bool, name: &str) {
    let size = vec2(55., 40.);
    if band.width() < size.x || band.height() < 2. * size.y {
        return;
    }
    let inside = band.shrink2(0.5 * size);
    let center = mid.clamp(inside.left(), inside.right());
    for dx in [0., -18., 18., -36., 36., -54., 54., -72., 72.] {
        for fraction in [0.25, 0.375, 0.625, 0.75, 0.125, 0.875] {
            let at = pos2(center + dx, band.top() + fraction * band.height());
            if inside.contains(at) && s.has_room(Rect::from_center_size(at, size)) {
                s.rotation_label(at, clockwise, name);
                return;
            }
        }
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
    let horizontal = Scale::radians(span, r.width());
    let x = |q: f64| horizontal.x(r, q);
    let samples = c.samples(1440);
    let limit = spec.limit.to_radians();
    let max = samples
        .iter()
        .map(|(_, m)| sol.layout.pressure(*m).abs())
        .fold(limit, f64::max);
    let vertical = Scale::fit(max * 1.08, (f64::from(r.height()) / 55.).clamp(2., 4.));
    let extent = vertical.max();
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
        s.text(a - vec2(5., 0.), Align2::RIGHT_CENTER, "[θ]", 13., RED);
    }
    let last = vertical.ticks as isize;
    for i in -last..=last {
        let v = vertical.step * i as f64;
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
        let label = !spec.reversible || last < 3 || i % 2 == 0 || i.abs() == last;
        let font = if s.paper { 15. } else { 13. };
        if label && (i >= 0 || !spec.reversible) && (i == 0 || (y(v.abs()) - y(limit)).abs() > 17.)
        {
            s.text(
                at - vec2(6., 0.),
                Align2::RIGHT_CENTER,
                vertical.label(i),
                font,
                MUTED,
            );
        }
        if spec.reversible && label && i <= 0 {
            s.text(
                end + vec2(6., 0.),
                Align2::LEFT_CENTER,
                vertical.label(-i),
                font,
                MUTED,
            );
        }
    }
    for i in 0..=horizontal.ticks {
        let x = x(horizontal.step * i as f64);
        s.line(
            pos2(x, r.top()),
            pos2(x, r.bottom()),
            if i == 0 || i == horizontal.ticks {
                Stroke::new(1., MUTED)
            } else {
                Stroke::new(0.85, GRID)
            },
        );
    }
    let ink = Stroke::new(1.05, INK);
    s.text(
        r.left_top() + vec2(-55., -32.),
        Align2::LEFT_CENTER,
        "θосн, рад",
        14.,
        INK,
    );
    let side = (r.height() * 0.26).min(60.);
    let left = r.left_center() - vec2(51., 0.);
    s.arrow(left, left - vec2(0., side), ink);
    if spec.reversible {
        s.text(
            r.right_top() + vec2(55., -32.),
            Align2::RIGHT_CENTER,
            "θрев, рад",
            14.,
            INK,
        );
        let right = r.right_center() + vec2(51., 0.);
        s.arrow(right, right + vec2(0., side), ink);
        horizontal.draw_axis(s, r, c.work(), c.fall.to_radians(), true);
    }
    let bottom = if spec.reversible && !full {
        c.rise.to_radians()
    } else {
        span
    };
    horizontal.draw_axis(s, r, 0., bottom, false);
    let mut path = Vec::new();
    for &(a, m) in &samples {
        if a > span + 1e-10 {
            break;
        }
        path.push(pos2(x(a), y(sol.layout.pressure(m))));
    }
    s.path(path, Stroke::new(2.2, INK), false);
    for returning in [false, true] {
        if returning && !spec.reversible {
            continue;
        }
        let branch = c.moving(&samples, returning);
        let (peak_q, motion, _) = c.maximum(&branch, |_, m| sol.layout.pressure(m).abs());
        let peak = pos2(x(peak_q), y(sol.layout.pressure(motion)));
        s.dot(peak, if s.paper { 3. } else { 3.6 }, PURPLE);
        let mid = (x(branch[0].0) + x(branch.last().unwrap().0)) * 0.5;
        let band = Rect::from_min_max(pos2(r.left(), y(limit)), pos2(r.right(), y(-limit)));
        let clockwise = spec.clockwise != returning;
        let name = if returning {
            "ω₁рев"
        } else {
            "ω₁осн"
        };
        direction(s, band, mid, clockwise, name);
    }
    if !s.paper {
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
    }
    if let Some(q) = q.filter(|q| *q <= span) {
        s.path(
            vec![pos2(x(q), r.top()), pos2(x(q), r.bottom())],
            Stroke::new(1., HIGHLIGHT),
            true,
        );
        s.dot(pos2(x(q), y(sol.layout.pressure(c.at(q)))), 4., HIGHLIGHT);
    }
    s.labels();
    horizontal.active(r, span)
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
