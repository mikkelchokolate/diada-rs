use super::{
    model::{Layout, Stage},
    number,
};
use eframe::egui;
#[path = "smirnov_drawing.rs"]
mod drawing;

/// Coordinates and directed velocity segments are lengths on the construction, in mm.
pub(super) struct VelocityPlan {
    b: f64,
    c: f64,
    d: f64,
    vb: f64,
    vc: f64,
    compare_at_c: bool,
    carrier_input: bool,
}

impl VelocityPlan {
    pub fn new(stage: &Stage) -> Result<Self, &'static str> {
        stage.validate()?;
        let radius = |z| 0.8 * f64::from(z);
        let b = radius(stage.teeth.first);
        let c = radius(stage.span());
        let d = radius(stage.teeth.last);
        if stage.teeth.first == stage.teeth.last {
            return Err(
                "Вырожденная схема. B и D лежат на одном радиусе, передаточное отношение не определено.",
            );
        }
        // The planet velocity line passes through (0,D), (vB,B) and (vC,C).
        let (vb, vc) = if stage.carrier_input {
            (60.0 * (b - d) / (c - d), 60.0)
        } else {
            (60.0, 60.0 * (c - d) / (b - d))
        };
        // Reduce the velocity scale only when a long segment would dwarf the pitch circles.
        let envelope = b
            .max(d)
            .max(c + radius(stage.teeth.planet.max(stage.second_planet())));
        let fit = (1.15 * envelope / vb.abs().max(vc.abs())).min(1.0);
        Ok(Self {
            b,
            c,
            d,
            vb: vb * fit,
            vc: vc * fit,
            compare_at_c: stage.layout == Layout::Internal,
            carrier_input: stage.carrier_input,
        })
    }

    fn segments(&self) -> [(&'static str, f64); 2] {
        let (wheel, carrier) = if self.compare_at_c {
            (("CC''", self.vb * self.c / self.b), ("CC'", self.vc))
        } else {
            (("BB'", self.vb), ("BB''", self.vc * self.b / self.c))
        };
        if self.carrier_input {
            [carrier, wheel]
        } else {
            [wheel, carrier]
        }
    }

    pub fn ratio(&self) -> f64 {
        let [(_, input), (_, output)] = self.segments();
        input / output
    }

    pub fn show(&self, ui: &mut egui::Ui, stage: &Stage, input_rpm: Option<f64>) {
        let dir = if input_rpm.is_some_and(|n| n < 0.0) {
            -1.0
        } else {
            1.0
        };
        drawing::sheet(ui, self, stage, dir);
        let f = |x| number(x).replace('.', ",");
        let tooth = stage.teeth;
        let last = if stage.layout == Layout::Simple {
            "z₃"
        } else {
            "z₄"
        };
        let sign = if stage.layout.first_internal() {
            "−"
        } else {
            "+"
        };
        let b = f(self.b);
        let c = f(self.c);
        let d = f(self.d);
        let vb = f(dir * self.vb);
        let vc = f(dir * self.vc);
        let z1 = tooth.first;
        let z2 = tooth.planet;
        let z_last = tooth.last;
        let center_distance = f(stage.module_mm * f64::from(stage.span()) / 2.0);
        ui.collapsing("Размеры и построение по шагам", |ui| {
            ui.strong("Делительные диаметры и межосевое расстояние");
            let m = f(stage.module_mm);
            for (index, z) in stage.wheels() {
                let diameter = f(stage.module_mm * f64::from(z));
                ui.label(format!("d{index} = m z{index} = {m} × {z} = {diameter} мм"));
            }
            ui.label(format!("a = m (z₁ {sign} z₂) / 2 = {m} × ({z1} {sign} {z2}) / 2 = {center_distance} мм"));
            ui.strong("Построение плана");
            ui.label(format!("Радиусы на плане при sₚ = 0,8 мм/зуб. AB = sₚ z₁ = 0,8 × {z1} = {b} мм."));
            ui.label(format!("AC = sₚ (z₁ {sign} z₂) = 0,8 × ({z1} {sign} {z2}) = {c} мм."));
            ui.label(format!("AD = sₚ {last} = 0,8 × {z_last} = {d} мм."));
            ui.label(if self.carrier_input {
                format!("Задаём CC' = {vc} мм. BB' = CC' × (AB − AD) / (AC − AD) = {vc} × ({b} − {d}) / ({c} − {d}) = {vb} мм.")
            } else {
                format!("Задаём BB' = {vb} мм. CC' = BB' × (AC − AD) / (AB − AD) = {vb} × ({c} − {d}) / ({b} − {d}) = {vc} мм.")
            });
            ui.label(if self.compare_at_c {
                let cc = f(dir * self.vb * self.c / self.b);
                format!("CC'' = BB' × AC / AB = {vb} × {c} / {b} ≈ {cc} мм.")
            } else {
                let bb = f(dir * self.vc * self.b / self.c);
                format!("BB'' = CC' × AB / AC = {vc} × {b} / {c} ≈ {bb} мм.")
            });
            ui.label("A — общая ось колёс. B — контакт колеса 1, C — ось сателлита. D — контакт с неподвижным колесом.");
            ui.label(format!("Неподвижное звено 3 несёт колесо {last}."));
            if let Some(u) = stage.ratio() {
                let expression = stage.willis_substitution();
                ui.strong("Проверка по Виллису");
                ui.label(if self.carrier_input {
                    format!("uH₁ = 1 / u₁H = 1 / ({expression}) ≈ {}", f(u))
                } else {
                    format!("u₁H = {expression} ≈ {}", f(u))
                });
            }
        });
        if input_rpm == Some(0.0) {
            ui.small("Вход остановлен. Показано вспомогательное построение для определения u.");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-10, "{a} ≠ {b}");
    }

    #[test]
    fn kompas_sheet_dimensions_and_velocity_segments() {
        let stage = Stage::example(Layout::Simple);
        let plan = VelocityPlan::new(&stage).unwrap();
        for (observed, expected) in [
            (plan.b, 15.2),
            (plan.c, 43.2),
            (plan.d, 71.2),
            (plan.vb, 60.0),
            (plan.vc, 30.0),
        ] {
            near(observed, expected);
        }
        let [(n, v1), (d, v2)] = plan.segments();
        assert_eq!((n, d), ("BB'", "BB''"));
        near(v1, 60.0);
        near(v2, 95.0 / 9.0);
        near(plan.ratio(), 108.0 / 19.0);
    }

    #[test]
    fn collinear_planet_velocities_and_reciprocal_inputs_on_every_layout() {
        for layout in Layout::ALL {
            let mut stage = Stage::example(layout);
            for module in [0.25, 2.5] {
                stage.module_mm = module;
                for carrier in [false, true] {
                    stage.carrier_input = carrier;
                    let plan = VelocityPlan::new(&stage).unwrap();
                    near(plan.vb * (plan.c - plan.d), plan.vc * (plan.b - plan.d));
                    let [(_, v1), (_, v2)] = plan.segments();
                    let solved = stage.solve().unwrap();
                    near(v1 / v2, solved.ratio);
                    near(solved.center_mm, module * plan.c / 1.6);
                    assert_eq!(
                        plan.segments()[0].0.starts_with("CC"),
                        layout == Layout::Internal
                    );
                }
            }
        }
    }

    #[test]
    fn opposite_velocity_segments_preserve_the_output_direction() {
        let mut stage = Stage::example(Layout::Internal);
        std::mem::swap(&mut stage.teeth.first, &mut stage.teeth.last);
        std::mem::swap(&mut stage.teeth.planet, &mut stage.teeth.step);
        let plan = VelocityPlan::new(&stage).unwrap();
        let [(n, v1), (d, v2)] = plan.segments();
        assert_eq!((n, d), ("CC'", "CC''"));
        assert!(v1 > 0.0 && v2 < 0.0);
        near(plan.ratio(), -37.7);
        stage.teeth.last += 2;
        assert!(VelocityPlan::new(&stage).is_err());
    }
}
