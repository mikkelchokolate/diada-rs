use super::geometry::{Follower, Layout, Point, pt, unit};
use super::motion::{Cycle, Motion};
use super::sizes::{Bearing, Roller, ra40};
use std::f64::consts::{PI, TAU};

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Spec {
    pub cycle: Cycle,
    pub follower: Follower,
    pub clockwise: bool,
    pub reversible: bool,
    pub limit: f64,
    pub manual: Option<(f64, f64)>,
    pub roller: Roller,
}

impl Default for Spec {
    fn default() -> Self {
        Self {
            cycle: Cycle::default(),
            follower: Follower::Rocker { arm: 100. },
            clockwise: false,
            reversible: true,
            limit: 35.,
            manual: None,
            roller: Roller::Bearing,
        }
    }
}

impl Spec {
    pub fn sign(self) -> f64 {
        if self.clockwise { -1. } else { 1. }
    }

    pub fn constrained(self, q: f64) -> bool {
        self.reversible || q <= self.cycle.rise.to_radians()
    }

    fn validate(self) -> Result<(), &'static str> {
        self.cycle.validate()?;
        if !(0.1..=89.9).contains(&self.limit) {
            return Err("Допустимый угол давления должен быть от 0,1° до 89,9°.");
        }
        match self.follower {
            Follower::Rocker { arm } => {
                if !arm.is_finite() || arm <= 0. {
                    return Err("Длина коромысла должна быть положительной.");
                }
                if self.cycle.lift / arm >= PI {
                    return Err(
                        "Коромысло поворачивается на 180° или больше. Увеличьте его длину или уменьшите ход.",
                    );
                }
            }
            Follower::Translating { offset: Some(e) } if !e.is_finite() => {
                return Err("Проверьте эксцентриситет e.");
            }
            _ => {}
        }
        if let Roller::Manual(r) = self.roller
            && (!r.is_finite() || r <= 0.)
        {
            return Err("Радиус ролика должен быть положительным.");
        }
        if let Some((axis, r)) = self.manual
            && (!axis.is_finite() || !r.is_finite() || r <= 0.)
        {
            return Err(
                "Проверьте заданные размеры. Радиус начальной шайбы должен быть положительным.",
            );
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Boundary {
    pub q: f64,
    pub d: Point,
    pub normal: Point,
    pub angle: f64,
    pub returning: bool,
}

impl Boundary {
    fn new(spec: Spec, q: f64, m: Motion, returning: bool, side: f64) -> Self {
        let psi = spec.follower.swing(m.s);
        let angle = psi
            + if side > 0. {
                spec.limit.to_radians()
            } else {
                PI - spec.limit.to_radians()
            };
        Self {
            q,
            d: spec.follower.d(m, spec.sign()),
            normal: unit(angle),
            angle,
            returning,
        }
    }

    pub fn family(self, spec: Spec, side: f64) -> [Self; 5] {
        let c = spec.cycle;
        let u = if self.returning {
            (c.work() - self.q) / c.fall.to_radians()
        } else {
            self.q / c.rise.to_radians()
        };
        let center = (u / 0.06)
            .floor()
            .clamp(0., 2.)
            .max(4. - ((1. - u) / 0.06).floor().max(0.));
        std::array::from_fn(|i| {
            if i == center as usize {
                return self;
            }
            let (q, m) = c.branch(
                self.returning,
                (u + 0.06 * (i as f64 - center)).clamp(0., 1.),
            );
            Self::new(spec, q, m, self.returning, side)
        })
    }

    pub fn distance(self, p: Point) -> f64 {
        self.normal.dot(p - self.d)
    }

    fn clip(self, points: &[Point], out: &mut Vec<Point>) {
        out.clear();
        let mut a = *points.last().unwrap();
        let mut u = self.distance(a);
        for &b in points {
            let v = self.distance(b);
            if (v <= 0.) != (u <= 0.) {
                out.push(a + (b - a) * (u / (u - v)));
            }
            if v <= 0. {
                out.push(b);
            }
            (a, u) = (b, v);
        }
    }
}

#[derive(Clone, Copy)]
struct Branch<'a> {
    returning: bool,
    samples: &'a [(f64, Motion)],
}

impl Branch<'_> {
    fn pair(self, spec: Spec, q: f64, m: Motion) -> [Boundary; 2] {
        [1., -1.].map(|s| Boundary::new(spec, q, m, self.returning, s))
    }

