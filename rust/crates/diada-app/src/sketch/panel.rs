use super::*;
use crate::analysis::Motion;
use diada_core::PairKind;

fn heading(ui: &mut egui::Ui, text: &str, width: f32) {
    ui.allocate_ui_with_layout(
        egui::vec2(width, 17.),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_min_width(width);
            ui.label(RichText::new(text).size(13.).color(MUTED));
        },
    );
}

fn name_edit(ui: &mut egui::Ui, text: &mut String, width: f32) -> egui::Response {
    let resp = ui.add(
        egui::TextEdit::singleline(text)
            .char_limit(2)
            .desired_width(width),
    );
    if resp.changed() {
        text.make_ascii_uppercase();
    }
    resp
}

fn section(ui: &mut egui::Ui, title: &str) {
    ui.add_space(4.);
    ui.label(RichText::new(title).strong().color(INK).size(16.));
}

fn series_preview(ui: &mut egui::Ui, motion: &Motion, start: Option<f64>, count: usize) {
    let (Some(first), Some(step)) = (start, number(&motion.step)) else {
        return;
    };
    if count < 2 {
        return;
    }
    if step == 0. {
        ui.colored_label(
            MUTED,
            if motion.rotational {
                "При нулевом шаге угол не меняется."
            } else {
                "При нулевом шаге ход не меняется."
            },
        );
        return;
    }
    let unit = if motion.rotational { "°" } else { " мм" };
    ui.horizontal_wrapped(|ui| {
        for i in 0..count.min(3) {
            if i > 0 {
                let (r, _) = ui.allocate_exact_size(egui::vec2(17., 12.), egui::Sense::hover());
                symbols::arrow(
                    ui.painter(),
                    r.left_center(),
                    r.right_center(),
                    egui::Stroke::new(1.4, TEAL),
                );
            }
            let value = decimal(first + step * i as f64).replace('.', ",");
            ui.colored_label(TEAL, format!("{value}{unit}"));
        }
        if count > 3 {
            ui.colored_label(TEAL, "…");
        }
    });
}

pub(crate) fn motion_fields(
    ui: &mut egui::Ui,
    motion: &mut Motion,
    position_unit: &str,
    start: impl FnOnce(&mut egui::Ui, f32),
) {
    let rotation = motion.rotational;
    let sign = motion.reversed();
    let conflict = motion.opposite_signs();
    ui.horizontal_wrapped(|ui| {
        let labels = if rotation {
            ["Против часовой", "По часовой"]
        } else {
            ["Вдоль оси", "Против оси"]
        };
        for (negative, label) in [false, true].into_iter().zip(labels) {
            let selected = !conflict && sign == Some(negative);
            let text = RichText::new(label).color(if selected { Color32::WHITE } else { INK });
            let button = egui::Button::selectable(selected, text).min_size(egui::vec2(0., 26.));
            if ui
                .add_enabled(sign.is_some(), button)
                .on_hover_text("Изменить знаки скорости и шага серии")
                .clicked()
            {
                motion.set_reversed(negative);
            }
        }
    });
    let width = (ui.available_width() - 181.).clamp(67., 122.);
    egui::Grid::new("motion_values")
        .min_col_width(0.)
        .spacing(egui::vec2(7., 6.))
        .show(ui, |ui| {
            ui.label(if rotation {
                "Начальный угол"
            } else {
                "Начальный ход"
            });
            start(ui, width);
            ui.label(position_unit);
            ui.end_row();
            for (label, value, unit) in [
                (
                    "Скорость",
                    &mut motion.rate,
                    if rotation { "рад/с" } else { "м/с" },
                ),
                (
                    "Ускорение",
                    &mut motion.acceleration,
                    if rotation { "рад/с²" } else { "м/с²" },
                ),
                ("Шаг серии", &mut motion.step, position_unit),
            ] {
                let valid = crate::analysis::parse(value).is_ok();
                ui.label(label);
                ui.add_sized(
                    [width, 24.],
                    egui::TextEdit::singleline(value)
                        .desired_width(width - 10.)
                        .text_color(if valid { INK } else { RED }),
                );
                ui.label(unit);
                ui.end_row();
            }
        });
    if conflict {
        ui.colored_label(WARN, "Шаг серии и скорость направлены в разные стороны.");
    } else if sign.is_none() {
        ui.label("Для выбора направления задайте скорость или шаг.");
    }
}

