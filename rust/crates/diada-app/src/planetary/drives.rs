use super::{ERROR, Layout, Method, Stage, TEAL, number};
use eframe::egui::{self, DragValue, RichText};
use std::f64::consts::PI;

#[path = "drive_drawing.rs"]
mod drawing;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Kind {
    Planetary,
    Wave,
    Worm,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Planetary => "Планетарный",
            Self::Wave => "Волновой",
            Self::Worm => "Червячный",
        }
    }
}

pub(super) struct Drive {
    pub kind: Kind,
    pub planetary: Stage,
    wave: Wave,
    worm: Worm,
}

struct Wave {
    flex: i32,
    rigid: i32,
    fixed_flex: bool,
    module: f64,
}

struct Worm {
    starts: i32,
    teeth: i32,
    q: f64,
    module: f64,
}

impl Default for Drive {
    fn default() -> Self {
        Stage::example(Layout::Simple).into()
    }
}

impl From<Stage> for Drive {
    fn from(planetary: Stage) -> Self {
        Self {
            kind: Kind::Planetary,
            planetary,
            wave: Wave {
                flex: 200,
                rigid: 202,
                fixed_flex: false,
                module: 0.5,
            },
            worm: Worm {
                starts: 2,
                teeth: 40,
                q: 10.0,
                module: 2.5,
            },
        }
    }
}

fn f(value: f64) -> String {
    number(value).replace('.', ",")
}

fn module_field(ui: &mut egui::Ui, name: &str, m: &mut f64) {
    ui.label(name);
    ui.add(
        DragValue::new(m)
            .range(0.01..=100.0)
            .speed(0.05)
            .suffix(" мм"),
    );
    ui.end_row();
}

impl Wave {
    fn ratio(&self) -> Result<f64, &'static str> {
        let delta = self.rigid - self.flex;
        if delta <= 0 || delta % 2 != 0 {
            return Err("Для двух волн нужно z₂ > z₁ и чётное число зубьев в разности z₂ − z₁.");
        }
        let output = if self.fixed_flex {
            self.rigid
        } else {
            -self.flex
        };
        Ok(f64::from(output) / f64::from(delta))
    }

    fn inputs(&mut self, ui: &mut egui::Ui) {
        ui.strong("Двухволновая передача");
        ui.label("Вход — генератор волн H");
        ui.label("Закреплённое колесо");
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.fixed_flex, false, "Жёсткое");
            ui.selectable_value(&mut self.fixed_flex, true, "Гибкое");
        });
        egui::Grid::new("wave_parameters").show(ui, |ui| {
            ui.label("Гибкое колесо  z₁");
            ui.add(DragValue::new(&mut self.flex).range(3..=2000));
            ui.end_row();
            ui.label("Жёсткое колесо  z₂");
            ui.add(DragValue::new(&mut self.rigid).range(5..=4000));
            ui.end_row();
            module_field(ui, "Модуль  m", &mut self.module);
        });
    }

    fn formulas(&self, ui: &mut egui::Ui, u: f64) {
        let (a, b) = (self.flex, self.rigid);
        let delta = b - a;
        ui.label(format!("Δz = z₂ − z₁ = {b} − {a} = {delta}"));
        if self.fixed_flex {
            ui.label(format!("u = z₂ / Δz = {b} / {delta} = {}", f(u)));
            ui.label("Выход — жёсткое колесо, по вращению генератора.");
        } else {
            ui.label(format!("u = −z₁ / Δz = −{a} / {delta} = {}", f(u)));
            ui.label("Выход — гибкое колесо, против вращения генератора.");
        }
        ui.separator();
        ui.strong("Делительные диаметры");
        let m = f(self.module);
        ui.label(format!(
            "d₁ = m z₁ = {m} × {a} = {} мм",
            f(self.module * f64::from(a))
        ));
        ui.label(format!(
            "d₂ = m z₂ = {m} × {b} = {} мм",
            f(self.module * f64::from(b))
        ));
        ui.small("Диаметр d₁ дан до деформации гибкого колеса.");
    }
}

