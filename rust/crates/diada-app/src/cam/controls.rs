use super::*;
use egui::{Align, Button, ComboBox, DragValue, Layout, Slider};

use super::condition::{LawInput, PhaseInput, Phases, number};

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

fn entry(ui: &mut Ui, title: &str, value: &mut String) {
    value_entry(
        ui,
        title,
        value,
        number,
        "Можно ввести число с запятой или дробь, например 4/3.",
    );
}

fn length_entry(ui: &mut Ui, title: &str, value: &mut String) {
    value_entry(
        ui,
        title,
        value,
        condition::length_mm,
        "Без единицы — мм. Можно ввести 17, 1,7 см или 0,017 м.",
    );
}

fn value_entry(
    ui: &mut Ui,
    title: &str,
    value: &mut String,
    parse: fn(&str) -> Option<f64>,
    hint: &str,
) {
    ui.horizontal(|ui| {
        ui.label(title);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let invalid = !value.trim().is_empty() && parse(value).is_none();
            let text = egui::TextEdit::singleline(value)
                .desired_width(86.)
                .hint_text("…")
                .text_color(if invalid { RED } else { INK });
            ui.add(text).on_hover_text(hint);
        });
    });
}

fn phases(ui: &mut Ui, p: &mut Phases) {
    let mut mode = p.mode;
    ui.horizontal(|ui| {
        ui.selectable_value(&mut mode, PhaseInput::Work, "По φр")
            .on_hover_text("Известен рабочий угол");
        ui.selectable_value(&mut mode, PhaseInput::Near, "По φбв")
            .on_hover_text("Известен ближний выстой");
        ui.selectable_value(&mut mode, PhaseInput::Separate, "По фазам");
    });
    p.switch(mode);
    match p.mode {
        PhaseInput::Work => entry(ui, "Рабочий φр, °", &mut p.total),
        PhaseInput::Near => entry(ui, "Ближний выстой, °", &mut p.total),
        PhaseInput::Separate => entry(ui, "Удаление φу, °", &mut p.rise),
    }
    entry(ui, "Дальний выстой, °", &mut p.far);
    if mode == PhaseInput::Separate {
        entry(ui, "Сближение φс, °", &mut p.fall);
    } else {
        entry(ui, "Доля удаления", &mut p.share);
        ui.small("1/2 для равных углов удаления и сближения.");
    }
    if let Ok((rise, dwell, fall)) = p.angles() {
        let work = rise + dwell + fall;
        ui.colored_label(
            TEAL,
            if mode == PhaseInput::Separate {
                format!("φр = {}°    φбв = {}°", num(work), num(360. - work))
            } else {
                format!(
                    "φу = {}°    φс = {}°    φбв = {}°",
                    num(rise),
                    num(fall),
                    num(360. - work)
                )
            },
        );
    }
}

