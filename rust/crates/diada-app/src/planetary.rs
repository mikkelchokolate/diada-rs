mod drives;
use drives::{Drive, Kind};
mod drawing;
mod model;
mod smirnov;

use eframe::egui::{self, Align, Align2, Color32, DragValue, RichText, Stroke, vec2};
use model::{Layout, Method, Stage};

const INK: Color32 = Color32::from_rgb(24, 57, 60);
const TEAL: Color32 = Color32::from_rgb(0, 105, 110);
const AMBER: Color32 = Color32::from_rgb(255, 202, 97);
const ERROR: Color32 = Color32::from_rgb(156, 50, 32);

pub struct Gearbox {
    opened_at: Option<f64>,
    stages: Vec<Drive>,
    selected: usize,
    method: Method,
    rpm: f64,
    second_row: bool,
    running: bool,
    phase: f64,
    search_result: Option<&'static str>,
}

impl Default for Gearbox {
    fn default() -> Self {
        Self {
            opened_at: None,
            stages: vec![Drive::default()],
            selected: 0,
            method: Method::Willis,
            rpm: 1500.0,
            second_row: false,
            running: true,
            phase: 0.0,
            search_result: None,
        }
    }
}

// A jammed start, two false starts, a hard overshoot and a final kick into the stop.
fn drawer_travel(t: f32) -> f32 {
    let stops = [
        (0.00, 0.0),
        (0.13, 0.18),
        (0.22, 0.12),
        (0.30, 0.14),
        (0.34, 0.12),
        (0.48, 0.68),
        (0.55, 0.60),
        (0.59, 0.61),
        (0.72, 1.075),
        (0.80, 0.94),
        (0.88, 1.026),
        (0.94, 0.988),
        (1.0, 1.0),
    ];
    for pair in stops.windows(2) {
        let [(t0, x0), (t1, x1)] = [pair[0], pair[1]];
        if t <= t1 {
            return egui::lerp(x0..=x1, ((t - t0) / (t1 - t0)).clamp(0.0, 1.0));
        }
    }
    1.0
}