impl Worm {
    fn ratio(&self) -> f64 {
        f64::from(self.teeth) / f64::from(self.starts)
    }
    fn lead_angle(&self) -> f64 {
        (f64::from(self.starts) / self.q).atan()
    }
    fn center(&self) -> f64 {
        self.module * (self.q + f64::from(self.teeth)) / 2.0
    }
    fn inputs(&mut self, ui: &mut egui::Ui) {
        ui.strong("Цилиндрическая червячная передача");
        ui.label("Вход — червяк, выход — колесо");
        ui.small("Угол между осями 90°, смещение профиля x = 0.");
        egui::Grid::new("worm_parameters").show(ui, |ui| {
            ui.label("Заходов червяка  z₁");
            ui.add(DragValue::new(&mut self.starts).range(1..=16));
            ui.end_row();
            ui.label("Зубьев колеса  z₂");
            ui.add(DragValue::new(&mut self.teeth).range(17..=1000));
            ui.end_row();
            ui.label("Коэффициент диаметра  q");
            ui.add(DragValue::new(&mut self.q).range(3.0..=100.0).speed(0.1));
            ui.end_row();
            module_field(ui, "Осевой модуль  m", &mut self.module);
        });
    }
    fn formulas(&self, ui: &mut egui::Ui) {
        let (a, b) = (self.starts, self.teeth);
        let m = f(self.module);
        let q = f(self.q);
        ui.label(format!("u = z₂ / z₁ = {b} / {a} ≈ {}", f(self.ratio())));
        ui.label(format!(
            "γ = arctg(z₁ / q) = arctg({a} / {q}) ≈ {}°",
            f(self.lead_angle().to_degrees())
        ));
        ui.separator();
        ui.strong("Делительные диаметры и расстояние осей");
        ui.label(format!(
            "d₁ = m q = {m} × {q} = {} мм",
            f(self.module * self.q)
        ));
        ui.label(format!(
            "d₂ = m z₂ = {m} × {b} = {} мм",
            f(self.module * f64::from(b))
        ));
        ui.label(format!(
            "a = m (q + z₂) / 2 = {m} × ({q} + {b}) / 2 = {} мм",
            f(self.center())
        ));
        ui.separator();
        ui.strong("Осевой шаг и ход витка");
        ui.label(format!("p = π m = π × {m} ≈ {} мм", f(PI * self.module)));
        ui.label(format!(
            "L = π m z₁ = π × {m} × {a} ≈ {} мм",
            f(PI * self.module * f64::from(a))
        ));
    }
}

impl Drive {
    pub fn ratio(&self, method: Method) -> Option<f64> {
        match self.kind {
            Kind::Planetary => method.planetary_ratio(&self.planetary),
            Kind::Wave => self.wave.ratio().ok(),
            Kind::Worm => Some(self.worm.ratio()),
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, input: Option<f64>) {
        let wave = self.kind == Kind::Wave;
        ui.columns(2, |cols| {
            let [left, right] = cols else { return };
            if wave {
                self.wave.inputs(left);
            } else {
                self.worm.inputs(left);
            }
            let ratio = if wave {
                self.wave.ratio()
            } else {
                Ok(self.worm.ratio())
            };
            let u = match ratio {
                Err(message) => {
                    right.colored_label(ERROR, message);
                    return;
                }
                Ok(u) => u,
            };
            left.add_space(12.0);
            drawing::show(left, self);
            right.label(
                RichText::new(format!("u = {}", f(u)))
                    .size(25.0)
                    .color(TEAL)
                    .strong(),
            );
            if wave {
                self.wave.formulas(right, u);
            } else {
                self.worm.formulas(right);
            }
            right.separator();
            right.strong("Обороты на выходе ступени");
            if let Some(n) = input {
                right.label(format!(
                    "nвых = nвх / u = {} / ({}) ≈ {} об/мин",
                    f(n),
                    f(u),
                    f(n / u)
                ));
            } else {
                right.colored_label(ERROR, "Проверьте предыдущие ступени.");
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wave_outputs_worm_geometry_and_mixed_train() {
        let mut wave = Drive {
            kind: Kind::Wave,
            ..Default::default()
        };
        let worm = Drive {
            kind: Kind::Worm,
            ..Default::default()
        };
        assert_eq!(wave.wave.ratio(), Ok(-100.0));
        wave.wave.fixed_flex = true;
        assert_eq!(wave.wave.ratio(), Ok(101.0));
        assert_eq!(worm.worm.ratio(), 20.0);
        assert_eq!(worm.worm.center(), 62.5);
        assert!((worm.worm.lead_angle().to_degrees() - 11.30993247).abs() < 1e-7);
        wave.wave.fixed_flex = false;
        let mut stages = [Stage::example(Layout::Mixed).into(), wave, worm];
        for method in [Method::Willis, Method::Smirnov] {
            assert!((method.train_ratio(&stages).unwrap() + 16000.0).abs() < 1e-8);
        }
        for rigid in [198, 200, 201] {
            stages[1].wave.rigid = rigid;
            assert!(Method::Willis.train_ratio(&stages).is_none());
        }
    }
}
