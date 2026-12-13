use super::{joint_angle::JointAngle, *};
use egui::{Button, TextEdit};

pub(super) fn turn_buttons(ui: &mut egui::Ui, clockwise: &mut bool) {
    option(ui, clockwise, true, "Вправо");
    option(ui, clockwise, false, "Влево");
}
#[derive(Default)]
pub(super) struct AngleTool {
    first: Option<String>,
    pub pair: Option<JointAngle>,
    pub degrees: String,
    pub initial_only: bool,
    focus: bool,
    release: Option<Key>,
    replace: bool,
    pub remove_unused: bool,
    error: Option<String>,
}

impl AngleTool {
    pub fn contains(&self, l: &str) -> bool {
        self.first.as_deref() == Some(l)
            || self
                .pair
                .as_ref()
                .is_some_and(|p| p.links.iter().any(|a| a == l))
    }

    fn valid(&self) -> bool {
        number(&self.degrees).is_some_and(|v| (0. ..=180.).contains(&v))
    }

    pub fn status(&self, d: &Draft) -> String {
        if let Some(error) = &self.error {
            return error.clone();
        }
        if self.pair.is_none() {
            return if self.first.is_some() {
                "Выберите второе звено с общим шарниром.".into()
            } else {
                "Выберите первое звено.".into()
            };
        }
        if !self.valid() {
            return "Введите угол от 0° до 180°.".into();
        }
        if self.initial_only {
            return "Шарнир останется подвижным. Угол задан только для первого положения.".into();
        }
        if d.links().len() * 3 == d.pairs.len() * 2 + 1 {
            "После объединения W = 0. Схему можно сохранить, но она не будет двигаться.".into()
        } else {
            "Два плеча станут одним жёстким звеном. При движении угол сохраняется.".into()
        }
    }
}

impl Editor {
    pub(super) fn pick_angle_arm(&mut self, link: &str) {
        if self.draft.rod(link).is_none() {
            self.angle.error = Some("Выберите прямое звено с двумя шарнирами.".into());
            return;
        }
        let Some(first) = self
            .angle
            .first
            .as_deref()
            .filter(|_| self.angle.pair.is_none())
        else {
            self.angle = AngleTool {
                first: Some(link.to_owned()),
                ..Default::default()
            };
            return;
        };
        if first == link {
            self.angle = Default::default();
            return;
        }
        let Some(mut pair) = JointAngle::between(&self.draft, first, link) else {
            self.angle.error = Some(format!("У звеньев {first} и {link} нет общего шарнира."));
            return;
        };
        let mut degrees = String::from("90");
        let mut initial_only = false;
        for (k, v) in &self.draft.values {
            if let Key::JointAngle(existing) = k
                && existing.same_links(&pair)
            {
                pair = existing.clone();
                degrees = v.clone();
                initial_only = true;
            }
        }
        let [a, b, c] = pair.points(&self.draft).unwrap();
        let slider = [&a, &c].into_iter().find_map(|name| {
            let i = self.draft.pairs.iter().position(|q| q.name == *name)?;
            let angle = self.axis_angle(i)?.to_radians();
            let key = if angle.cos().abs() >= angle.sin().abs() {
                Key::X(name.clone())
            } else {
                Key::Y(name.clone())
            };
            self.draft.values.contains_key(&key).then_some(key)
        });
        if !initial_only
            && let (Some(p), Some(q)) = (self.draft.xy(&a), self.draft.xy(&b))
            && let Some(end) = self
                .draft
                .pairs
                .iter()
                .find(|pt| pt.name == c && pt.has(&pair.links[1]))
            && let Some(next) = end.links.iter().find(|link| {
                !link.is_empty() && **link != pair.links[1] && **link != self.draft.ground
            })
            && let Some(target) = self
                .draft
                .pairs
                .iter()
                .find(|pt| pt.name != c && pt.has(next))
                .and_then(|pt| {
                    if pt.has(&self.draft.ground) {
                        pt.xy
                    } else {
                        self.draft.slot(pt)?.support.xy
                    }
                })
        {
            pair.clockwise = super::joint_angle::side(p, q, target);
        }
        self.angle = AngleTool {
            pair: Some(pair),
            degrees,
            initial_only,
            release: slider,
            replace: true,
            remove_unused: true,
            focus: true,
            ..Default::default()
        };
        self.fit();
    }

    pub(super) fn angle_bar(&mut self, ui: &mut egui::Ui) {
        let prompt = if let Some(pair) = &self.angle.pair {
            pair.label(&self.draft)
        } else if let Some(l) = &self.angle.first {
            format!("Звено {l} выбрано. Укажите второе звено")
        } else {
            "Укажите первое звено на чертеже или в списке".to_owned()
        };
        ui.label(RichText::new(prompt).color(TEAL));
        if (self.angle.first.is_some() || self.angle.pair.is_some())
            && ui.button("Выбрать заново").clicked()
        {
            self.angle = Default::default();
        }
        if ui.button("Закрыть").clicked() {
            self.escape();
        }
    }

