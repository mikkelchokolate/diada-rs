use super::*;
use egui::{Align, Button, ComboBox, DragValue, Layout, Slider};

fn number(s: &str) -> Option<f64> {
    let parse = |part: &str| {
        part.trim()
            .replace(',', ".")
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

fn numeric(value: &mut f64, speed: f64) -> DragValue<'_> {
    DragValue::new(value)
        .speed(speed)
        .max_decimals(12)
        .custom_formatter(|n, _| fmt(n, 5))
        .custom_parser(number)
}

fn field(ui: &mut Ui, title: &str, value: &mut f64, speed: f64) -> bool {
    ui.horizontal(|ui| {
        ui.label(title);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_sized([74., 22.], numeric(value, speed))
                .on_hover_text("Щёлкните и введите число или дробь, например 4/3. Чтобы изменить значение мышью, потяните за него.")
                .changed()
        })
        .inner
    })
    .inner
}

fn heading(ui: &mut Ui, title: &str) {
    ui.add_space(3.);
    ui.separator();
    ui.label(RichText::new(title).color(INK).size(16.).strong());
}

fn law(ui: &mut Ui, title: &str, l: &mut Law) {
    ui.push_id(title,|ui|{
        ui.label(title);
        ComboBox::from_id_salt("shape").width(ui.available_width())
            .selected_text(l.shape.name()).show_ui(ui,|ui|{
                for shape in Shape::ALL {
                    ui.selectable_value(&mut l.shape,shape,shape.name());
                }
            });
        if l.shape==Shape::Uniform {
            ui.small("Равномерное движение. В начале и конце фазы скорость меняется скачком.");
            return;
        }
        if l.shape==Shape::Trapezoid {
            field(ui,"k = aq₂ / aq₁",&mut l.ratio,0.01);
        }
        egui::CollapsingHeader::new("Разгон и торможение").show(ui,|ui|{
            field(ui,"Доля разгона",&mut l.split,0.005);
            field(ui,"Постоянная v",&mut l.coast,0.005);
            ui.small("Доля разгона отсчитывается без участка постоянной скорости. Обе величины задаются в долях единицы.");
        });
    });
}

impl Cam {
    pub fn launch_button(&mut self, ui: &mut Ui, compact: bool) {
        let w = if compact {
            ui.available_width().clamp(98., 148.)
        } else {
            166.
        };
        let response = ui
            .add(
                Button::new(
                    RichText::new("Кулачок")
                        .size(if compact { 18. } else { 20. })
                        .strong()
                        .color(Color32::WHITE),
                )
                .fill(TEAL)
                .stroke(Stroke::new(1.25, INK))
                .min_size(vec2(w, 38.)),
            )
            .on_hover_text("Синтез кулачкового механизма");
        if response.clicked() {
            self.origin = response.rect.center();
            self.opened_at = Some(ui.input(|i| i.time));
            ui.ctx().request_repaint();
        }
    }