    fn refine(self, spec: Spec, point: Point, bounds: &mut Vec<Boundary>) -> bool {
        let mut changed = false;
        for side in [1., -1.] {
            let (q, m, d) = spec.cycle.maximum(self.samples, |q, m| {
                Boundary::new(spec, q, m, self.returning, side).distance(point)
            });
            if d > 1e-9 {
                bounds.extend(self.pair(spec, q, m));
                changed = true;
            }
        }
        changed
    }
}

#[derive(Debug)]
pub struct Region {
    pub apex: Point,
    pub polygon: Vec<Point>,
    pub borders: [Boundary; 2],
    pub r_min: f64,
}

impl Region {
    fn construct(
        spec: Spec,
        branches: &[Branch<'_>],
    ) -> Result<(Self, Vec<Boundary>), &'static str> {
        let mut bounds: Vec<_> = branches
            .iter()
            .flat_map(|leg| {
                leg.samples
                    .iter()
                    .flat_map(move |&(q, m)| leg.pair(spec, q, m))
            })
            .collect();
        let mut region = Self::solve(spec, &bounds)?;
        for _ in 0..6 {
            let mut changed = false;
            for leg in branches {
                changed |= leg.refine(spec, region.apex, &mut bounds);
            }
            if !changed {
                break;
            }
            region = Self::solve(spec, &bounds)?;
        }
        Ok((region, bounds))
    }

    fn solve(spec: Spec, bounds: &[Boundary]) -> Result<Self, &'static str> {
        let range = bounds
            .iter()
            .map(|b| b.d.len())
            .fold(spec.cycle.lift, f64::max)
            * 10000.;
        let mut polygon = vec![
            pt(-range, -range),
            pt(range, -range),
            pt(range, range),
            pt(-range, range),
        ];
        let mut out = Vec::new();
        for b in bounds {
            b.clip(&polygon, &mut out);
            if out.is_empty() {
                return Err(
                    "Область допустимого расположения оси пуста. Проверьте ход, фазовые углы и допустимый угол давления.",
                );
            }
            std::mem::swap(&mut polygon, &mut out);
        }
        let up = unit(spec.follower.swing(spec.cycle.lift) / 2.).normal();
        let apex = *polygon
            .iter()
            .max_by(|a, b| a.dot(up).total_cmp(&b.dot(up)))
            .unwrap();
        let borders = [0, 1].map(|i| {
            *bounds
                .iter()
                .skip(i)
                .step_by(2)
                .min_by(|a, b| a.distance(apex).abs().total_cmp(&b.distance(apex).abs()))
                .unwrap()
        });
        Ok(Self {
            apex,
            polygon,
            borders,
            r_min: (apex - spec.follower.b(0.)).len(),
        })
    }
}

#[derive(Debug)]
pub struct Solution {
    pub region: Region,
    pub directions: Option<[Region; 2]>,
    pub layout: Layout,
    pub r_limit: f64,
    pub r_upper: Option<f64>,
    pub limiting_line: Option<Boundary>,
    pub first_radius: f64,
    pub peak: (f64, f64),
    pub rho: f64,
    pub critical: (f64, Motion),
    pub roller: f64,
    pub roller_found: bool,
    pub bearing: Option<Bearing>,
}

impl Solution {
    pub fn can_draw_contact(&self, spec: Spec) -> bool {
        spec.roller == Roller::Point
            || (self.roller_found
                && !spec.cycle.hard_impact()
                && self.roller < self.rho
                && self.roller < self.layout.r0)
    }