    pub(super) fn angle_fields(&mut self, ui: &mut egui::Ui) {
        let Some(mut pair) = self.angle.pair.clone() else {
            ui.label(RichText::new("Угол между звеньями").size(17.).color(INK));
            let mut selected = None;
            let mut count = 0;
            for l in self.draft.links() {
                let Some([a, b]) = self.draft.rod(&l) else {
                    continue;
                };
                count += 1;
                let active = self.angle.contains(&l);
                let compatible = self.angle.first.as_ref().is_none_or(|first| {
                    active || JointAngle::between(&self.draft, first, &l).is_some()
                });
                if ui
                    .add_enabled(
                        compatible,
                        Button::selectable(
                            active,
                            RichText::new(format!("{l}    {a}{b}")).color(if active {
                                Color32::WHITE
                            } else {
                                INK
                            }),
                        )
                        .min_size(egui::vec2(102., 28.)),
                    )
                    .clicked()
                {
                    selected = Some(l);
                }
            }
            if count < 2 {
                ui.label("Проведите два звена с общим шарниром.");
            }
            if let Some(l) = selected {
                self.pick_angle_arm(&l);
            }
            return;
        };
        let Some(points) = pair.points(&self.draft) else {
            self.escape();
            return;
        };
        let [a, b, c] = &points;
        let [left, right] = &pair.links;
        ui.label(
            RichText::new(format!("Угол {a}{b}{c}"))
                .color(INK)
                .size(18.),
        );
        ui.horizontal(|ui| {
            ui.label(format!("{left}   {a}{b}"));
            ui.separator();
            ui.label(format!("{right}   {b}{c}"));
            if let Some(n) = pair.opening(&self.draft, &self.review) {
                ui.separator();
                ui.label(format!("Сейчас {}°", short(&decimal(n))));
            }
        });
        ui.separator();
        ui.horizontal(|ui| {
            option(ui, &mut self.angle.initial_only, false, "Жёсткое звено");
            option(ui, &mut self.angle.initial_only, true, "Начальный угол");
        });
        let mut enter = false;
        ui.horizontal(|ui| {
            ui.label(format!("Угол {a}{b}{c}"));
            let edit = ui.add(
                TextEdit::singleline(&mut self.angle.degrees)
                    .desired_width(80.)
                    .char_limit(16),
            );
            if self.angle.focus {
                edit.request_focus();
                self.angle.focus = false;
                if let Some(mut state) = TextEdit::load_state(ui.ctx(), edit.id) {
                    use egui::text::{CCursor, CCursorRange};
                    state.cursor.set_char_range(Some(CCursorRange::two(
                        CCursor::new(0),
                        CCursor::new(self.angle.degrees.chars().count()),
                    )));
                    TextEdit::store_state(ui.ctx(), edit.id, state);
                }
            }
            if edit.changed() {
                self.angle.error = None;
            }
            enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.label("°");
            if ui.button("90°").clicked() {
                self.angle.degrees = "90".into();
                self.angle.error = None;
            }
        });
        ui.horizontal(|ui| {
            ui.label(format!("От {a}{b}"));
            turn_buttons(ui, &mut pair.clockwise);
        });
        if let Some(key) = &self.angle.release {
            ui.checkbox(
                &mut self.angle.replace,
                format!("Пересчитать {} по углу", key.label(&self.draft)),
            );
        }
        if !self.angle.initial_only {
            if let Some((_, link)) = self.draft.unused_support(Some(a)) {
                ui.checkbox(
                    &mut self.angle.remove_unused,
                    format!("Убрать незавершённое звено {link} в {a}"),
                );
            }
            ui.label(format!(
                "Звено {left} сохранит оба плеча. В точке {b} шарнира не будет."
            ));
        }
        self.angle.pair = Some(pair);
        ui.add_space(6.);
        let action = if self.angle.initial_only {
            "Задать начальный угол"
        } else {
            "Объединить"
        };
        let button = Button::new(RichText::new(action).color(Color32::WHITE))
            .fill(TEAL)
            .min_size(egui::vec2(120., 30.));
        if (ui.add_enabled(self.angle.valid(), button).clicked() || enter) && self.angle.valid() {
            self.apply_angle();
        }
    }
    pub(super) fn apply_angle(&mut self) {
        let Some(pair) = self.angle.pair.clone() else {
            return;
        };
        let Some([a, b, c]) = pair.points(&self.draft) else {
            return;
        };
        let mut next = self.draft.clone();
        let degrees = normalize_number(&self.angle.degrees);
        if self.angle.replace
            && let Some(key) = &self.angle.release
        {
            next.values.remove(key);
        }
        for name in [&a, &c] {
            if let Some(i) = next.pairs.iter().position(|p| p.name == *name)
                && let Some((guide, l)) = next.slider_at(i)
                && !next.drivers.contains(&l)
                && let Some(angle) = self.axis_angle(i)
            {
                let axis = next.pairs[guide].name.clone();
                let along = if angle.rem_euclid(180.) == 0. {
                    Some(Key::X(axis))
                } else if angle.rem_euclid(180.) == 90. {
                    Some(Key::Y(axis))
                } else {
                    None
                };
                if let Some(k) = along {
                    next.values.entry(k).or_insert("0".into());
                }
            }
        }
        if self.angle.initial_only {
            next.values
                .retain(|k, _| !matches!(k, Key::JointAngle(other) if other.same_links(&pair)));
            next.values.remove(&next.heading_key(&pair.links[1]));
            next.values.remove(&Key::Choice(b));
            next.values.insert(Key::JointAngle(pair), degrees);
        } else {
            if self.angle.remove_unused
                && let Some((i, _)) = next.unused_support(Some(&a))
            {
                next.remove_pair(i);
            }
            if let Err(message) = pair.merge(&mut next, &self.review, &degrees) {
                self.angle.error = Some(message);
                return;
            }
        }
        for name in [&c, &a] {
            if let Some(xy) = self.draft.xy(name) {
                let result = Review::check(&mut next, &self.title);
                if let Some(choice) = result.pending_choice(&next, name) {
                    let pick = if distance(choice.points[0], xy) <= distance(choice.points[1], xy) {
                        "1"
                    } else {
                        "2"
                    };
                    next.values.insert(choice.key(), pick.into());
                }
            }
        }
        self.draft = next;
        self.selected = None;
        self.escape();
        self.dimensions = true;
        self.fit();
    }
}
