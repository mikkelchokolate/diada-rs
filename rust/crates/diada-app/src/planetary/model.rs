use super::{drives::Drive, smirnov::VelocityPlan};
use std::f64::consts::PI;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Method {
    Willis,
    Smirnov,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Layout {
    Simple,
    Mixed,
    Internal,
    External,
}

impl Layout {
    pub const ALL: [Self; 4] = [Self::Simple, Self::Mixed, Self::Internal, Self::External];

    pub fn name(self) -> &'static str {
        match self {
            Self::Simple => "Однорядная",
            Self::Mixed => "Двухрядная · смешанное зацепление",
            Self::Internal => "Двухрядная · два внутренних",
            Self::External => "Двухрядная · два внешних",
        }
    }

    pub fn first_internal(self) -> bool {
        self == Self::Internal
    }
    pub fn last_internal(self) -> bool {
        self != Self::External
    }
}

#[derive(Clone, Copy)]
pub(super) struct Teeth {
    pub first: i32,
    pub planet: i32,
    pub step: i32,
    pub last: i32,
}

#[derive(Clone)]
pub(super) struct Stage {
    pub layout: Layout,
    pub teeth: Teeth,
    pub planets: i32,
    pub carrier_input: bool,
    pub module_mm: f64,
    pub target: f64,
}

pub(super) struct Solution {
    pub ratio: f64,
    // Angular speeds per unit of input speed.
    pub first: f64,
    pub carrier: f64,
    pub planet: f64,
    pub center_mm: f64,
}

fn gcd(mut a: i32, mut b: i32) -> i32 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

impl Stage {
    pub fn example(layout: Layout) -> Self {
        let (first, planet, step, last, target) = match layout {
            Layout::Simple => (19, 35, 35, 89, 5.5),
            Layout::Mixed => (18, 42, 30, 90, 8.0),
            Layout::Internal => (86, 26, 27, 87, 40.0),
            Layout::External => (93, 63, 64, 92, 40.0),
        };
        Self {
            layout,
            teeth: Teeth {
                first,
                planet,
                step,
                last,
            },
            planets: match layout {
                Layout::Simple | Layout::Mixed => 3,
                Layout::Internal | Layout::External => 2,
            },
            carrier_input: matches!(layout, Layout::Internal | Layout::External),
            module_mm: 2.0,
            target,
        }
    }

    pub fn second_planet(&self) -> i32 {
        if self.layout == Layout::Simple {
            self.teeth.planet
        } else {
            self.teeth.step
        }
    }

    pub fn wheels(&self) -> impl Iterator<Item = (&'static str, i32)> {
        let teeth = self.teeth;
        [teeth.first, teeth.planet]
            .into_iter()
            .chain((self.layout != Layout::Simple).then_some(teeth.step))
            .chain([teeth.last])
            .zip(["₁", "₂", "₃", "₄"])
            .map(|(z, index)| (index, z))
    }

    pub(super) fn span(&self) -> i32 {
        let Teeth { first, planet, .. } = self.teeth;
        if self.layout.first_internal() {
            first - planet
        } else {
            first + planet
        }
    }

    // Willis with the last central wheel fixed. Keep the difference exact near u₁H = 0.
    fn willis(&self) -> (i32, i32) {
        let Teeth {
            first,
            planet,
            last,
            ..
        } = self.teeth;
        let denom = first * self.second_planet();
        let product = planet * last;
        let diff = if self.layout.first_internal() == self.layout.last_internal() {
            denom - product
        } else {
            denom + product
        };
        (diff, denom)
    }

    pub(super) fn ratio(&self) -> Option<f64> {
        let (diff, denom) = self.willis();
        (diff != 0).then(|| {
            if self.carrier_input {
                f64::from(denom) / f64::from(diff)
            } else {
                f64::from(diff) / f64::from(denom)
            }
        })
    }

    pub fn willis_substitution(&self) -> String {
        let t = self.teeth;
        if self.layout == Layout::Simple {
            format!("1 + {} / {}", t.last, t.first)
        } else {
            let sign = if self.layout == Layout::Mixed {
                "+"
            } else {
                "−"
            };
            format!(
                "1 {sign} ({} × {}) / ({} × {})",
                t.planet, t.last, t.first, t.step
            )
        }
    }