    pub fn warning(&self, spec: Spec) -> Option<&'static str> {
        if spec.cycle.hard_impact() && spec.roller != Roller::Point {
            return Some(
                "Скорость меняется скачком. В изломе ЦПК нет единой нормали. Для построения КПК смените закон движения.",
            );
        }
        if !self.roller_found {
            return Some(
                "Для этого профиля нет ролика в пределах 0,25…0,4 r₀ и ниже 0,7ρmin. Измените размеры или закон движения.",
            );
        }
        if !self.can_draw_contact(spec) {
            return Some("Ролик заостряет или подрезает профиль. Уменьшите радиус ролика.");
        }
        if self.peak.1.abs().to_degrees() > spec.limit + 1e-6 {
            return Some(
                "Превышен допустимый угол давления. Проверьте положение оси или включите автоподбор.",
            );
        }
        if self.roller > 0. && self.roller >= 0.7 * self.rho {
            return Some(
                "Не выполнено условие rр < 0,7ρmin. Уменьшите радиус ролика или увеличьте r₀.",
            );
        }
        if self.roller > 0.
            && !(self.layout.r0 * 0.25..=self.layout.r0 * 0.4).contains(&self.roller)
        {
            return Some("Радиус ролика выходит за рекомендуемый диапазон от 0,25r₀ до 0,4r₀.");
        }
        None
    }
}

// On |O₂O₁| = a every half-plane gives an interval for φ₂₀.
// Intersect them before rounding r₀, since rounding a moves the center.
fn rocker_range(bounds: &[Boundary], arm: f64, axis: f64, swing: f64) -> Option<(f64, f64)> {
    let (mut lo, mut hi) = (0_f64, PI - swing);
    for line in bounds {
        let h = line.normal.dot(line.d) / axis;
        if h < -1. - 1e-12 {
            return None;
        }
        let alpha = h.clamp(-1., 1.).acos();
        lo = lo.max(alpha - line.angle);
        hi = hi.min(TAU - alpha - line.angle);
        if hi < lo - 1e-12 {
            return None;
        }
    }
    let radius = |a: f64| (unit(-a) * axis - pt(arm, 0.)).len();
    Some((radius(lo), radius(hi)))
}

fn center(spec: Spec, axis: f64, r: f64) -> Result<Layout, &'static str> {
    let center = match spec.follower {
        Follower::Rocker { arm } => {
            if axis <= 0. || r <= (axis - arm).abs() || r >= axis + arm {
                return Err("Для коромысла должно выполняться |aw − lт| < r₀ < aw + lт.");
            }
            let x = (axis * axis + arm * arm - r * r) / (2. * arm);
            let y = -(axis * axis - x * x).sqrt();
            if !y.is_finite() || (-y).atan2(x) + spec.cycle.lift / arm >= PI {
                return Err("Коромысло проходит через мёртвое положение. Проверьте ход и размеры.");
            }
            pt(x, y)
        }
        Follower::Translating { .. } => {
            if r <= axis.abs() {
                return Err("Радиус r₀ должен быть больше модуля эксцентриситета e.");
            }
            pt(-axis, -(r * r - axis * axis).sqrt())
        }
    };
    Ok(Layout {
        follower: spec.follower,
        sign: spec.sign(),
        center,
        r0: r,
    })
}

