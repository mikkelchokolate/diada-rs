use super::*;
use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;

pub(super) fn number(s: &str) -> Option<f64> {
    let parse = |part: &str| {
        part.trim()
            .replace(',', ".")
            .replace('−', "-")
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
    };
    let value = if let Some((a, b)) = s.split_once('/') {
        parse(a)? / parse(b)?
    } else {
        parse(s)?
    };
    value.is_finite().then_some(value)
}

pub(super) fn length_mm(s: &str) -> Option<f64> {
    let s = s.trim();
    for (unit, multiplier) in [
        ("мм", 1.),
        ("см", 10.),
        ("м", 1000.),
        ("mm", 1.),
        ("cm", 10.),
        ("m", 1000.),
    ] {
        if let Some(value) = s.strip_suffix(unit) {
            let v = number(value)? * multiplier;
            return v.is_finite().then_some(v);
        }
    }
    number(s)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub(super) enum PhaseInput {
    #[default]
    Work,
    Near,
    Separate,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Phases {
    pub mode: PhaseInput,
    pub total: String,
    pub far: String,
    pub share: String,
    pub rise: String,
    pub fall: String,
}

impl Default for Phases {
    fn default() -> Self {
        Self {
            mode: PhaseInput::Work,
            total: String::new(),
            far: "0".into(),
            share: "1/2".into(),
            rise: String::new(),
            fall: String::new(),
        }
    }
}

impl Phases {
    pub fn angles(&self) -> Result<(f64, f64, f64), &'static str> {
        let far = number(&self.far).ok_or("Укажите дальний выстой. Если его нет, введите 0.")?;
        if far < 0. {
            return Err("Дальний выстой не может быть отрицательным.");
        }
        let (rise, fall) = match self.mode {
            PhaseInput::Separate => (
                number(&self.rise).ok_or("Введите угол удаления.")?,
                number(&self.fall).ok_or("Введите угол сближения.")?,
            ),
            mode => {
                let work = if mode == PhaseInput::Near {
                    360. - number(&self.total).ok_or("Введите угол ближнего выстоя.")?
                } else {
                    number(&self.total).ok_or("Введите рабочий угол кулачка.")?
                };
                if work <= far {
                    return Err("Рабочий угол должен быть больше дальнего выстоя.");
                }
                let share = number(&self.share)
                    .filter(|v| *v > 0. && *v < 1.)
                    .ok_or("Доля удаления должна быть больше 0 и меньше 1.")?;
                let travel = work - far;
                (travel * share, travel * (1. - share))
            }
        };
        if rise <= 0. || fall <= 0. {
            return Err("Удаление и сближение должны занимать больше 0°.");
        }
        if rise + fall + far > 360. + 1e-10 {
            return Err("Сумма фаз превышает 360°. Проверьте углы.");
        }
        Ok((rise, far, fall))
    }

    pub fn switch(&mut self, mode: PhaseInput) {
        if self.mode == mode {
            return;
        }
        if let Ok((rise, far, fall)) = self.angles() {
            if mode == PhaseInput::Separate {
                self.rise = fmt(rise, 12);
                self.fall = fmt(fall, 12);
            } else {
                let work = rise + far + fall;
                self.total = fmt(
                    if mode == PhaseInput::Near {
                        360. - work
                    } else {
                        work
                    },
                    12,
                );
                self.share = if rise == fall {
                    "1/2".into()
                } else {
                    fmt(rise / (rise + fall), 12)
                };
            }
        } else if self.mode != PhaseInput::Separate && mode != PhaseInput::Separate {
            self.total.clear();
        }
        self.mode = mode;
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct LawInput {
    pub shape: Option<Shape>,
    pub ratio: String,
    pub split: f64,
    pub coast: f64,
}

impl Default for LawInput {
    fn default() -> Self {
        Self {
            shape: None,
            ratio: String::new(),
            split: 0.5,
            coast: 0.,
        }
    }
}

impl LawInput {
    pub fn law(&self) -> Result<Law, &'static str> {
        let shape = self.shape.ok_or("Выберите закон движения.")?;
        let mut law = Law {
            shape,
            ..Law::default()
        };
        if shape != Shape::Uniform {
            law.split = self.split;
            law.coast = self.coast;
        }
        if matches!(shape, Shape::Rectangle | Shape::Trapezoid) {
            let k = number(&self.ratio)
                .filter(|k| *k > 0.)
                .ok_or("Введите положительное отношение ускорений.")?;
            if shape == Shape::Rectangle {
                law.split = 1. / (1. + k);
            } else {
                law.ratio = k;
            }
        }
        Ok(law)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Condition {
    pub rocker: bool,
    pub lift: String,
    pub swing: bool,
    pub arm: String,
    pub offset: String,
    pub auto_offset: bool,
    pub speed: String,
    pub omega: bool,
    pub limit: String,
    pub clockwise: bool,
    pub reversible: bool,
    pub phases: Phases,
    pub up: LawInput,
    pub down: Option<LawInput>,
    pub manual: Option<(String, String)>,
    pub roller: Roller,
}

impl Default for Condition {
    fn default() -> Self {
        Self {
            rocker: false,
            lift: String::new(),
            swing: false,
            arm: String::new(),
            offset: "0".into(),
            auto_offset: false,
            speed: String::new(),
            omega: false,
            limit: String::new(),
            clockwise: false,
            reversible: false,
            phases: Phases::default(),
            up: LawInput::default(),
            down: None,
            manual: None,
            roller: Roller::default(),
        }
    }
}

impl Condition {
    pub fn spec(&self) -> Result<Spec, &'static str> {
        let mut lift = if self.rocker && self.swing {
            number(&self.lift).ok_or("Введите угол качания коромысла.")?
        } else {
            length_mm(&self.lift).ok_or("Введите ход толкателя.")?
        };
        let follower = if self.rocker {
            let arm = length_mm(&self.arm).ok_or("Введите длину коромысла.")?;
            if self.swing {
                lift = arm * lift.to_radians();
            }
            Follower::Rocker { arm }
        } else {
            let offset = if self.auto_offset || self.manual.is_some() {
                None
            } else {
                Some(length_mm(&self.offset).ok_or("Укажите смещение e или включите подбор.")?)
            };
            Follower::Translating { offset }
        };
        let rpm = if self.omega {
            number(&self.speed).ok_or("Введите угловую скорость кулачка.")? * 60. / TAU
        } else {
            number(&self.speed).ok_or("Введите частоту вращения кулачка.")?
        };
        let limit = number(&self.limit).ok_or("Укажите допустимый угол давления.")?;
        let (rise, dwell, fall) = self.phases.angles()?;
        let up = self.up.law()?;
        let down = self
            .down
            .as_ref()
            .map(LawInput::law)
            .transpose()?
            .unwrap_or(up);
        let spec = Spec {
            cycle: Cycle {
                lift,
                rpm,
                rise,
                dwell,
                fall,
                up,
                down,
            },
            follower,
            limit,
            clockwise: self.clockwise,
            reversible: self.reversible,
            manual: if let Some((axis, radius)) = &self.manual {
                Some((
                    length_mm(axis).ok_or(if self.rocker {
                        "Задайте межосевое расстояние."
                    } else {
                        "Введите смещение e."
                    })?,
                    length_mm(radius).ok_or("Задайте радиус начальной шайбы.")?,
                ))
            } else {
                None
            },
            roller: self.roller,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn set_rocker(&mut self, rocker: bool) {
        if self.rocker != rocker {
            if self.swing {
                self.set_swing(false);
            }
            self.rocker = rocker;
            self.manual = None;
        }
    }

    pub fn set_swing(&mut self, swing: bool) {
        if self.swing != swing {
            let value = if swing {
                length_mm(&self.lift)
            } else {
                number(&self.lift)
            };
            self.lift = match (value, length_mm(&self.arm)) {
                (Some(value), Some(arm)) if arm > 0. => fmt(
                    if swing {
                        (value / arm).to_degrees()
                    } else {
                        arm * value.to_radians()
                    },
                    12,
                ),
                _ => String::new(),
            };
            self.swing = swing;
        }
    }

    pub fn set_omega(&mut self, omega: bool) {
        if self.omega != omega {
            if let Some(value) = number(&self.speed) {
                let k = TAU / 60.;
                self.speed = fmt(if omega { value * k } else { value / k }, 12);
            }
            self.omega = omega;
        }
    }

    pub fn example_75v() -> Self {
        Self {
            rocker: true,
            lift: "32".into(),
            arm: "100".into(),
            speed: "450".into(),
            limit: "35".into(),
            reversible: true,
            phases: Phases {
                total: "155".into(),
                ..Phases::default()
            },
            up: LawInput {
                shape: Some(Shape::Trapezoid),
                ratio: "4/3".into(),
                ..LawInput::default()
            },
            ..Self::default()
        }
    }

    pub fn example_47v() -> Self {
        Self {
            lift: "17".into(),
            speed: "110".into(),
            limit: "25".into(),
            reversible: true,
            roller: Roller::Ra40,
            phases: Phases {
                total: "220".into(),
                far: "160".into(),
                ..Phases::default()
            },
            up: LawInput {
                shape: Some(Shape::Rectangle),
                ratio: "1,5".into(),
                ..LawInput::default()
            },
            ..Self::default()
        }
    }
}

#[cfg(test)]
pub(super) fn spec_75v() -> Spec {
    Condition::example_75v().spec().unwrap()
}

#[derive(Serialize, Deserialize)]
struct Project {
    version: u8,
    condition: Condition,
}

impl Condition {
    pub fn load(path: &std::path::Path) -> Result<Self, String> {
        let data = std::fs::read(path).map_err(|e| e.to_string())?;
        let p: Project = serde_json::from_slice(&data)
            .map_err(|e| format!("Не удалось прочитать условие. {e}"))?;
        if p.version != 1 {
            return Err(format!("Версия условия {} не поддерживается.", p.version));
        }
        Ok(p.condition)
    }

    pub fn save(&self, path: &std::path::Path) -> Result<(), String> {
        use std::{fs, io::Write};
        if !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("cam"))
        {
            return Err("Для условия кулачкового механизма выберите расширение .cam.".into());
        }
        let bytes = serde_json::to_vec_pretty(&Project {
            version: 1,
            condition: self.clone(),
        })
        .map_err(|e| e.to_string())?;
        let tmp = path.with_extension(format!("cam.{}.tmp", std::process::id()));
        let mut file = fs::File::create_new(&tmp).map_err(|e| e.to_string())?;
        let result = file.write_all(&bytes).and_then(|_| file.sync_all());
        drop(file);
        result.and_then(|_| fs::rename(&tmp, path)).map_err(|e| {
            let _ = fs::remove_file(tmp);
            format!("Условие не сохранено. {e}")
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn near(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-8, "{a} vs {b}");
    }

    #[test]
    fn new_conditions_and_new_sessions_do_not_select_an_example() {
        let mut cam = Cam::default();
        assert_eq!(cam.view, View::Setup);
        assert!(cam.input.spec().is_err());
        assert_eq!(cam.input.up.shape, None);
        assert!(
            cam.input.lift.is_empty()
                && cam.input.speed.is_empty()
                && cam.input.phases.total.is_empty()
        );
        cam.input.lift = "12,5".into();
        cam.replace_input(Condition::example_75v(), View::Diagrams);
        assert_eq!(cam.previous.as_ref().unwrap().lift, "12,5");
        cam.replace_input(Condition::default(), View::Setup);
        assert!(cam.input.spec().is_err());
        assert!(cam.computed.is_none());
        assert_eq!(cam.previous.unwrap().spec().unwrap(), spec_75v());
    }

    #[test]
    fn work_angle_and_far_dwell_match_the_step_law_in_assignment_47() {
        let mut task = Condition::example_47v();
        task.lift = "0,017 м".into();
        let spec = task.spec().unwrap();
        let c = spec.cycle;
        assert_eq!((c.lift, c.rise, c.dwell, c.fall), (17., 30., 160., 30.));
        let phase = c.rise.to_radians();
        let peak = 2. * 17. / phase;
        near(c.at(12_f64.to_radians()).v, peak);
        near(c.at(208_f64.to_radians()).v, -peak);
        near(c.at(12_f64.to_radians()).s, 6.8);
        near(c.at(208_f64.to_radians()).s, 6.8);
        near(c.at(0.).a, peak / 12_f64.to_radians());
        near(c.at(19_f64.to_radians()).a, -peak / 18_f64.to_radians());
        near(c.at(182_f64.to_radians()).s, 17.);
        let sol = calculate(spec).unwrap();
        near(sol.r_limit, peak / 25_f64.to_radians().tan() - 6.8);
        near(sol.layout.r0, 140.);
        near(sol.roller, 36.);
        near(sol.layout.r0 - sol.roller, 104.);
        near(sol.layout.axis(), 0.);
        near(sol.peak.1.abs(), peak.atan2(146.8));
    }

    #[test]
    fn different_known_angles_arm_units_and_speed_describe_the_same_cam() {
        let mut task = Condition::example_75v();
        task.arm = "0,10 м".into();
        task.lift = "3,2 см".into();
        task.set_swing(true);
        task.set_omega(true);
        task.phases.switch(PhaseInput::Near);
        assert_eq!(task.phases.total, "205");
        let s = task.spec().unwrap();
        near(s.cycle.lift, 32.);
        near(s.cycle.rpm, 450.);
        near(s.cycle.rise, 77.5);
        task.set_swing(false);
        task.set_omega(false);
        task.phases.switch(PhaseInput::Separate);
        near(task.spec().unwrap().cycle.lift, 32.);
        task.phases.rise = "62".into();
        task.phases.fall = "93".into();
        task.phases.switch(PhaseInput::Work);
        near(number(&task.phases.share).unwrap(), 0.4);
        let c = task.spec().unwrap().cycle;
        near(c.rise, 62.);
        near(c.fall, 93.);
        task.phases.far = "35".into();
        let c = task.spec().unwrap().cycle;
        near(c.rise, 48.);
        near(c.fall, 72.);
        near(c.work().to_degrees(), 155.);
    }

    #[test]
    fn one_sided_assignment_and_independent_k2_have_their_own_limits() {
        let mut task = Condition::example_47v();
        task.reversible = false;
        task.clockwise = true;
        task.offset = "−1/2 см".into();
        task.down = Some(LawInput {
            shape: Some(Shape::Rectangle),
            ratio: "2".into(),
            ..LawInput::default()
        });
        let spec = task.spec().unwrap();
        assert_eq!(spec.follower, Follower::Translating { offset: Some(-5.) });
        let c = spec.cycle;
        near(c.up.split, 0.4);
        near(c.down.split, 1. / 3.);
        near(
            c.at(210_f64.to_radians()).v,
            -2. * c.lift / c.fall.to_radians(),
        );
        let sol = calculate(spec).unwrap();
        assert!(sol.directions.is_none());
        near(sol.layout.axis(), -5.);
        task.phases.far = "225".into();
        assert!(task.spec().is_err());
        task.phases.far = "0".into();
        task.down.as_mut().unwrap().ratio = "1/0".into();
        assert!(task.spec().is_err());
        task.down = None;
        assert!(task.spec().is_ok());
    }

    #[test]
    fn conditions_round_trip_even_before_calculation() {
        let base =
            std::env::temp_dir().join(format!("diada-test-{}-conditions", std::process::id()));
        std::fs::create_dir(&base).unwrap();
        let path = base.join("Задание.cam");
        let mut task = Condition {
            lift: "0,027 м".into(),
            ..Condition::default()
        };
        task.save(&path).unwrap();
        assert_eq!(task, Condition::load(&path).unwrap());
        task = Condition::example_75v();
        task.manual = Some(("125".into(), "60".into()));
        task.down = Some(LawInput {
            shape: Some(Shape::Sine),
            ..LawInput::default()
        });
        task.save(&path).unwrap();
        assert_eq!(task, Condition::load(&path).unwrap());
        assert!(task.save(&path.with_extension("diada")).is_err());
        std::fs::write(&path, br#"{"version":123,"condition":{}}"#).unwrap();
        assert!(Condition::load(&path).is_err());
        std::fs::remove_file(&path).unwrap();
        std::fs::remove_dir(base).unwrap();
    }
}