    pub(super) fn validate(&self) -> Result<(), &'static str> {
        let Teeth {
            first,
            planet,
            last,
            ..
        } = self.teeth;
        let step = self.second_planet();
        let span = self.span();
        if self.planets < 1 || self.module_mm <= 0.0 || !self.module_mm.is_finite() {
            return Err("Модуль и число сателлитов должны быть положительными.");
        }
        for (center, pinion, internal) in [
            (first, planet, self.layout.first_internal()),
            (last, step, self.layout.last_internal()),
        ] {
            if internal && (center <= 85 || pinion <= 20 || center - pinion <= 8) {
                return Err(
                    "Внутреннее зацепление требует более 85 зубьев у венца, более 20 у сателлита и разность более 8.",
                );
            }
            if !internal && (center < 18 || pinion < 18) {
                return Err(
                    "Для внешнего зацепления без подрезания нужно не менее 18 зубьев на каждом колесе.",
                );
            }
        }
        let last_span = if self.layout.last_internal() {
            last - step
        } else {
            last + step
        };
        if span != last_span {
            return Err(
                "Нарушена соосность. Межосевые расстояния двух зацеплений должны совпадать.",
            );
        }
        if self.planets > 1
            && f64::from(planet.max(step) + 2)
                >= f64::from(span) * (PI / f64::from(self.planets)).sin()
        {
            return Err(
                "Нарушено соседство. Окружности вершин соседних сателлитов пересекаются или касаются.",
            );
        }
        // Equally spaced, identically clocked planet blocks can be indexed by whole teeth.
        if self.willis().0 % (self.planets * gcd(planet, step)) != 0 {
            return Err(
                "Нарушено условие сборки. Блоки сателлитов не входят в оба зацепления при равном угловом шаге.",
            );
        }
        Ok(())
    }

    pub fn solve(&self) -> Result<Solution, &'static str> {
        self.validate()?;
        let Teeth { first, planet, .. } = self.teeth;
        let ratio = self.ratio().ok_or("Вырожденная схема. При этих зубьях передача движения между колесом 1 и водилом невозможна.")?;
        let (first_speed, carrier) = if self.carrier_input {
            (1.0 / ratio, 1.0)
        } else {
            (1.0, 1.0 / ratio)
        };
        let sense = if self.layout.first_internal() {
            1.0
        } else {
            -1.0
        };
        Ok(Solution {
            ratio,
            first: first_speed,
            carrier,
            planet: carrier
                + sense * f64::from(first) / f64::from(planet) * (first_speed - carrier),
            center_mm: self.module_mm * f64::from(self.span()) / 2.0,
        })
    }

    pub fn error_pct(&self, ratio: f64) -> f64 {
        ((ratio - self.target) / self.target).abs() * 100.0
    }

    pub fn assembly_index(&self) -> i32 {
        self.willis().0.abs() / (self.planets * gcd(self.teeth.planet, self.second_planet()))
    }

    pub fn synthesize(&self) -> Option<Teeth> {
        const LIMIT: i32 = 150;
        if !self.target.is_finite() || self.target == 0.0 {
            return None;
        }
        let mut candidate = self.clone();
        let mut best = None;
        let mut best_score = (i32::MAX, f64::INFINITY);
        for first in 18..=LIMIT {
            for planet in 18..=LIMIT {
                candidate.teeth.first = first;
                candidate.teeth.planet = planet;
                let span = candidate.span();
                if span <= 0 || span + planet > best_score.0 {
                    continue;
                }
                let steps = if self.layout == Layout::Simple {
                    planet..=planet
                } else {
                    18..=LIMIT
                };
                for step in steps {
                    let last = if self.layout.last_internal() {
                        span + step
                    } else {
                        span - step
                    };
                    let envelope = first.max(last).max(span + planet.max(step));
                    if !(18..=LIMIT).contains(&last) || envelope > best_score.0 {
                        continue;
                    }
                    candidate.teeth = Teeth {
                        first,
                        planet,
                        step,
                        last,
                    };
                    let Some(ratio) = candidate.ratio() else {
                        continue;
                    };
                    let error = self.error_pct(ratio);
                    if error > 5.0 + 1e-10 || (envelope, error) >= best_score {
                        continue;
                    }
                    if self.layout == Layout::Simple
                        && (gcd(first, planet) != 1
                            || gcd(first, last) != 1
                            || gcd(planet, last) != 1)
                    {
                        continue;
                    }
                    if candidate.solve().is_ok() {
                        best_score = (envelope, error);
                        best = Some(candidate.teeth);
                    }
                }
            }
        }
        best
    }
}