fn number(n: f64) -> String {
    if n != 0.0 && !(0.001..1e7).contains(&n.abs()) {
        return format!("{n:.3e}");
    }
    format!("{n:.4}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_owned()
}

impl Gearbox {
    pub fn open(&mut self, time: f64) {
        self.opened_at = Some(time);
    }

    pub fn select_capture(&mut self, view: &str) {
        let drive = &mut self.stages[self.selected];
        drive.kind = match view {
            "gearbox-wave" => Kind::Wave,
            "gearbox-worm" => Kind::Worm,
            _ => Kind::Planetary,
        };
        if drive.kind != Kind::Planetary {
            return;
        }
        let layout = match view {
            "planetary-smirnov-mixed" => Layout::Mixed,
            "planetary-smirnov-internal" => Layout::Internal,
            "planetary-smirnov-external" => Layout::External,
            _ => Layout::Simple,
        };
        if self.stages[self.selected].planetary.layout != layout {
            self.stages[self.selected].planetary = Stage::example(layout);
        }
        self.method = Method::Smirnov;
    }

    pub fn is_open(&self) -> bool {
        self.opened_at.is_some()
    }
    pub fn close(&mut self) {
        self.opened_at = None;
    }

    pub fn launch_button(&mut self, ui: &mut egui::Ui) {
        let button =
            egui::Button::new(RichText::new("Редуктор   »").size(21.0).strong().color(INK))
                .fill(AMBER)
                .stroke(Stroke::new(1.5, INK))
                .min_size(vec2(166.0, 38.0));
        if ui
            .add(button)
            .on_hover_text("Открыть расчёт редуктора")
            .clicked()
        {
            self.open(ui.input(|i| i.time));
        }
    }

    pub fn show(&mut self, ctx: &egui::Context) {
        let Some(start) = self.opened_at else { return };
        let screen = ctx.content_rect();
        let smirnov =
            self.stages[self.selected].kind == Kind::Planetary && self.method == Method::Smirnov;
        let width = (screen.width() - 24.0).min(if smirnov { 1150.0 } else { 940.0 });
        let panel_height = match self.stages[self.selected].kind {
            Kind::Planetary if smirnov => 1010.0,
            Kind::Planetary => 730.0,
            Kind::Wave | Kind::Worm => 630.0,
        };
        let height = (screen.height() - 28.0).min(panel_height);
        let t = if ctx.global_style().animation_time > 0.0 {
            ((ctx.input(|i| i.time) - start) as f32 / 1.25).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let travel = screen.left() - width..=screen.right() - width - 12.0;
        let left = egui::lerp(travel.clone(), drawer_travel(t));
        let shake = if t < 1.0 {
            (t * 93.0).sin() * (t * std::f32::consts::PI).sin() * 9.0
        } else {
            0.0
        };
        let pos = egui::pos2(left, screen.center().y - height * 0.5 + shake);
        let id = egui::Id::new("planetary_calculator");
        let area = egui::Area::new(id)
            .order(egui::Order::Foreground)
            .pivot(Align2::LEFT_TOP)
            .fixed_pos(pos)
            .constrain(false)
            .fade_in(false)
            .default_size(vec2(width, height));
        if t < 0.96 {
            let painter = ctx.layer_painter(area.layer());
            for (lag, color) in [
                (0.12, Color32::from_rgb(183, 54, 130)),
                (0.08, AMBER),
                (0.04, TEAL),
            ] {
                let ghost = egui::pos2(
                    egui::lerp(travel.clone(), drawer_travel(t - lag)),
                    pos.y + lag * 110.0,
                );
                let rect = egui::Rect::from_min_size(ghost, vec2(width, height));
                painter.rect_stroke(rect, 3.0, Stroke::new(3.0, color), egui::StrokeKind::Inside);
                painter.rect_filled(
                    egui::Rect::from_min_size(ghost, vec2(width, 30.0)),
                    2.0,
                    color,
                );
                painter.text(
                    ghost + vec2(12.0, 4.0),
                    Align2::LEFT_TOP,
                    "Расчёт редуктора",
                    egui::FontId::proportional(17.0),
                    Color32::WHITE,
                );
            }
        }
        let frame = egui::Frame::new()
            .fill(Color32::from_rgb(249, 249, 244))
            .stroke(Stroke::new(1.0, INK))
            .inner_margin(16)
            .corner_radius(6);
        let response = egui::Modal::new(id)
            .area(area)
            .frame(frame)
            .backdrop_color(Color32::from_black_alpha(65))
            .show(ctx, |ui| {
                ui.visuals_mut().selection.bg_fill = Color32::from_rgb(173, 224, 214);
                let size = vec2(width - 34.0, height - 34.0);
                ui.set_width(size.x);
                ui.set_min_height(size.y);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Расчёт редуктора")
                            .size(26.0)
                            .strong()
                            .color(INK),
                    );
                    ui.separator();
                    for kind in [Kind::Planetary, Kind::Wave, Kind::Worm] {
                        if ui
                            .selectable_value(
                                &mut self.stages[self.selected].kind,
                                kind,
                                kind.name(),
                            )
                            .changed()
                        {
                            self.select(self.selected);
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Закрыть").clicked() {
                            ui.close();
                        }
                    });
                });
                ui.separator();
                self.stage_bar(ui);
                ui.separator();
                let kind = self.stages[self.selected].kind;
                if kind != Kind::Planetary {
                    let upstream = self.method.train_ratio(&self.stages[..self.selected]);
                    egui::ScrollArea::vertical()
                        .id_salt(("drive", kind))
                        .max_height(size.y - 117.0)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            self.stages[self.selected].show(ui, upstream.map(|u| self.rpm / u));
                        });
                    ui.separator();
                    self.totals(ui);
                    return;
                }
                ui.horizontal(|ui| {
                    ui.strong("Метод");
                    ui.selectable_value(&mut self.method, Method::Willis, "Виллис");
                    ui.selectable_value(&mut self.method, Method::Smirnov, "Смирнов");
                    if self.method == Method::Smirnov {
                        ui.separator();
                        self.choose_layout(ui, 310.0);
                        ui.menu_button("Параметры", |ui| {
                            ui.set_min_width(310.0);
                            self.inputs(ui);
                        });
                    }
                });
                egui::ScrollArea::vertical()
                    .id_salt(("gear_data", self.method == Method::Smirnov))
                    .max_height(size.y - 146.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        if self.method == Method::Smirnov {
                            let stage = &self.stages[self.selected].planetary;
                            match smirnov::VelocityPlan::new(stage) {
                                Ok(plan) => {
                                    let upstream =
                                        self.method.train_ratio(&self.stages[..self.selected]);
                                    plan.show(ui, stage, upstream.map(|u| self.rpm / u));
                                }
                                Err(error) => {
                                    ui.colored_label(ERROR, error);
                                }
                            }
                            return;
                        }
                        let width = ui.available_width();
                        ui.horizontal_top(|ui| {
                            ui.vertical(|ui| {
                                ui.set_width((width * 0.43).min(365.0));
                                self.inputs(ui);
                            });
                            ui.add_space(8.0);
                            ui.vertical(|ui| {
                                ui.set_width(ui.available_width());
                                self.picture(ui, (height - 358.0).clamp(220.0, 350.0));
                            });
                        });
                    });
                ui.separator();
                self.totals(ui);
            });
        if response.should_close() {
            self.close();
        }
        if t < 1.0 {
            ctx.request_repaint();
        }
    }

    fn select(&mut self, index: usize) {
        self.selected = index;
        self.second_row = false;
        self.phase = 0.0;
        self.search_result = None;
    }

    fn stage_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let mut reveal_selected = false;
            if ui.button("+ Ступень").clicked() {
                self.stages.push(Drive::default());
                self.select(self.stages.len() - 1);
                reveal_selected = true;
            }
            if ui
                .add_enabled(self.stages.len() > 1, egui::Button::new("Удалить"))
                .clicked()
            {
                self.stages.remove(self.selected);
                self.select(self.selected.min(self.stages.len() - 1));
                reveal_selected = true;
            }
            ui.separator();
            egui::ScrollArea::horizontal()
                .id_salt("stage_tabs")
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        for i in 0..self.stages.len() {
                            let tab = ui
                                .selectable_label(i == self.selected, format!("Ступень {}", i + 1));
                            if tab.clicked() {
                                self.select(i);
                            }
                            if reveal_selected && i == self.selected {
                                tab.scroll_to_me(None);
                            }
                        }
                    });
                });
        });
    }

    fn choose_layout(&mut self, ui: &mut egui::Ui, width: f32) {
        let stage = &mut self.stages[self.selected].planetary;
        let mut layout = stage.layout;
        egui::ComboBox::from_id_salt("gear_layout")
            .selected_text(layout.name())
            .width(width)
            .show_ui(ui, |ui| {
                for kind in Layout::ALL {
                    ui.selectable_value(&mut layout, kind, kind.name());
                }
            });
        if stage.layout != layout {
            *stage = Stage::example(layout);
            self.second_row = false;
            self.phase = 0.0;
            self.search_result = None;
        }
    }

    fn inputs(&mut self, ui: &mut egui::Ui) {
        if self.method == Method::Willis {
            ui.strong("Схема ступени");
            self.choose_layout(ui, ui.available_width());
        }
        let stage = &mut self.stages[self.selected].planetary;
        let layout = stage.layout;
        let simple = layout == Layout::Simple;
        ui.horizontal(|ui| {
            ui.label("Вход");
            let previous = stage.carrier_input;
            ui.selectable_value(&mut stage.carrier_input, false, "Колесо 1");
            ui.selectable_value(&mut stage.carrier_input, true, "Водило H");
            if stage.carrier_input != previous {
                self.search_result = None;
            }
        });
        ui.small(if simple {
            "Колесо 3 закреплено"
        } else {
            "Колесо 4 закреплено"
        });
        ui.add_space(4.0);
        ui.strong("Параметры зацепления");
        egui::Grid::new(("gear_parameters", self.selected, layout as u8))
            .spacing(vec2(16.0, 5.0))
            .show(ui, |ui| {
                let mut field = |ui: &mut egui::Ui, label: &str, value: &mut i32| {
                    ui.label(label);
                    if ui.add(DragValue::new(value).range(1..=500)).changed() {
                        self.search_result = None;
                    }
                    ui.end_row();
                };
                field(
                    ui,
                    if layout.first_internal() {
                        "Венец  z₁"
                    } else {
                        "Солнце  z₁"
                    },
                    &mut stage.teeth.first,
                );
                field(ui, "Сателлит  z₂", &mut stage.teeth.planet);
                if !simple {
                    field(ui, "Сателлит  z₃", &mut stage.teeth.step);
                }
                field(
                    ui,
                    if simple {
                        "Венец  z₃"
                    } else if layout.last_internal() {
                        "Венец  z₄"
                    } else {
                        "Солнце  z₄"
                    },
                    &mut stage.teeth.last,
                );
                ui.label("Сателлитов на водиле");
                if ui
                    .add(DragValue::new(&mut stage.planets).range(1..=24))
                    .changed()
                {
                    self.search_result = None;
                }
                ui.end_row();
                ui.label("Общий модуль  m");
                ui.add(
                    DragValue::new(&mut stage.module_mm)
                        .range(0.1..=100.0)
                        .speed(0.1)
                        .suffix(" мм"),
                );
                ui.end_row();
            });
        ui.separator();
        ui.strong("Подбор зубьев");
        ui.horizontal(|ui| {
            ui.label("Заданное u");
            if ui
                .add(
                    DragValue::new(&mut stage.target)
                        .range(-1e5..=1e5)
                        .speed(0.1),
                )
                .changed()
            {
                self.search_result = None;
            }
            if ui.button("Подобрать").clicked() {
                self.search_result = Some(if let Some(teeth) = stage.synthesize() {
                    stage.teeth = teeth;
                    "Подобран минимальный делительный габарит."
                } else {
                    "Решений в диапазоне нет. Измените u или число сателлитов."
                });
            }
        });
        ui.small(if simple {
            "18–150 зубьев · допуск 5% · взаимно простые z"
        } else {
            "18–150 зубьев · допуск 5% · без смещения профиля"
        });
        if let Some(message) = self.search_result {
            ui.label(message);
        }
    }

    fn picture(&mut self, ui: &mut egui::Ui, height: f32) {
        let stage = &self.stages[self.selected].planetary;
        let upstream = self.method.train_ratio(&self.stages[..self.selected]);
        let solution = stage.solve();
        ui.horizontal(|ui| {
            if stage.layout == Layout::Simple {
                ui.strong("Кинематическая схема");
            } else {
                ui.selectable_value(&mut self.second_row, false, "Ряд I");
                ui.selectable_value(&mut self.second_row, true, "Ряд II");
            }
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .button(if self.running {
                        "Пауза"
                    } else {
                        "Пуск"
                    })
                    .clicked()
                {
                    self.running = !self.running;
                }
            });
        });
        if self.running
            && let Ok(s) = &solution
            && let Some(upstream) = upstream
            && self.rpm != 0.0
        {
            // Slow the fastest member to one radian per second for the teaching diagram.
            let speed = s.first.abs().max(s.carrier.abs()).max(s.planet.abs());
            self.phase += f64::from(ui.input(|i| i.stable_dt.min(0.1)))
                * (self.rpm / upstream).signum()
                / speed;
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(32));
        }
        drawing::show(
            ui,
            stage,
            solution.as_ref().ok(),
            self.second_row,
            self.phase,
            height,
        );
        match solution {
            Ok(s) => {
                ui.label(
                    RichText::new(format!("u = {}", number(s.ratio)))
                        .size(23.0)
                        .color(TEAL)
                        .strong(),
                );
                ui.label(format!(
                    "Межосевое расстояние  a = {} мм",
                    number(s.center_mm)
                ));
                if stage.target != 0.0 {
                    ui.label(format!(
                        "Отклонение от заданного u   {:.2}%",
                        stage.error_pct(s.ratio)
                    ));
                }
                ui.collapsing("Расчёт по Виллису", |ui| {
                    let t = stage.teeth;
                    let expression = stage.willis_substitution();
                    ui.label(format!(
                        "u₁H = {expression} ≈ {}",
                        number(s.first / s.carrier)
                    ));
                    if stage.carrier_input {
                        ui.label(format!("uH₁ = 1 / ({expression}) ≈ {}", number(s.ratio)));
                    }
                    if let Some(upstream) = upstream {
                        let input = self.rpm / upstream;
                        ui.label(format!("Колесо 1   {} об/мин", number(s.first * input)));
                        ui.label(format!("Водило H   {} об/мин", number(s.carrier * input)));
                        ui.label(format!("Сателлит   {} об/мин", number(s.planet * input)));
                    }
                    let check = if stage.layout == Layout::Simple {
                        format!("(z₁ + z₃) / k = ({} + {}) / {}", t.first, t.last, stage.planets)
                    } else {
                        let op = if stage.layout == Layout::Mixed { "+" } else { "−" };
                        format!("|z₁z₃ {op} z₂z₄| / (k · НОД(z₂, z₃)) = |{} × {} {op} {} × {}| / ({} × НОД({}, {}))", t.first,t.step,t.planet,t.last,stage.planets,t.planet,t.step)
                    };
                    ui.label(format!("Сборка   {check} = {}", stage.assembly_index()));
                });
            }
            Err(error) => {
                ui.colored_label(ERROR, error);
            }
        }
    }

    fn totals(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.strong("Весь редуктор");
            ui.label("Вход");
            ui.add(
                DragValue::new(&mut self.rpm)
                    .range(-1e5..=1e5)
                    .speed(10.0)
                    .suffix(" об/мин"),
            );
            ui.separator();
            if let Some(ratio) = self.method.train_ratio(&self.stages) {
                ui.strong(format!("uΣ = {}", number(ratio)));
                ui.label(format!("Выход  {} об/мин", number(self.rpm / ratio)));
            } else {
                ui.colored_label(ERROR, "Итог недоступен. Проверьте ступени.");
            }
        });
    }
}