fn law(ui: &mut Ui, title: &str, l: &mut LawInput, returning: bool) {
    ui.push_id(title, |ui| {
        if !title.is_empty() {
            ui.label(title);
        }
        ComboBox::from_id_salt("shape")
            .width(ui.available_width())
            .selected_text(l.shape.map_or("Выберите закон", Shape::name))
            .show_ui(ui, |ui| {
                for shape in Shape::ALL {
                    ui.selectable_value(&mut l.shape, Some(shape), shape.name());
                }
            });
        let Some(shape) = l.shape else { return };
        match shape {
            Shape::Uniform => {
                ui.small("На границах фазы скорость меняется скачком.");
                return;
            }
            Shape::Trapezoid => entry(ui, "k = aq₂ / aq₁", &mut l.ratio),
            Shape::Rectangle => {
                entry(
                    ui,
                    if returning {
                        "k₂ = aq₄ / aq₃"
                    } else {
                        "k₁ = aq₁ / aq₂"
                    },
                    &mut l.ratio,
                );
            }
            _ => {}
        }
        egui::CollapsingHeader::new("Разгон и торможение").show(ui, |ui| {
            if shape == Shape::Rectangle {
                if let Ok(law) = l.law() {
                    ui.label(format!("Доля 1 / (1 + k) = {}", fmt(law.split, 5)));
                }
            } else {
                field(
                    ui,
                    if returning {
                        "Доля торможения"
                    } else {
                        "Доля разгона"
                    },
                    &mut l.split,
                    0.005,
                );
            }
            field(ui, "Постоянная v", &mut l.coast, 0.005);
            ui.small("Участок постоянной скорости занимает от 0 до 0,95 фазы. Доля разгона или торможения задаётся от 0,01 до 0,99 оставшегося времени.");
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
            ui.spacing_mut().button_padding =
                vec2(if ui.available_width() < 920. { 4. } else { 8. }, 6.);
            if ui
                .button("‹ Назад")
                .on_hover_text("Вернуться к механизму (Esc)")
                .clicked()
            {
                self.close();
                ui.ctx().request_repaint();
            }
            if ui.available_width() > 1025. {
                ui.label(
                    RichText::new("Кулачковый механизм")
                        .color(TEAL)
                        .size(21.)
                        .strong(),
                );
            }
            ui.separator();
            let ready = self.input.spec().is_ok();
            let selected = if ready { self.view } else { View::Setup };
            for (v, title) in [
                (View::Setup, "Условие"),
                (View::Diagrams, "Диаграммы"),
                (View::Region, "ОДР и размеры"),
                (View::Profiles, "Профили"),
                (View::Pressure, "Угол давления"),
                (View::Formulas, "Формулы"),
                (View::Table, "Таблица"),
                (View::Sheet, "Лист 4"),
            ] {
                if ui
                    .add_enabled(
                        ready || v == View::Setup,
                        Button::selectable(selected == v, title),
                    )
                    .on_disabled_hover_text("Сначала заполните условие.")
                    .clicked()
                {
                    self.view = v;
                }
            }
        });
        ui.add_space(4.);
    }

    fn input_actions(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            if ui
                .button("Новое")
                .on_hover_text("Ввести новое условие")
                .clicked()
            {
                self.replace_input(Condition::default(), View::Setup);
            }
            ui.menu_button("Примеры", |ui| {
                for (title, input) in [
                    ("47В   Поступательный толкатель", Condition::example_47v()),
                    ("75В   Коромысло", Condition::example_75v()),
                ] {
                    if ui.button(title).clicked() {
                        self.replace_input(input, View::Diagrams);
                        ui.close();
                    }
                }
            });
            ui.menu_button("Файл", |ui| {
                let dialog =
                    || rfd::FileDialog::new().add_filter("Условие кулачкового механизма", &["cam"]);
                if ui.button("Открыть условие…").clicked() {
                    ui.close();
                    if let Some(path) = dialog().pick_file() {
                        match Condition::load(&path) {
                            Ok(input) => self.replace_input(input, View::Setup),
                            Err(e) => self.notice = e,
                        }
                    }
                }
                if ui.button("Сохранить условие…").clicked() {
                    ui.close();
                    if let Some(path) = dialog().set_file_name("Кулачок.cam").save_file() {
                        self.notice = self.input.save(&path).map_or_else(
                            |e| e,
                            |()| format!("Условие сохранено в {}", path.display()),
                        );
                    }
                }
            });
            if self.previous.is_some()
                && ui
                    .button("Вернуть")
                    .on_hover_text("Вернуть предыдущее условие")
                    .clicked()
            {
                let input = self.previous.take().unwrap();
                self.replace_input(input, View::Setup);
            }
        });
    }

    pub(super) fn inputs(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing = vec2(5., 4.);
        ui.add_space(4.);
        self.input_actions(ui);
        ui.separator();
        let s = &mut self.input;
        let mut rocker = s.rocker;
        ui.horizontal(|ui| {
            ui.selectable_value(&mut rocker, false, "I  Поступательный");
            ui.selectable_value(&mut rocker, true, "II  Качающийся");
        });
        s.set_rocker(rocker);
        if rocker {
            length_entry(ui, "Коромысло lт, мм", &mut s.arm);
            let mut swing = s.swing;
            ui.horizontal(|ui| {
                ui.selectable_value(&mut swing, false, "Ход по дуге");
                ui.selectable_value(&mut swing, true, "Угол качания");
            });
            s.set_swing(swing);
        }
        if rocker && s.swing {
            entry(ui, "Угол Δφ₂, °", &mut s.lift);
        } else {
            length_entry(ui, "Ход hB, мм", &mut s.lift);
        }
        if !rocker && s.manual.is_none() {
            ui.checkbox(&mut s.auto_offset, "Подобрать смещение e");
            if !s.auto_offset {
                length_entry(ui, "Смещение e, мм", &mut s.offset);
            }
        }
        ui.horizontal(|ui| {
            let mut omega = s.omega;
            ui.selectable_value(&mut omega, false, "n, об/мин");
            ui.selectable_value(&mut omega, true, "ω₁, рад/с");
            s.set_omega(omega);
        });
        entry(
            ui,
            if s.omega {
                "Скорость ω₁, рад/с"
            } else {
                "Частота n, об/мин"
            },
            &mut s.speed,
        );
        entry(ui, "Допустимый [θ], °", &mut s.limit);
        ui.horizontal(|ui| {
            ui.selectable_value(&mut s.clockwise, false, "Против часовой");
            ui.selectable_value(&mut s.clockwise, true, "По часовой");
        });
        if ui
            .checkbox(&mut s.reversible, "Реверсивный механизм")
            .on_hover_text(
                "С реверсом угол давления проверяется на удалении и сближении. Без реверса — только на удалении.",
            )
            .changed()
        {
            self.reverse = false;
        }
        heading(ui, "Фазовые углы");
        phases(ui, &mut s.phases);
        heading(ui, "Закон движения");
        let mut same = s.down.is_none();
        if ui
            .checkbox(&mut same, "Одинаковый на обеих фазах")
            .changed()
        {
            s.down = (!same).then(|| s.up.clone());
            self.edit_return = !same;
        }
        law(ui, if same { "" } else { "Удаление" }, &mut s.up, false);
        if let Some(down) = &mut s.down {
            law(ui, "Сближение", down, true);
        }
        heading(ui, "Основные размеры");
        let solution = self
            .computed
            .as_ref()
            .filter(|(spec, _)| s.spec().ok() == Some(*spec))
            .and_then(|(_, v)| v.as_ref().ok());
        let mut auto = s.manual.is_none();
        if ui
            .checkbox(&mut auto, "Подобрать размеры по Ra40")
            .changed()
        {
            if auto {
                if !rocker && let Some((axis, _)) = &s.manual {
                    s.offset.clone_from(axis);
                }
                s.manual = None;
            } else {
                s.manual = Some(solution.map_or_else(
                    || {
                        (
                            if rocker {
                                String::new()
                            } else {
                                s.offset.clone()
                            },
                            String::new(),
                        )
                    },
                    |v| (fmt(v.layout.axis(), 12), fmt(v.layout.r0, 12)),
                ));
            }
        }
        if let Some((axis, r)) = &mut s.manual {
            length_entry(
                ui,
                if rocker {
                    "Межосевое aw, мм"
                } else {
                    "Смещение e, мм"
                },
                axis,
            );
            length_entry(ui, "Шайба r₀, мм", r);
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
                    && !matches!(s.roller, Roller::Manual(_))
                {
                    s.roller = Roller::Manual(solution.map_or(0., |v| v.roller));
                }
                ui.selectable_value(&mut s.roller, Roller::Point, "Острый толкатель");
            });
        if let Roller::Manual(r) = &mut s.roller {
            field(ui, "Радиус rр, мм", r, 0.25);
        }
        ui.add_space(7.);
    }

    pub(super) fn timeline(&mut self, ui: &mut Ui, spec: Spec) {
        let c = spec.cycle;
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
                    spec.reversible,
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
