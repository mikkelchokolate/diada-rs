use std::f64::consts::{FRAC_PI_2, PI, TAU};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    Trapezoid,
    Rectangle,
    Linear,
    Cosine,
    Triangle,
    Sine,
    Harmonic,
    Uniform,
}

impl Shape {
    pub const ALL: [Self; 8] = [
        Self::Trapezoid,
        Self::Rectangle,
        Self::Linear,
        Self::Cosine,
        Self::Triangle,
        Self::Sine,
        Self::Harmonic,
        Self::Uniform,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Trapezoid => "Трапецеидальный",
            Self::Rectangle => "Меандровый",
            Self::Linear => "Линейный",
            Self::Cosine => "Косинусоидальный",
            Self::Triangle => "Треугольный",
            Self::Sine => "Синусоидальный",
            Self::Harmonic => "Гармонический",
            Self::Uniform => "С жёсткими ударами",
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Motion {
    pub s: f64,
    pub v: f64,
    pub a: f64,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Law {
    pub shape: Shape,
    pub ratio: f64,
    pub split: f64,
    pub coast: f64,
}

impl Default for Law {
    fn default() -> Self {
        Self {
            shape: Shape::Trapezoid,
            ratio: 4. / 3.,
            split: 0.5,
            coast: 0.,
        }
    }
}

impl Law {
    pub fn spans(self) -> (f64, f64) {
        if self.shape == Shape::Uniform {
            return (0., 0.);
        }
        let moving = 1. - self.coast;
        (moving * self.split, moving * (1. - self.split))
    }

    // t runs from the stationary end of a lobe towards its peak speed.
    pub fn primitive(self, t: f64, braking: bool) -> Motion {
        let (s, v, a) = match self.shape {
            Shape::Trapezoid => {
                let (p, q) = if braking {
                    (self.ratio, 1.)
                } else {
                    (1., self.ratio)
                };
                let k = 1. / (p + q);
                (
                    k * t * t * (p + (q - p) * t / 3.),
                    k * t * (2. * p + (q - p) * t),
                    2. * k * (p + (q - p) * t),
                )
            }
            Shape::Rectangle => (t * t / 2., t, 1.),
            Shape::Linear => (t * t * (1. - t / 3.), t * (2. - t), 2. * (1. - t)),
            Shape::Cosine => {
                let (sin, cos) = (FRAC_PI_2 * t).sin_cos();
                ((1. - cos) / FRAC_PI_2, sin, FRAC_PI_2 * cos)
            }
            Shape::Triangle if t < 0.5 => (2. * t.powi(3) / 3., 2. * t * t, 4. * t),
            Shape::Triangle => {
                let b = 1. - t;
                (t - 0.5 + 2. * b.powi(3) / 3., 1. - 2. * b * b, 4. * b)
            }
            Shape::Sine => {
                let (sin, cos) = (PI * t).sin_cos();
                ((t - sin / PI) / 2., (1. - cos) / 2., FRAC_PI_2 * sin)
            }
            Shape::Harmonic => {
                let (sin, cos) = (TAU * t).sin_cos();
                (
                    t * t / 2. + (cos - 1.) / (TAU * TAU),
                    t - sin / TAU,
                    1. - cos,
                )
            }
            Shape::Uniform => (t, 1., 0.),
        };
        Motion { s, v, a }
    }

    pub fn factor(self) -> f64 {
        if self.shape == Shape::Uniform {
            return 1.;
        }
        let (p, b) = self.spans();
        1. / (p * self.primitive(1., false).s + self.coast + b * self.primitive(1., true).s)
    }

    pub fn normalized(self, u: f64) -> Motion {
        let u = u.clamp(0., 1.);
        if self.shape == Shape::Uniform {
            return self.primitive(u, false);
        }
        let (p, b) = self.spans();
        let k = self.factor();
        if u < p - 1e-13 {
            let g = self.primitive(u / p, false);
            Motion {
                s: k * p * g.s,
                v: k * g.v,
                a: k * g.a / p,
            }
        } else if u < 1. - b - 1e-13 {
            Motion {
                s: k * (p * self.primitive(1., false).s + u - p),
                v: k,
                a: 0.,
            }
        } else {
            let g = self.primitive((1. - u) / b, true);
            Motion {
                s: 1. - k * b * g.s,
                v: k * g.v,
                a: -k * g.a / b,
            }
        }
    }

    fn validate(self) -> Result<(), &'static str> {
        if self.shape == Shape::Uniform {
            return Ok(());
        }
        if !(0.01..=0.99).contains(&self.split) || !(0.0..=0.95).contains(&self.coast) {
            return Err(
                "Доля разгона должна быть от 0,01 до 0,99. Участок постоянной скорости не может превышать 0,95 фазы.",
            );
        }
        if self.shape == Shape::Trapezoid && (!self.ratio.is_finite() || self.ratio <= 0.) {
            return Err("Отношение ординат ускорения должно быть положительным.");
        }
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Cycle {
    pub lift: f64,
    pub rpm: f64,
    pub rise: f64,
    pub dwell: f64,
    pub fall: f64,
    pub up: Law,
    pub down: Law,
}

impl Default for Cycle {
    fn default() -> Self {
        Self {
            lift: 32.,
            rpm: 450.,
            rise: 77.5,
            dwell: 0.,
            fall: 77.5,
            up: Law::default(),
            down: Law::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Rise,
    Far,
    Return,
    Near,
}

impl Phase {
    pub fn name(self) -> &'static str {
        match self {
            Self::Rise => "Удаление",
            Self::Far => "Дальний выстой",
            Self::Return => "Сближение",
            Self::Near => "Ближний выстой",
        }
    }
}

impl Cycle {
    pub fn validate(self) -> Result<(), &'static str> {
        if !(self.lift as f32).is_finite() || self.lift <= 0. {
            return Err("Задайте положительный ход hB.");
        }
        if !self.omega().is_finite() || self.rpm <= 0. {
            return Err("Частота вращения должна быть положительной.");
        }
        if !self.work().is_finite() || self.rise <= 0. || self.fall <= 0. || self.dwell < 0. {
            return Err(
                "Задайте положительные углы удаления и сближения. Дальний выстой может быть равен нулю.",
            );
        }
        if self.work() > TAU + 1e-12 {
            return Err("Сумма углов удаления, дальнего выстоя и сближения превышает 360°.");
        }
        if self.rise.min(self.fall) < 1e-6 {
            return Err("Углы удаления и сближения слишком малы для точного построения.");
        }
        self.up.validate()?;
        self.down.validate()
    }

    pub fn omega(self) -> f64 {
        TAU * self.rpm / 60.
    }

    pub fn work(self) -> f64 {
        (self.rise + self.dwell + self.fall).to_radians()
    }

    pub fn phase(self, q: f64) -> Phase {
        if q < self.rise.to_radians() {
            Phase::Rise
        } else if q < (self.rise + self.dwell).to_radians() {
            Phase::Far
        } else if q < self.work() {
            Phase::Return
        } else {
            Phase::Near
        }
    }

    pub fn leg(self, q: f64) -> Option<(Law, f64, f64)> {
        match self.phase(q) {
            Phase::Rise => Some((self.up, q / self.rise.to_radians(), self.rise.to_radians())),
            Phase::Return => Some((
                self.down,
                (self.work() - q) / self.fall.to_radians(),
                -self.fall.to_radians(),
            )),
            _ => None,
        }
    }

    pub fn at(self, q: f64) -> Motion {
        if let Some((law, u, span)) = self.leg(q) {
            self.scale(law, u, span)
        } else {
            Motion {
                s: if self.phase(q) == Phase::Far {
                    self.lift
                } else {
                    0.
                },
                ..Motion::default()
            }
        }
    }

    fn scale(self, law: Law, u: f64, span: f64) -> Motion {
        let g = law.normalized(u);
        Motion {
            s: self.lift * g.s,
            v: self.lift * g.v / span,
            a: self.lift * g.a / span.powi(2),
        }
    }

    pub fn branch(self, returning: bool, u: f64) -> (f64, Motion) {
        if returning {
            let span = self.fall.to_radians();
            (self.work() - span * u, self.scale(self.down, u, -span))
        } else {
            let span = self.rise.to_radians();
            (span * u, self.scale(self.up, u, span))
        }
    }

    pub fn stations(self) -> impl Iterator<Item = f64> {
        let rise = (0..=6).map(move |i| self.rise.to_radians() * i as f64 / 6.);
        let first = if self.dwell > 0. { 0 } else { 1 };
        let fall =
            (first..=6).map(move |i| self.work() - self.fall.to_radians() * (6 - i) as f64 / 6.);
        rise.chain(fall)
    }

    pub fn knots(self) -> Vec<f64> {
        let mut points = vec![
            0.,
            self.rise.to_radians(),
            (self.rise + self.dwell).to_radians(),
            self.work(),
            TAU,
        ];
        for (law, base, span) in [
            (self.up, 0., self.rise.to_radians()),
            (self.down, self.work(), -self.fall.to_radians()),
        ] {
            let (p, b) = law.spans();
            for u in [p / 2., p, 1. - b, 1. - b / 2.] {
                points.push(base + span * u);
            }
        }
        points.sort_by(f64::total_cmp);
        points.dedup_by(|a, b| (*a - *b).abs() < 1e-12);
        points
    }

    pub fn samples(self, steps: usize) -> Vec<(f64, Motion)> {
        let mut result = Vec::with_capacity(steps + 40);
        for span in self.knots().windows(2) {
            let (a, b) = (span[0], span[1]);
            let n = (((b - a) / TAU * steps as f64).round() as usize).max(12);
            for i in 0..=n {
                let q = if i == n {
                    b
                } else {
                    a + (b - a) * i as f64 / n as f64
                };
                let eps = (b - a) * 1e-9;
                let mut m = self.at(q.clamp(a + eps, b - eps));
                if i == 0 || i == n {
                    let exact = self.at(q);
                    m.s = exact.s;
                    if (m.v - exact.v).abs() < 1e-6 {
                        m.v = exact.v;
                    }
                }
                result.push((q, m));
            }
        }
        result
    }

    pub fn hard_impact(self) -> bool {
        [self.up.shape, self.down.shape].contains(&Shape::Uniform)
    }

    pub fn moving(self, samples: &[(f64, Motion)], returning: bool) -> Vec<(f64, Motion)> {
        let (start, end) = if returning {
            ((self.rise + self.dwell).to_radians(), self.work())
        } else {
            (0., self.rise.to_radians())
        };
        let i = samples
            .partition_point(|(q, _)| *q <= start + 1e-12)
            .saturating_sub(1);
        let j = samples.partition_point(|(q, _)| *q < end - 1e-12);
        let mut points = samples[i..=j.min(samples.len() - 1)].to_vec();
        let law = if returning { self.down } else { self.up };
        if law.shape == Shape::Uniform {
            let near = Motion::default();
            let far = Motion {
                s: self.lift,
                ..near
            };
            points.insert(0, (start, if returning { far } else { near }));
            points.push((end, if returning { near } else { far }));
        }
        points
    }

    // Consecutive samples at the same angle are the two limits at a jump.
    // Refine extrema inside each smooth interval, never across that jump.
    pub fn maximum(
        self,
        samples: &[(f64, Motion)],
        value: impl Fn(f64, Motion) -> f64,
    ) -> (f64, Motion, f64) {
        let mut best = (0., Motion::default(), f64::NEG_INFINITY);
        let mut last = f64::NEG_INFINITY;
        let mut before = f64::NEG_INFINITY;
        for (i, &(q, m)) in samples.iter().chain(samples.last()).enumerate() {
            let v = value(q, m);
            if v > best.2 {
                best = (q, m, v);
            }
            if i >= 1 {
                let mid = samples[i - 1].0;
                let start = if i >= 2 { samples[i - 2].0 } else { mid };
                let left = start == mid || last >= before;
                let right = q == mid || last >= v;
                if left && right && ((mid > start && last > before) || (q > mid && last > v)) {
                    let (mut lo, mut hi) = (start, q);
                    for _ in 0..44 {
                        let d = (hi - lo) / 3.;
                        let (a, b) = (lo + d, hi - d);
                        if value(a, self.at(a)) > value(b, self.at(b)) {
                            hi = b;
                        } else {
                            lo = a;
                        }
                    }
                    let x = (lo + hi) * 0.5;
                    let r = self.at(x);
                    let y = value(x, r);
                    if y > best.2 {
                        best = (x, r, y);
                    }
                }
            }
            before = last;
            last = v;
        }
        best
    }
}