impl Editor {
    pub(super) fn panel(&mut self, ui: &mut egui::Ui) -> Option<Intent> {
        let mut intent = None;
        ui.spacing_mut().item_spacing = egui::vec2(6., 6.);
        ui.horizontal(|ui| {
            for (page, label) in [
                (Page::Geometry, "Данные"),
                (Page::Pairs, "Связи"),
                (Page::Loads, "Точки и силы"),
            ] {
                let active = self.page == page;
                let text = RichText::new(label)
                    .color(if active { TEAL } else { INK })
                    .size(15.);
                let tab = ui.add(
                    egui::Button::new(text)
                        .frame(false)
                        .min_size(egui::vec2(65., 26.)),
                );
                if active {
                    ui.painter().line_segment(
                        [tab.rect.left_bottom(), tab.rect.right_bottom()],
                        egui::Stroke::new(2., TEAL),
                    );
                }
                if tab.clicked() {
                    if self.tool == Tool::Angle && page != Page::Geometry {
                        self.escape();
                    }
                    self.page = page;
                    self.inline = None;
                }
            }
        });
        ui.separator();
        let height = (ui.available_height() - 102.).max(60.);
        ui.allocate_ui(egui::vec2(ui.available_width(), height), |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .id_salt((
                    "sheet",
                    self.page as u8,
                    self.tool == Tool::Drive,
                    self.tool == Tool::Angle,
                ))
                .max_height(height)
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    match self.page {
                        Page::Geometry if self.tool == Tool::Drive => self.driver_fields(ui),
                        Page::Geometry if self.tool == Tool::Angle => self.angle_fields(ui),
                        Page::Geometry => self.geometry(ui),
                        Page::Pairs => self.pairs(ui),
                        Page::Loads => self.loads(ui),
                    }
                });
        });
        ui.separator();
        if self.draft.pairs.is_empty() && self.initial.pairs.is_empty() {
            return None;
        }
        let color = if self.tool == Tool::Angle {
            MUTED
        } else if self.direction.invalid() {
            WARN
        } else if self.direction.pin.is_some() {
            MUTED
        } else if self.can_calculate() {
            TEAL
        } else {
            WARN
        };
        ui.allocate_ui(egui::vec2(ui.available_width(), 40.), |ui| {
            let text = self.status();
            let label = egui::Label::new(RichText::new(&text).color(color).size(13.5)).wrap();
            let key = self
                .review
                .errors
                .first()
                .map_or_else(|| self.review.missing.first(), |(k, _)| k.as_ref());
            if let Some(key) = key
                && self.tool != Tool::Angle
                && self.direction.pin.is_none()
                && !self.direction.invalid()
                && self.paste_error.is_none()
                && !self
                    .review
                    .choices
                    .iter()
                    .any(|c| !self.draft.values.contains_key(&c.key()))
            {
                if ui
                    .add(label.sense(egui::Sense::click()))
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text("Перейти к полю")
                    .clicked()
                {
                    self.focus_field(key.clone());
                }
            } else {
                ui.add(label).on_hover_text(text);
            }
        });
        ui.horizontal(|ui| {
            let ok = self.valid();
            let calc =
                egui::Button::new(RichText::new("Рассчитать").strong().color(Color32::WHITE))
                    .fill(TEAL)
                    .min_size(egui::vec2(108., 30.));
            if ui.add_enabled(self.can_calculate(), calc).clicked() {
                intent = Some(Intent::Calculate);
            }
            if self.tool != Tool::Angle
                && let Some((i, link)) = self.draft.unused_support(None)
            {
                let pin = &self.draft.pairs[i];
                let label = format!("Убрать {} {}–{}", pin.name, pin.links[0], pin.links[1]);
                if ui
                    .button(label)
                    .on_hover_text(format!(
                        "Звено {link} имеет только один шарнир. Удалить эту строку."
                    ))
                    .clicked()
                {
                    self.remove_row(i);
                }
            } else if ui
                .add_enabled(
                    ok,
                    egui::Button::new("Применить").min_size(egui::vec2(90., 30.)),
                )
                .clicked()
            {
                intent = Some(Intent::Apply);
            }
            if self.editing_existing {
                if ui
                    .button("Отмена")
                    .on_hover_text("Вернуться к исходному механизму без изменений")
                    .clicked()
                {
                    intent = Some(Intent::Cancel)
                }
            } else if ui
                .add_enabled(self.changed(), egui::Button::new("Сбросить"))
                .on_hover_text("Вернуть сохранённый эскиз. Ctrl+Z отменяет сброс.")
                .clicked()
            {
                self.draft = self.saved.as_ref().unwrap_or(&self.initial).clone();
                self.escape();
                self.selected = None;
                if self.draft.pairs.is_empty() {
                    self.tool = Tool::Link
                }
            }
        });
        intent
    }
    fn new_coordinate(&mut self) {
        self.escape();
        let name = self.draft.add_coordinate();
        self.selected = Some(Selected::Parameter(Key::X(name)));
        self.focus = true;
        self.tool = Tool::Link;
    }
    fn driver_fields(&mut self, ui: &mut egui::Ui) {
        for link in self.draft.drivers.clone() {
            let Some((base, end)) = self.review.driver_pair(&self.draft, &link) else {
                ui.label("Выберите звено с опорой или ползун на направляющей стойки.");
                continue;
            };
            let rotation = base.kind == PairKind::Revolute;
            let description = match (base.kind, end.kind) {
                (PairKind::Revolute, PairKind::Revolute) => {
                    format!("Угол {}{} от положительной оси X", base.name, end.name)
                }
                (PairKind::Revolute, _) => format!("Поворот вокруг {}", base.name),
                _ => format!("Ход от {} вдоль направляющей", base.name),
            };
            section(ui, &format!("Ведущее звено {link}"));
            let key = if let Some(bend) = self.draft.bend(&link) {
                ui.label(format!("Угол {} от положительной оси X", bend.arm_name(0)));
                bend.heading(0)
            } else {
                ui.label(description);
                Key::Start(link.clone(), rotation)
            };
            let start = self.review.value(&self.draft, &key).and_then(number);
            let mut motion = self.draft.motion_for(&link, rotation);
            let before = motion.clone();
            ui.push_id(&link, |ui| {
                motion_fields(ui, &mut motion, key.unit(), |ui, width| {
                    self.cell(ui, key, width, None);
                });
            });
            series_preview(ui, &motion, start, self.draft.positions);
            if self.draft.forces && !rotation {
                ui.colored_label(
                    WARN,
                    "Для ведущего ползуна доступны только кинематические результаты.",
                );
            }
            if before != motion {
                self.draft.motion.insert(link, motion);
            }
            ui.separator();
        }
        ui.horizontal(|ui| {
            ui.label("Положений");
            ui.add(egui::DragValue::new(&mut self.draft.positions).range(1..=65535));
            if ui.button("К размерам").clicked() {
                self.escape();
            }
        });
    }
    fn geometry(&mut self, ui: &mut egui::Ui) {
        if self.draft.pairs.is_empty() {
            section(ui, "Готовые схемы");
            for slider in [true, false] {
                if ribbon::preset(ui, slider) {
                    self.preview_example(slider);
                }
            }
            ui.add_space(4.);
            section(ui, "По исходным данным");
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button("Ввести координаты")
                    .on_hover_text("В ячейку X можно вставить два столбца из таблицы")
                    .clicked()
                {
                    self.new_coordinate();
                }
                if ui.button("Ввести пары").clicked() {
                    self.page = Page::Pairs;
                }
            });
            return;
        }
        let params = self.review.params.clone();
        let width = (ui.available_width() - 22.).max(250.);
        let first = width * 0.32;
        let cell = (width - first) / 2.;
        ui.horizontal(|ui| {
            ui.label(RichText::new("Задано").color(INK).size(13.));
            ui.separator();
            ui.label(RichText::new("Вычислено").color(TEAL).size(13.));
            ui.separator();
            ui.label(RichText::new("?  Неизвестно").color(WARN).size(13.));
        });
        ui.horizontal(|ui| {
            section(ui, "Координаты");
            if ui.button("+ Шарнир").clicked() {
                self.new_coordinate();
            }
        });
        let mut names = self.draft.coordinate_names();
        for bend in &self.draft.bends {
            let after = names
                .iter()
                .position(|(name, _)| *name == bend.points[0])
                .map_or(names.len(), |i| i + 1);
            names.insert(after, (bend.points[1].clone(), PairKind::Point));
        }
        let preview = self.preview_axis();
        egui::Grid::new("xy_data").spacing([6., 4.]).show(ui, |ui| {
            heading(ui, "Пара", first);
            heading(ui, "X, мм", cell);
            heading(ui, "Y, мм", cell);
            ui.end_row();
            for (name, kind) in names {
                let label = if kind == PairKind::Prismatic {
                    format!("{name}₁ · ось")
                } else if kind == PairKind::Point {
                    format!("{name} · изгиб")
                } else {
                    name.clone()
                };
                let selected = self
                    .selected_joint()
                    .is_some_and(|i| self.draft.pairs[i].name == name);
                let text = RichText::new(label).color(if selected { Color32::WHITE } else { INK });
                let mut row = ui.selectable_label(selected, text);
                if kind == PairKind::Prismatic {
                    row =
                        row.on_hover_text(format!("Координаты любой точки на направляющей {name}"));
                }
                if row.clicked()
                    && let Some(i) = self.draft.pairs.iter().position(|p| p.name == name)
                {
                    if self.tool == Tool::Slot {
                        let xy = self.draft.pairs[i].xy.unwrap_or_default();
                        self.slot_click(Some(self.slider_pin(i).unwrap_or(i)), None, xy);
                    } else if self.tool == Tool::Slider
                        && let Some(pin) = self.slider_pin(i)
                    {
                        self.finish(pin, Tool::Slider);
                    } else {
                        self.selected = Some(Selected::Joint(i));
                    }
                }
                self.cell(ui, Key::X(name.clone()), cell, preview.as_ref());
                self.cell(ui, Key::Y(name), cell, preview.as_ref());
                ui.end_row();
            }
        });
        if self.draft.can_chain() && ui.button("Соединить по порядку").clicked() {
            self.escape();
            self.draft.chain();
            self.tail = Some(self.draft.pairs.len() - 1);
            self.selected = self.tail.map(Selected::Joint);
            self.tool = Tool::Link;
        }
        for choice in &self.review.choices {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("{} ", choice.name));
                for (i, [x, y]) in choice.points.into_iter().enumerate() {
                    let k = choice.key();
                    let n = (i + 1).to_string();
                    let active = self.draft.values.get(&k) == Some(&n);
                    let text = format!("{n}  ({}, {})", short(&decimal(x)), short(&decimal(y)));
                    if ui
                        .selectable_label(
                            active,
                            RichText::new(text).color(if active { Color32::WHITE } else { INK }),
                        )
                        .clicked()
                    {
                        if active {
                            self.draft.values.remove(&k);
                        } else {
                            self.draft.values.insert(k, n);
                        }
                        self.camera = Default::default();
                    }
                }
            });
        }
        let lengths = params
            .iter()
            .filter_map(|k| {
                if let Key::Length(l) = k {
                    Some(l.clone())
                } else {
                    None
                }
            })
            .collect::<Vec<_>>();
        if !lengths.is_empty() {
            section(ui, "Звенья");
            egui::Grid::new("link_data")
                .spacing([6., 4.])
                .show(ui, |ui| {
                    heading(ui, "Звено", first);
                    heading(ui, "Длина, мм", cell);
                    heading(ui, "Угол от X, °", cell);
                    ui.end_row();
                    for l in lengths {
                        if let Some(bend) = self.draft.bend(&l).cloned() {
                            for i in 0..2 {
                                let active = self.selected == Some(Selected::Link(l.clone()));
                                if ui
                                    .selectable_label(
                                        active,
                                        format!("{l}    {}", bend.arm_name(i)),
                                    )
                                    .clicked()
                                {
                                    self.selected = Some(Selected::Link(l.clone()));
                                }
                                self.cell(ui, bend.length(i), cell, None);
                                if i == 0 {
                                    self.cell(ui, bend.heading(i), cell, None);
                                } else {
                                    let val = self
                                        .review
                                        .value(&self.draft, &bend.heading(i))
                                        .map_or_else(|| "?".into(), short);
                                    ui.colored_label(TEAL, val);
                                }
                                ui.end_row();
                            }
                            continue;
                        }
                        let phi = if self.draft.drivers.contains(&l) {
                            Key::Start(l.clone(), true)
                        } else {
                            Key::Heading(l.clone())
                        };
                        let mut joints = self
                            .draft
                            .pairs
                            .iter()
                            .filter(|p| p.has(&l))
                            .take(2)
                            .map(|p| p.name.as_str());
                        let label = self
                            .review
                            .headings
                            .iter()
                            .find(|(k, _)| *k == phi)
                            .map(|(_, s)| s.clone())
                            .unwrap_or_else(|| {
                                let a = joints.next().unwrap_or_default();
                                let b = joints.next().unwrap_or_default();
                                if self
                                    .draft
                                    .pairs
                                    .iter()
                                    .any(|p| p.name == b && p.has(&self.draft.ground))
                                {
                                    format!("{b}{a}")
                                } else {
                                    format!("{a}{b}")
                                }
                            });
                        if ui
                            .selectable_label(
                                self.selected == Some(Selected::Link(l.clone())),
                                format!("{l}    {label}"),
                            )
                            .clicked()
                        {
                            self.selected = Some(Selected::Link(l.clone()));
                        }
                        self.cell(ui, Key::Length(l), cell, None);
                        self.cell(ui, phi, cell, None);
                        ui.end_row();
                    }
                });
        }
        for (i, bend) in self.draft.bends.clone().iter().enumerate() {
            ui.horizontal_wrapped(|ui| {
                ui.label(bend.label());
                self.cell(ui, bend.angle(), 64., None);
                ui.label("°");
                angle_tool::turn_buttons(ui, &mut self.draft.bends[i].clockwise);
            });
        }
        let angles = self
            .draft
            .values
            .keys()
            .filter(|k| matches!(k, Key::JointAngle(_)))
            .cloned()
            .collect::<Vec<_>>();
        for k in angles {
            ui.horizontal_wrapped(|ui| {
                ui.label(k.label(&self.draft))
                    .on_hover_text("Угол в начальном положении. Шарнир подвижен.");
                self.cell(ui, k.clone(), 64., None);
                ui.label("°");
                if ui
                    .small_button("×")
                    .on_hover_text("Убрать начальный угол")
                    .clicked()
                {
                    self.draft.values.remove(&k);
                }
            });
        }
        let mut rest = params
            .iter()
            .filter(|k| {
                matches!(
                    k,
                    Key::Guide(_) | Key::Offset(_) | Key::Between(_) | Key::Start(_, false)
                ) || matches!(k,Key::Start(l,true) if !params.contains(&Key::Length(l.clone())))
            })
            .cloned()
            .collect::<Vec<_>>();
        for i in 0..self.draft.pairs.len() {
            let guide = &self.draft.pairs[i];
            let Some(slot) = self.draft.slot(guide) else {
                continue;
            };
            section(ui, &format!("Кулиса {}", guide.name));
            let groups = if self.draft.groups.is_empty() {
                &self.review.groups
            } else {
                &self.draft.groups
            };
            let current = slot.on_link(groups);
            let mut on_link = current;
            ui.horizontal_wrapped(|ui| {
                ui.label("Камень");
                option(
                    ui,
                    &mut on_link,
                    false,
                    &format!("На опоре {}", slot.support.name),
                );
                option(
                    ui,
                    &mut on_link,
                    true,
                    &format!("В шарнире {}", slot.pin.name),
                );
            });
            let offsets = [slot.moving_link, slot.fixed_link].map(|l| Key::Offset(l.to_owned()));
            rest.retain(|k| !offsets.contains(k));
            self.show_params(ui, offsets.to_vec(), None);
            if on_link != current {
                self.draft.slot_order(i, on_link);
            }
        }
        if !rest.is_empty() {
            section(ui, "Направляющие");
            self.show_params(ui, rest, preview.as_ref());
        }
        for k in params.iter().filter(|k| matches!(k, Key::Branch(..))) {
            ui.horizontal(|ui| {
                ui.label(k.label(&self.draft));
                for (sign, label) in [("+", "I"), ("-", "II")] {
                    let chosen = self.review.value(&self.draft, k) == Some(sign);
                    let button = egui::Button::new(RichText::new(label).color(if chosen {
                        Color32::WHITE
                    } else {
                        INK
                    }))
                    .min_size(egui::vec2(44., 24.))
                    .fill(if chosen {
                        TEAL
                    } else {
                        Color32::from_gray(232)
                    });
                    if ui.add(button).clicked() {
                        if chosen {
                            self.draft.values.remove(k);
                        } else {
                            self.draft.values.insert(k.clone(), sign.into());
                        }
                        self.selected = Some(Selected::Parameter(k.clone()));
                        self.fit();
                    }
                }
            });
        }
        if ui
            .button("Очистить размеры")
            .on_hover_text("Оставить схему и начало отсчёта. Ctrl+Z вернёт исходные данные.")
            .clicked()
        {
            self.draft.clear_dimensions();
        }
    }
    fn cell(&mut self, ui: &mut egui::Ui, k: Key, width: f32, preview: Option<&Draft>) {
        if let Some(trial) = preview
            && trial.values.get(&k) != self.draft.values.get(&k)
        {
            let value = trial
                .values
                .get(&k)
                .map_or_else(|| "?".into(), |s| short(s));
            let old = self
                .review
                .value(&self.draft, &k)
                .map_or_else(|| "?".into(), short);
            ui.add_sized(
                egui::vec2(width, 24.),
                egui::Label::new(RichText::new(value).color(TEAL).strong()),
            )
            .on_hover_text(format!("До поворота  {old} {}", k.unit()));
            return;
        }
        let id = ui.make_persistent_id(("num", &k));
        if let Key::X(name) = &k
            && ui.memory(|m| m.has_focus(id))
        {
            let paste = ui.input_mut(|i| {
                let at = i.events.iter().position(
                    |e| matches!(e,egui::Event::Paste(s) if s.contains(['\n','\t',';'])),
                )?;
                if let egui::Event::Paste(s) = i.events.remove(at) {
                    Some(s)
                } else {
                    None
                }
            });
            if let Some(raw) = paste {
                self.paste_error = self.draft.paste_xy(name, &raw).err();
            }
        }
        let selected = self.selected.as_ref() == Some(&Selected::Parameter(k.clone()));
        let mut text = self.draft.values.get(&k).cloned().unwrap_or_default();
        let auto = self.review.derived.get(&k);
        let invalid = self
            .review
            .errors
            .iter()
            .any(|(e, _)| e.as_ref() == Some(&k));
        let color = if invalid { RED } else { INK };
        let hint = auto.map(|s| short(s)).unwrap_or_else(|| "?".into());
        let size = egui::vec2(width, 24.);
        let field = egui::TextEdit::singleline(&mut text)
            .id(id)
            .desired_width(width - 10.)
            .hint_text(hint)
            .text_color(color);
        let weak = ui.visuals().weak_text_color;
        ui.visuals_mut().weak_text_color = Some(if auto.is_some() { TEAL } else { WARN });
        let response = ui.add_sized(size, field);
        ui.visuals_mut().weak_text_color = weak;
        if invalid || selected {
            ui.painter().line_segment(
                [response.rect.left_bottom(), response.rect.right_bottom()],
                egui::Stroke::new(1.5, if invalid { RED } else { TEAL }),
            );
        }
        if selected && self.focus && self.inline.is_none() {
            response.request_focus();
            response.scroll_to_me(Some(egui::Align::Center));
            self.focus = false;
        }
        if response.has_focus() {
            self.selected = Some(Selected::Parameter(k.clone()));
        }
        if response.changed() {
            self.draft.edit_value(&k, &text);
            self.camera = Default::default();
        }
        if let Some((_, issue)) = self
            .review
            .errors
            .iter()
            .find(|(e, _)| e.as_ref() == Some(&k))
        {
            response.on_hover_text(issue);
        } else if let Some(value) = auto {
            response.on_hover_text(format!(
                "Вычислено {} {}. Введите число, чтобы задать вручную.",
                value,
                k.unit()
            ));
        } else if matches!(k, Key::Guide(_)) {
            response.on_hover_text("Угол от +X против часовой стрелки. При изменении угла здесь точка на оси остаётся на месте.");
        } else if let Key::Angle(link, point) = &k
            && let [a, b] =
                resolve::primary(&self.draft, link, self.review.pose.as_ref()).as_slice()
            && a.kind == PairKind::Revolute
            && b.kind == PairKind::Revolute
        {
            response.on_hover_text(format!(
                "От {0}{1} к {0}{point}. Положительный угол отсчитывается против часовой стрелки. При движении звена {link} угол сохраняется.",
                a.name, b.name
            ));
        } else if matches!(k, Key::Offset(_)) {
            response.on_hover_text(
                "Смотрите вдоль стрелки. Справа от оси — плюс, слева — минус. На оси — ноль.",
            );
        } else if matches!(k, Key::X(_)) {
            response.on_hover_text("Можно вставить из таблицы сразу два столбца X и Y. Пустая ячейка или ? означает неизвестную координату.");
        }
    }
    fn show_params(&mut self, ui: &mut egui::Ui, params: Vec<Key>, preview: Option<&Draft>) {
        for k in params {
            let name = k.label(&self.draft);
            ui.horizontal(|ui| {
                let width = (ui.available_width() - 150.).max(100.);
                ui.allocate_ui_with_layout(
                    egui::vec2(width, 24.),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.set_min_width(width);
                        ui.add(egui::Label::new(RichText::new(&name).color(INK)).truncate())
                            .on_hover_text(&name);
                    },
                );
                self.cell(ui, k.clone(), 87., preview);
                ui.label(RichText::new(k.unit()).size(13.).color(MUTED));
            });
        }
    }
    fn pairs(&mut self, ui: &mut egui::Ui) {
        section(ui, "Стойка и ведущие звенья");
        ui.horizontal_wrapped(|ui| {
            ui.label("Стойка");
            name_edit(ui, &mut self.draft.ground, 32.);
            ui.label(if self.draft.drivers.len() == 1 {
                "Ведущее"
            } else {
                "Ведущие"
            });
            for name in &mut self.draft.drivers {
                name_edit(ui, name, 32.);
            }
            if ui
                .small_button("+")
                .on_hover_text("Добавить ведущее звено")
                .clicked()
            {
                self.draft.drivers.push(String::new());
            }
            if self.draft.drivers.len() > 1 && ui.small_button("−").clicked() {
                self.draft.drivers.pop();
            }
        });
        section(ui, "Кинематические пары");
        for bend in &self.draft.bends {
            ui.label(format!(
                "{} — одно звено {}. В {} нет шарнира.",
                bend.points.concat(),
                bend.link,
                bend.points[1]
            ));
        }
        let mut remove = None;
        let mut rename = None;
        let unused = self.draft.unused_support(None).map(|(i, _)| i);
        egui::Grid::new("sketch-pairs")
            .spacing([7., 5.])
            .striped(true)
            .show(ui, |ui| {
                for col in ["Пара", "Тип", "Зв. 1", "Зв. 2", ""] {
                    ui.small(col);
                }
                ui.end_row();
                for (i, p) in self.draft.pairs.iter_mut().enumerate() {
                    let selected = matches!(self.selected,Some(Selected::Joint(j)) if j==i);
                    let old = p.name.clone();
                    let a = name_edit(ui, &mut p.name, 38.);
                    if a.changed() {
                        rename = Some((old, p.name.clone()));
                    }
                    let kind = egui::ComboBox::from_id_salt(("pair_type", i))
                        .width(95.)
                        .selected_text(if p.kind == PairKind::Revolute {
                            "R · шарнир"
                        } else {
                            "P · ползун"
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut p.kind, PairKind::Revolute, "R · шарнир");
                            ui.selectable_value(&mut p.kind, PairKind::Prismatic, "P · ползун");
                        });
                    let b = name_edit(ui, &mut p.links[0], 38.);
                    let c = name_edit(ui, &mut p.links[1], 38.);
                    if a.has_focus() || b.has_focus() || c.has_focus() || kind.response.clicked() {
                        self.selected = Some(Selected::Joint(i));
                    }
                    if selected || unused == Some(i) {
                        ui.painter().line_segment(
                            [a.rect.left_bottom(), c.rect.right_bottom()],
                            egui::Stroke::new(1.5, if unused == Some(i) { WARN } else { TEAL }),
                        );
                    }
                    if ui
                        .small_button("×")
                        .on_hover_text("Удалить связь")
                        .clicked()
                    {
                        remove = Some(i);
                    }
                    ui.end_row();
                }
            });
        if let Some((old, new)) = rename {
            self.draft.rename_point(&old, &new);
        }
        if let Some(i) = remove {
            self.remove_row(i)
        }
        if ui.button("+ Пара").clicked() {
            self.escape();
            self.draft
                .pairs
                .push(Joint::new(&self.draft.fresh_name(), "", "", None));
            self.selected = Some(Selected::Joint(self.draft.pairs.len() - 1));
            self.draft.groups.clear();
        }
        ui.separator();
        section(ui, "Порядок диад");
        let mut auto = self.draft.groups.is_empty();
        if ui.checkbox(&mut auto, "Подбирать автоматически").changed() {
            self.draft.groups = if auto {
                Vec::new()
            } else if self.review.groups.is_empty() {
                vec![Default::default()]
            } else {
                self.review.groups.clone()
            };
        }
        if auto {
            for (i, g) in self.review.groups.iter().enumerate() {
                ui.label(format!("{}   Звенья {} и {}", i + 1, g[0], g[1]));
            }
        } else {
            let mut del = None;
            for (i, g) in self.draft.groups.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(format!("Диада {}", i + 1));
                    name_edit(ui, &mut g[0], 38.);
                    name_edit(ui, &mut g[1], 38.);
                    if ui.small_button("×").clicked() {
                        del = Some(i);
                    }
                });
            }
            if let Some(i) = del {
                self.draft.groups.remove(i);
            }
            if ui.button("+ Диада").clicked() {
                self.draft.groups.push(Default::default())
            }
        }
    }
    fn loads(&mut self, ui: &mut egui::Ui) {
        ui.checkbox(&mut self.draft.forces, "Силовой расчёт");
        let mut remove = None;
        let mut rename = None;
        section(ui, "Точки на звеньях");
        if !self.draft.extras.is_empty() {
            egui::Grid::new("extra_points")
                .spacing([9., 5.])
                .striped(true)
                .show(ui, |ui| {
                    ui.small("Назначение");
                    ui.small("Имя");
                    ui.small("Звено");
                    ui.end_row();
                    for (i, e) in self.draft.extras.iter_mut().enumerate() {
                        if self.draft.bends.iter().any(|b| b.points[1] == e.name) {
                            ui.label("Изгиб");
                            ui.label(&e.name);
                            ui.label(&e.owner);
                            ui.end_row();
                            continue;
                        }
                        if !self.draft.forces && e.kind != PairKind::Point {
                            continue;
                        }
                        ui.label(match e.kind {
                            PairKind::ForcePoint => "Сила",
                            PairKind::MassCenter => "Центр масс",
                            _ => "Точка",
                        });
                        let old = e.name.clone();
                        if name_edit(ui, &mut e.name, 42.).changed() {
                            rename = Some((old, e.name.clone()));
                        }
                        name_edit(ui, &mut e.owner, 42.);
                        if ui.small_button("×").clicked() {
                            remove = Some(i);
                        }
                        ui.end_row();
                    }
                });
        }
        if let Some((old, new)) = rename {
            self.draft.rename_point(&old, &new);
        }
        if let Some(i) = remove {
            self.draft.extras.remove(i);
            self.draft.prune_values();
        }
        let mut links = self.draft.links();
        if let Some(Selected::Link(l)) = &self.selected
            && let Some(i) = links.iter().position(|v| v == l)
        {
            links.swap(0, i);
        }
        ui.horizontal_wrapped(|ui| {
            for (label, kind) in [
                ("+ Точка", PairKind::Point),
                ("+ Центр масс", PairKind::MassCenter),
                ("+ Сила", PairKind::ForcePoint),
            ] {
                let owner = links.iter().find(|l| {
                    kind != PairKind::MassCenter
                        || !self
                            .draft
                            .extras
                            .iter()
                            .any(|e| e.kind == kind && e.owner == **l)
                });
                if ui
                    .add_enabled(owner.is_some(), egui::Button::new(label))
                    .clicked()
                    && let Some(l) = owner
                {
                    if kind != PairKind::Point {
                        self.draft.forces = true
                    }
                    let name = self.draft.extra_name(kind, l);
                    self.draft.extras.push(Extra {
                        name,
                        owner: l.clone(),
                        kind,
                    });
                }
            }
        });
        if links.is_empty() {
            ui.label("Сначала добавьте подвижное звено.");
        }
        let (points, loads): (Vec<_>, Vec<_>) = self
            .review
            .params
            .iter()
            .filter(|k| match k {
                Key::Radius(l, p) | Key::Angle(l, p) => {
                    self.draft.bend(l).is_none_or(|b| b.points[1] != *p)
                }
                _ => k.load(&self.draft),
            })
            .cloned()
            .partition(|k| matches!(k, Key::Radius(..) | Key::Angle(..)));
        if !points.is_empty() {
            section(ui, "Положение точек");
            self.show_params(ui, points, None);
        }
        if !loads.is_empty() {
            section(ui, "Массы и нагрузки");
            self.show_params(ui, loads, None);
        }
    }
}