fn choose_layout(
    spec: Spec,
    region: &Region,
    bounds: &[Boundary],
) -> Result<(Layout, f64), &'static str> {
    match spec.follower {
        Follower::Translating { offset } => {
            let e = if let Some((e, _)) = spec.manual {
                e
            } else if let Some(e) = offset {
                e
            } else if region.apex.x.abs() < 1e-8 {
                0.
            } else {
                -region.apex.x.signum()
                    * ra40(region.apex.x.abs())
                        .next()
                        .ok_or("Эксцентриситет выходит за пределы ряда Ra40.")?
            };
            let s0 = bounds
                .iter()
                .map(|b| b.distance(pt(-e, 0.)) / b.normal.y)
                .fold(0., f64::max);
            let limit = e.hypot(s0);
            let r = if let Some((_, r)) = spec.manual {
                r
            } else {
                ra40(limit)
                    .find(|r| *r > e.abs())
                    .ok_or("Для r₀ нет подходящего размера в ряду Ra40.")?
            };
            Ok((center(spec, e, r)?, limit))
        }
        Follower::Rocker { arm } => {
            let range = |a| rocker_range(bounds, arm, a, spec.cycle.lift / arm);
            if let Some((axis, r)) = spec.manual {
                let layout = center(spec, axis, r)?;
                return Ok((layout, range(axis).map_or(f64::INFINITY, |v| v.0)));
            }
            for axis in ra40(region.apex.len()) {
                let Some((limit, upper)) = range(axis) else {
                    continue;
                };
                if let Some(r) = ra40(limit.max(region.r_min)).next()
                    && r <= upper + 1e-8
                    && let Ok(layout) = center(spec, axis, r)
                {
                    return Ok((layout, limit));
                }
            }
            Err("В ряду Ra40 нет пары a_w и r₀ внутри ОДР. Измените закон, ход или углы фаз.")
        }
    }
}

fn select_center(
    spec: Spec,
    region: &Region,
    branches: &[Branch<'_>],
    bounds: &mut Vec<Boundary>,
) -> Result<(Layout, f64), &'static str> {
    for _ in 0..8 {
        let (layout, limit) = choose_layout(spec, region, bounds)?;
        let upper = if let Follower::Rocker { arm } = spec.follower {
            rocker_range(bounds, arm, layout.axis(), spec.cycle.lift / arm)
                .and_then(|(_, hi)| center(spec, layout.axis(), hi).ok())
        } else {
            None
        };
        let Ok(at_limit) = center(spec, layout.axis(), limit) else {
            return Ok((layout, limit));
        };
        let mut changed = false;
        for leg in branches {
            changed |= leg.refine(spec, at_limit.center, bounds);
            if let Some(upper) = upper {
                changed |= leg.refine(spec, upper.center, bounds);
            }
            if spec.manual.is_none() {
                changed |= leg.refine(spec, layout.center, bounds);
            }
        }
        if !changed {
            return Ok((layout, limit));
        }
    }
    Err("Не удалось уточнить границу ОДР. Измените ход, фазовые углы или длину коромысла.")
}

fn tightest(c: Cycle, layout: Layout, samples: &[(f64, Motion)]) -> (f64, Motion, f64) {
    c.maximum(samples, |q, m| {
        let k = layout.profile(q, m).curvature(layout.sign);
        if k.is_finite() { k } else { f64::INFINITY }
    })
}