    pub(super) fn tabs(&mut self, ui: &mut Ui) {
        ui.add_space(4.);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().button_padding = vec2(8., 6.);
            if ui
                .button("‹ Назад")
                .on_hover_text("Вернуться к механизму (Esc)")
                .clicked()
            {
                self.close();
                ui.ctx().request_repaint();
            }
            if ui.available_width() > 955. {
                ui.label(
                    RichText::new("Кулачковый механизм")
                        .color(TEAL)
                        .size(21.)
                        .strong(),
                );
            }
            ui.separator();
            for (v, title) in [
                (View::Diagrams, "Диаграммы"),
                (View::Region, "ОДР и размеры"),
                (View::Profiles, "Профили"),
                (View::Pressure, "Угол давления"),
                (View::Formulas, "Формулы"),
                (View::Table, "Таблица"),
                (View::Sheet, "Лист 4"),
            ] {
                ui.selectable_value(&mut self.view, v, title);
            }
        });
        ui.add_space(4.);
    }

    pub(super) fn inputs(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing = vec2(6., 4.);
        ui.add_space(5.);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Исходные данные")
                    .size(17.)
                    .strong()
                    .color(INK),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .button("75В")
                    .on_hover_text("Восстановить пример 75В")
                    .clicked()
                {
                    self.spec = Spec::default();
                    self.equal_phases = true;
                    self.same_law = true;
                    self.degrees = 0.;
                    self.playing = false;
                    self.reverse = false;
                    self.domain = relation::Domain::Common;
                }
            });
        });
        let s = &mut self.spec;
        let mut rocker = matches!(s.follower, Follower::Rocker { .. });
        ui.horizontal(|ui| {
            if ui
                .selectable_value(&mut rocker, false, "I  Поступательный")
                .changed()
            {
                s.follower = Follower::Translating { offset: Some(0.) };
                s.manual = None;
            }
            if ui
                .selectable_value(&mut rocker, true, "II  Качающийся")
                .changed()
            {
                s.follower = Follower::Rocker { arm: 100. };
                s.manual = None;
            }
        });
        field(ui, "Ход hB, мм", &mut s.cycle.lift, 0.1);
        match &mut s.follower {
            Follower::Rocker { arm } => {
                field(ui, "Коромысло lт, мм", arm, 0.5);
            }
            Follower::Translating { offset } if s.manual.is_none() => {
                let mut auto = offset.is_none();
                if ui.checkbox(&mut auto, "Подобрать смещение e").changed() {
                    *offset = if auto { None } else { Some(0.) };
                }
                if let Some(e) = offset {
                    field(ui, "Смещение e, мм", e, 0.1);
                }
            }
            _ => {}
        }
        field(ui, "Частота n, об/мин", &mut s.cycle.rpm, 1.);
        field(ui, "Допустимый [θ], °", &mut s.limit, 0.1);
        ui.horizontal(|ui| {
            ui.selectable_value(&mut s.clockwise, false, "Против часовой");
            ui.selectable_value(&mut s.clockwise, true, "По часовой");
        });
        if ui.checkbox(&mut s.reversible,"Реверсивный механизм")
            .on_hover_text("Проверять угол давления на удалении и сближении. Без реверса ограничение действует только на удалении.").changed() {
            self.reverse=false;
        }
        heading(ui, "Фазовые углы");
        let c = &mut s.cycle;
        let mut work = c.rise + c.dwell + c.fall;
        if field(ui, "Рабочий φр, °", &mut work, 0.5) {
            let frac = if self.equal_phases || c.rise + c.fall <= 0. {
                0.5
            } else {
                c.rise / (c.rise + c.fall)
            };
            c.rise = (work - c.dwell) * frac;
            c.fall = work - c.dwell - c.rise;
        }
        if ui
            .checkbox(&mut self.equal_phases, "Удаление = сближение")
            .changed()
            && self.equal_phases
        {
            c.rise = (c.rise + c.fall) / 2.;
            c.fall = c.rise;
        }
        field(ui, "Удаление φу, °", &mut c.rise, 0.5);
        field(ui, "Дальний выстой, °", &mut c.dwell, 0.5);
        if self.equal_phases {
            c.fall = c.rise;
        } else {
            field(ui, "Сближение φс, °", &mut c.fall, 0.5);
        }
        ui.small(format!(
            "φс = {}°     Ближний выстой {}°",
            num(c.fall),
            num(360. - c.work().to_degrees())
        ));
        heading(ui, "Закон движения");
        ui.checkbox(&mut self.same_law, "Одинаковый на обеих фазах");
        law(
            ui,
            if self.same_law {
                "Удаление и сближение"
            } else {
                "Удаление"
            },
            &mut c.up,
        );
        if self.same_law {
            c.down = c.up;
        } else {
            law(ui, "Сближение", &mut c.down);
        }
        heading(ui, "Основные размеры");
        let solution = self.computed.as_ref().and_then(|(_, v)| v.as_ref().ok());
        let mut auto = s.manual.is_none();
        if ui
            .checkbox(&mut auto, "Подобрать размеры по Ra40")
            .changed()
        {
            s.manual = if auto {
                None
            } else {
                Some(solution.map_or((if rocker { 125. } else { 0. }, 60.), |v| {
                    (v.layout.axis(), v.layout.r0)
                }))
            };
        }
        if let Some((axis, r)) = &mut s.manual {
            field(
                ui,
                if rocker {
                    "Межосевое aw, мм"
                } else {
                    "Смещение e, мм"
                },
                axis,
                0.5,
            );
            field(ui, "Шайба r₀, мм", r, 0.5);
        }
        ComboBox::from_id_salt("roller")
            .width(ui.available_width())
            .selected_text(match s.roller {
                Roller::Bearing => "Ролик по подшипнику",
                Roller::Ra40 => "Ролик по Ra40",
                Roller::Manual(_) => "Задать радиус ролика",
                Roller::Point => "Острый толкатель",
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut s.roller, Roller::Bearing, "Ролик по подшипнику");
                ui.selectable_value(&mut s.roller, Roller::Ra40, "Ролик по Ra40");
                if ui
                    .selectable_label(
                        matches!(s.roller, Roller::Manual(_)),
                        "Задать радиус ролика",
                    )
                    .clicked()
                {
                    s.roller = Roller::Manual(solution.map_or(16., |v| v.roller.max(1.)));
                }
                ui.selectable_value(&mut s.roller, Roller::Point, "Острый толкатель");
            });
        if let Roller::Manual(r) = &mut s.roller {
            field(ui, "Радиус rр, мм", r, 0.25);
        }
        ui.add_space(7.);
    }

    pub(super) fn timeline(&mut self, ui: &mut Ui) {
        let c = self.spec.cycle;
        if c.validate().is_err() {
            self.playing = false;
        }
        if self.playing {
            let dt = ui.input(|i| i.stable_dt) as f64;
            let rate = if self.real_time { 6. * c.rpm } else { 45. };
            self.degrees =
                (self.degrees + dt * rate * if self.reverse { -1. } else { 1. }).rem_euclid(360.);
            ui.ctx().request_repaint();
        }
        ui.add_space(3.);
        let width = ui.available_width();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.;
            if ui
                .add(
                    Button::new(
                        RichText::new(if self.playing {
                            "Пауза"
                        } else {
                            "Пуск"
                        })
                        .color(Color32::WHITE),
                    )
                    .fill(TEAL)
                    .min_size(vec2(69., 27.)),
                )
                .clicked()
            {
                self.playing = !self.playing;
                ui.ctx().request_repaint();
            }
            if ui
                .add_sized(
                    [68., 22.],
                    numeric(&mut self.degrees, 0.25)
                        .suffix("°")
                        .range(0.0..=360.0),
                )
                .changed()
            {
                self.playing = false;
            }
            let wide = width > 695.;
            ui.spacing_mut().slider_width = (width - if wide { 491. } else { 397. }).max(72.);
            if ui
                .add(
                    Slider::new(&mut self.degrees, 0.0..=360.).show_value(false),
                )
                .changed()
            {
                self.playing = false;
            }
            if wide {
                let phase=c.phase(self.degrees.to_radians());
                ui.colored_label(TEAL, match (self.reverse,phase) {
                    (true,motion::Phase::Rise)=>"Сближение",
                    (true,motion::Phase::Return)=>"Удаление",
                    _=>phase.name(),
                });
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.checkbox(&mut self.real_time, "1:1").on_hover_text(
                    "С заданной частотой n. Для просмотра по умолчанию 8 секунд на оборот.",
                );
                if ui.add_enabled(
                    self.spec.reversible,
                    egui::Checkbox::new(&mut self.reverse, "Реверс"),
                ).on_hover_text("Проиграть тот же профиль в обратном направлении. Значение φ₁ на ползунке убывает.").changed() && self.reverse && self.degrees==0. && c.validate().is_ok() {
                    self.degrees=c.work().to_degrees();
                }
            });
        });
        ui.add_space(3.);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn decimal_comma_and_exact_ratios_are_valid_inputs() {
        assert_eq!(number(" 4 / 3 "), Some(4. / 3.));
        assert_eq!(number("-1,2 / 2"), Some(-0.6));
        for v in ["inf", "0/0", "1/0", "1/2/3", "2/NaN"] {
            assert_eq!(number(v), None);
        }
    }
}