impl Method {
    pub(super) fn train_ratio(self, stages: &[Drive]) -> Option<f64> {
        stages.iter().try_fold(1.0, |total, stage| {
            let ratio = stage.ratio(self)?;
            let product = total * ratio;
            (product != 0.0 && product.is_finite()).then_some(product)
        })
    }

    pub fn planetary_ratio(self, stage: &Stage) -> Option<f64> {
        Some(match self {
            Self::Willis => stage.solve().ok()?.ratio,
            Self::Smirnov => VelocityPlan::new(stage).ok()?.ratio(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-10, "{a} != {b}");
    }

    #[test]
    fn lecture_example_and_tooth_search() {
        let stage = Stage::example(Layout::Simple);
        let t = stage.synthesize().unwrap();
        assert_eq!((t.first, t.planet, t.last), (19, 35, 89));
        let s = stage.solve().unwrap();
        near(s.ratio, 108.0 / 19.0);
        near(s.center_mm, 54.0);
        near(1500.0 / s.ratio, 263.8888888888889);
        assert_eq!(stage.assembly_index(), 36);
    }

    #[test]
    fn both_mesh_constraints_hold_for_each_layout_and_input() {
        for (layout, normal) in [
            (Layout::Simple, 108.0 / 19.0),
            (Layout::Mixed, 8.0),
            (Layout::Internal, 38.7),
            (Layout::External, 496.0 / 13.0),
        ] {
            let mut stage = Stage::example(layout);
            near(stage.solve().unwrap().ratio, normal);
            for carrier_input in [false, true] {
                stage.carrier_input = carrier_input;
                let s = stage.solve().unwrap();
                let t = stage.teeth;
                let sign = |internal| if internal { 1.0 } else { -1.0 };
                near(
                    (s.planet - s.carrier) * f64::from(t.planet),
                    sign(layout.first_internal()) * (s.first - s.carrier) * f64::from(t.first),
                );
                near(
                    (s.planet - s.carrier) * f64::from(stage.second_planet()),
                    sign(layout.last_internal()) * (-s.carrier) * f64::from(t.last),
                );
            }
            let mut found = Stage::example(layout);
            found.teeth = found.synthesize().unwrap();
            assert!(found.error_pct(found.solve().unwrap().ratio) <= 5.0 + 1e-10);
        }
    }

    #[test]
    fn invalid_geometry_and_impossible_targets_do_not_produce_results() {
        let simple = Stage::example(Layout::Simple);
        let mut stage = simple.clone();
        stage.teeth.last = 90;
        assert!(stage.solve().err().unwrap().contains("соосность"));
        stage.teeth.last = 85;
        assert!(stage.solve().err().unwrap().contains("Внутреннее"));
        stage = simple;
        stage.planets = 5;
        assert!(stage.solve().err().unwrap().contains("соседство"));
        stage.planets = 1;
        assert!(stage.solve().is_ok());
        stage.target = -8.0;
        assert!(stage.synthesize().is_none());
        let mut compound = Stage::example(Layout::Mixed);
        compound.planets = 7;
        compound.teeth = Teeth {
            first: 100,
            planet: 18,
            step: 21,
            last: 139,
        };
        assert!(compound.solve().err().unwrap().contains("сборки"));
        let mut locked = Stage::example(Layout::External);
        locked.teeth = Teeth {
            first: 60,
            planet: 24,
            step: 24,
            last: 60,
        };
        assert!(locked.solve().err().unwrap().contains("Вырожденная"));
        for method in [Method::Willis, Method::Smirnov] {
            assert!(
                method
                    .train_ratio(&[stage.clone().into(), locked.clone().into()])
                    .is_none()
            );
        }
    }

    #[test]
    fn negative_ratio_and_series_connection_preserve_direction() {
        let mut stage = Stage::example(Layout::Internal);
        stage.teeth = Teeth {
            first: 87,
            planet: 27,
            step: 26,
            last: 86,
        };
        near(stage.solve().unwrap().ratio, -37.7);
        stage.target = -40.0;
        let mut found = stage.clone();
        found.teeth = found.synthesize().unwrap();
        assert!(found.error_pct(found.solve().unwrap().ratio) <= 5.0);
        let train = [Stage::example(Layout::Mixed).into(), stage.into()];
        for method in [Method::Willis, Method::Smirnov] {
            near(method.train_ratio(&train).unwrap(), 8.0 * -37.7);
        }
    }
}