fn enlarge_for_roller(
    spec: Spec,
    first: Layout,
    region: &Region,
    branches: &[Branch<'_>],
    bounds: &mut Vec<Boundary>,
    samples: &[(f64, Motion)],
) -> Option<(Layout, f64)> {
    let c = spec.cycle;
    let try_axis = |axis: f64, lo: f64, hi: f64, bounds: &mut Vec<Boundary>| {
        for r in ra40(lo).take_while(|r| *r <= hi + 1e-8) {
            let Ok(layout) = center(spec, axis, r) else {
                continue;
            };
            if samples.iter().step_by(16).any(|&(q, m)| {
                let k = layout.profile(q, m).curvature(layout.sign);
                0.25 * r * k >= 0.7
            }) {
                continue;
            }
            let (_, _, k) = tightest(c, layout, samples);
            if spec.roller.select(r, 1. / k).is_none() {
                continue;
            }
            let trial = Spec {
                manual: Some((axis, r)),
                ..spec
            };
            let Ok((trial, limit)) = select_center(trial, region, branches, bounds) else {
                continue;
            };
            if r >= limit - 1e-8
                && branches.iter().all(|leg| {
                    c.maximum(leg.samples, |_, m| trial.pressure(m).abs()).2
                        <= spec.limit.to_radians() + 1e-9
                })
            {
                return Some((trial, limit));
            }
        }
        None
    };
    match spec.follower {
        Follower::Translating { .. } => {
            try_axis(first.axis(), first.r0 + 1e-7, f64::INFINITY, bounds)
        }
        Follower::Rocker { arm } => {
            for axis in ra40(first.axis()) {
                let Some((lo, hi)) = rocker_range(bounds, arm, axis, c.lift / arm) else {
                    continue;
                };
                if let Some(pair) = try_axis(axis, lo.max(region.r_min), hi, bounds) {
                    return Some(pair);
                }
            }
            None
        }
    }
}

pub fn calculate(spec: Spec) -> Result<Solution, &'static str> {
    spec.validate()?;
    let c = spec.cycle;
    let samples = c.samples(1440);
    if samples
        .iter()
        .any(|(_, m)| ![m.s, m.v, m.a].iter().all(|v| v.is_finite()))
    {
        return Err("Проверьте ход, фазовые углы и ординаты ускорения.");
    }
    let up = c.moving(&samples, false);
    let down = c.moving(&samples, true);
    let legs = [
        Branch {
            returning: false,
            samples: &up,
        },
        Branch {
            returning: true,
            samples: &down,
        },
    ];
    let branches = if spec.reversible {
        &legs[..]
    } else {
        &legs[..1]
    };
    let (region, mut bounds) = Region::construct(spec, branches)?;
    let directions = if spec.reversible {
        let mut single = [
            Region::construct(spec, &legs[..1])?.0,
            Region::construct(spec, &legs[1..])?.0,
        ];
        if spec.clockwise {
            single.swap(0, 1);
        }
        Some(single)
    } else {
        None
    };
    let (mut layout, mut r_limit) = select_center(spec, &region, branches, &mut bounds)?;
    let first_radius = layout.r0;
    let mut critical = tightest(c, layout, &samples);
    if spec.manual.is_none()
        && !c.hard_impact()
        && spec.roller.select(layout.r0, 1. / critical.2).is_none()
        && let Some(larger) =
            enlarge_for_roller(spec, layout, &region, branches, &mut bounds, &samples)
    {
        (layout, r_limit) = larger;
        critical = tightest(c, layout, &samples);
    }
    let limiting_line = center(spec, layout.axis(), r_limit).ok().and_then(|limit| {
        bounds
            .iter()
            .min_by(|a, b| {
                a.distance(limit.center)
                    .abs()
                    .total_cmp(&b.distance(limit.center).abs())
            })
            .copied()
    });
    let mut peak = (0., 0_f64);
    for leg in branches {
        let (q, m, v) = c.maximum(leg.samples, |_, m| layout.pressure(m).abs());
        if v > peak.1.abs() {
            peak = (q, layout.pressure(m));
        }
    }
    let (q, m, max_k) = critical;
    if !max_k.is_finite() || max_k <= 0. {
        return Err("Вырожденная касательная к центровому профилю. Измените размеры.");
    }
    let rho = 1. / max_k;
    let selected = spec.roller.select(layout.r0, rho);
    let r_upper = match spec.follower {
        Follower::Rocker { arm } => {
            rocker_range(&bounds, arm, layout.axis(), c.lift / arm).map(|range| range.1)
        }
        Follower::Translating { .. } => None,
    };
    let (roller, bearing) = selected.unwrap_or((0., None));
    Ok(Solution {
        region,
        directions,
        layout,
        r_limit,
        r_upper,
        limiting_line,
        first_radius,
        peak,
        rho,
        critical: (q, m),
        roller,
        roller_found: selected.is_some(),
        bearing,
    })
}
