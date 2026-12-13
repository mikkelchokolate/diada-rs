use super::*;
use crate::drawing::label_layout::{self, Obstacle, Request};
use diada_core::{GroupKind, PairKind};
use egui::{Align2, FontId, Pos2, Rect, Sense, Stroke, Vec2, vec2};
use std::collections::BTreeSet;

mod paint;

#[derive(Default)]
pub(super) struct Camera {
    center: XY,
    scale: f32,
    size: Vec2,
    labels: label_layout::Cache,
}
impl Camera {
    fn init(&mut self, rect: Rect, d: &Draft, review: &Review, dimensions: bool) {
        if self.scale > 0. && (self.size - rect.size()).length_sq() < 16. * 16. {
            return;
        }
        self.size = rect.size();
        let mut min = [f64::INFINITY; 2];
        let mut max = [f64::NEG_INFINITY; 2];
        let visible = review
            .scene
            .iter()
            .flat_map(|s| s.nodes.iter().map(|n| millimetres(n.position)))
            .chain(
                review
                    .choices
                    .iter()
                    .filter(|c| !d.values.contains_key(&c.key()))
                    .flat_map(|c| c.points),
            );
        for p in d
            .pairs
            .iter()
            .filter(|p| p.kind == PairKind::Revolute && review.pending_choice(d, &p.name).is_none())
            .filter_map(|p| p.xy)
            .chain(d.bends.iter().filter_map(|b| b.xy))
            .chain(visible)
        {
            for k in 0..2 {
                min[k] = min[k].min(p[k]);
                max[k] = max[k].max(p[k]);
            }
        }
        if dimensions && min[0].is_finite() {
            let extent = distance(min, max);
            for guide in d
                .pairs
                .iter()
                .filter(|q| q.kind == PairKind::Prismatic && q.has(&d.ground))
            {
                if let Some(point) = review.point(d, &guide.name)
                    && distance(point, min).min(distance(point, max)) <= extent * 2.
                {
                    for k in 0..2 {
                        min[k] = min[k].min(point[k]);
                        max[k] = max[k].max(point[k]);
                    }
                }
            }
        }
        let default = (rect.width() / 650.).clamp(0.7, 1.8);
        if !min[0].is_finite() {
            self.scale = default;
            self.center = [0., 0.];
        } else {
            self.center = [(min[0] + max[0]) / 2., (min[1] + max[1]) / 2.];
            let extent = vec2((max[0] - min[0]) as f32, (max[1] - min[1]) as f32);
            let mut margin = [vec2(80., 78.); 2];
            for (i, pin) in d.pairs.iter().enumerate() {
                if pin.kind != PairKind::Revolute {
                    continue;
                }
                let (Some((j, _)), Some(xy)) = (d.slider_at(i), pin.xy) else {
                    continue;
                };
                let angle = review
                    .value(d, &Key::Guide(d.pairs[j].name.clone()))
                    .and_then(number)
                    .unwrap_or_default();
                let (sin, cos) = angle.to_radians().sin_cos();
                let k = usize::from(sin.abs() > cos.abs());
                let tolerance = 1e-5 + xy[k].abs() * f32::EPSILON as f64;
                if (xy[k] - max[k]).abs() < tolerance {
                    margin[1][k] = 125.;
                }
                if (xy[k] - min[k]).abs() < tolerance {
                    margin[0][k] = 125.;
                }
            }
            let room = (rect.size() - margin[0] - margin[1]).max(vec2(90., 65.));
            self.scale = if extent.length_sq() < 1e-8 {
                default
            } else {
                (room.x / extent.x)
                    .min(room.y / extent.y)
                    .clamp(1e-31, 1e10)
            };
            for (k, c) in self.center.iter_mut().enumerate() {
                *c += ((margin[1][k] - margin[0][k]) * 0.5 / self.scale) as f64;
            }
        }
    }
    fn screen(&self, rect: Rect, p: XY) -> Pos2 {
        rect.center()
            + vec2(
                ((p[0] - self.center[0]) * self.scale as f64).clamp(-1e5, 1e5) as f32,
                ((self.center[1] - p[1]) * self.scale as f64).clamp(-1e5, 1e5) as f32,
            )
    }
    fn world(&self, rect: Rect, p: Pos2) -> XY {
        let v = (p - rect.center()) / self.scale;
        [self.center[0] + v.x as f64, self.center[1] - v.y as f64]
    }
    fn pan(&mut self, delta: Vec2) {
        self.center[0] -= (delta.x / self.scale) as f64;
        self.center[1] += (delta.y / self.scale) as f64;
    }
    fn grid_step(&self) -> f64 {
        let raw = 23.0 / self.scale as f64;
        let base = 10f64.powf(raw.log10().floor());
        [1., 2., 5., 10.]
            .into_iter()
            .map(|x| x * base)
            .find(|s| *s >= raw)
            .unwrap_or(base)
    }
}
fn millimetres(pos: Pos2) -> XY {
    [pos.x as f64 * 1000., pos.y as f64 * 1000.]
}
struct Label {
    text: String,
    key: Option<Key>,
    request: Request,
    color: Color32,
}
struct Aim {
    pin: SliderPin,
    degrees: f64,
    target: Option<Pos2>,
}
impl Direction {
    pub(super) fn invalid(&self) -> bool {
        !self.angle.trim().is_empty() && self.degrees().is_none()
    }
    pub(super) fn degrees(&self) -> Option<f64> {
        if self.angle.trim().is_empty() {
            self.pointed
        } else {
            number(&self.angle).filter(|x| x.abs() <= 36000.)
        }
    }
}
#[derive(Default)]
struct Scene {
    labels: Vec<Label>,
    obstacles: Vec<Obstacle>,
    markers: Vec<(Pos2, f32)>,
    hits: Vec<(Rect, Key)>,
    bodies: Vec<(Pos2, Pos2, String)>,
    slider_hit: Option<usize>,
}
impl Scene {
    fn near(&self, pos: Pos2) -> Option<(String, Pos2)> {
        self.bodies
            .iter()
            .filter_map(|(a, b, s)| {
                let ab = *b - *a;
                let t = ((pos - *a).dot(ab) / ab.length_sq()).clamp(0., 1.);
                let hit = *a + t * ab;
                let dist = pos.distance(hit);
                (dist <= 8.).then_some((s.clone(), hit, dist))
            })
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map(|(s, p, _)| (s, p))
    }
}
impl Editor {
    pub(super) fn selected_joint(&self) -> Option<usize> {
        match self.selected {
            Some(Selected::Joint(i)) if i < self.draft.pairs.len() => Some(i),
            _ => None,
        }
    }
    pub(super) fn preview_axis(&self) -> Option<Draft> {
        let pin = self.direction.pin?.index()?;
        let degrees = self.direction.degrees()?;
        self.draft.slider_at(pin)?;
        let mut preview = self.draft.clone();
        preview.slider(pin, degrees, &self.review);
        Some(preview)
    }
    pub(super) fn set_axis(&mut self, i: usize, degrees: f64) {
        if !self.draft.accepts_slider(i) {
            return;
        }
        let changed = self.axis_angle(i) != Some(degrees);
        self.draft.slider(i, degrees, &self.review);
        if changed {
            self.match_assemblies();
        }
        self.escape();
        if self.draft.pairs[i].loose() {
            self.selected = Some(Selected::Joint(i));
            self.tool = Tool::Link;
            self.tail = Some(i);
        } else {
            self.fit();
        }
    }
    fn apply_axis(&mut self, degrees: f64) {
        match self.direction.pin {
            None => self.direction.angle = decimal(degrees),
            Some(SliderPin::Existing(i)) => self.set_axis(i, degrees),
            Some(SliderPin::New(xy)) => {
                let i = self.draft.add_free_pin(xy);
                self.set_axis(i, degrees);
            }
        }
    }
    fn start_slider(&mut self, pin: SliderPin) {
        let angle = std::mem::take(&mut self.direction.angle);
        self.escape();
        self.selected = pin.index().map(Selected::Joint);
        self.tool = Tool::Slider;
        self.page = Page::Geometry;
        self.direction.pin = Some(pin);
        self.direction.angle = angle;
        self.direction.focus = true;
        if let Some(degrees) = self.direction.degrees() {
            self.apply_axis(degrees);
        }
    }
    pub(super) fn finish(&mut self, i: usize, tool: Tool) {
        if self.draft.pairs[i].kind != PairKind::Revolute {
            return;
        }
        if tool == Tool::Slider && self.draft.accepts_slider(i) {
            self.start_slider(SliderPin::Existing(i));
        } else if tool == Tool::Ground {
            self.draft.fix(i);
            self.escape();
            self.selected = Some(Selected::Joint(i));
            self.tool = Tool::Ground;
            self.page = Page::Geometry;
        }
    }
    pub(super) fn slider_pin(&self, i: usize) -> Option<usize> {
        let pair = self.draft.pairs.get(i)?;
        if pair.kind == PairKind::Prismatic && pair.has(&self.draft.ground) {
            return self.draft.pairs.iter().position(|p| {
                p.kind == PairKind::Revolute
                    && pair
                        .links
                        .iter()
                        .any(|l| *l != self.draft.ground && p.has(l))
            });
        }
        self.draft.accepts_slider(i).then_some(i)
    }
    pub(super) fn choose(&mut self, tool: Tool) {
        if self.tool == tool && tool != Tool::Link {
            self.escape();
            return;
        }
        let selected = self.tail.or_else(|| self.selected_joint());
        let target = match tool {
            Tool::Slider => selected.and_then(|i| self.slider_pin(i)),
            Tool::Ground => selected.filter(|&i| self.draft.pairs[i].loose()),
            _ => None,
        };
        if let Some(i) = target {
            self.finish(i, tool);
            return;
        }
        self.escape();
        self.tool = tool;
        if tool == Tool::Slot {
            self.page = Page::Geometry;
            self.tail = selected.filter(|&i| self.draft.pairs[i].loose());
            self.selected = self.tail.map(Selected::Joint);
        } else if tool == Tool::Angle {
            self.page = Page::Geometry;
            self.selected = None;
        } else if tool == Tool::Drive {
            self.page = Page::Geometry;
        }
        self.direction.focus = tool == Tool::Slider;
    }
    pub(super) fn axis_angle(&self, pin: usize) -> Option<f64> {
        let (j, _) = self.draft.slider_at(pin)?;
        self.review
            .value(&self.draft, &Key::Guide(self.draft.pairs[j].name.clone()))
            .and_then(number)
    }
    fn direction_bar(&mut self, ui: &mut egui::Ui) {
        let pin = self.direction.pin;
        let original = pin
            .and_then(SliderPin::index)
            .and_then(|i| self.axis_angle(i));
        let direction = &mut self.direction;
        let full_cancel = ui.available_width() >= 610.;
        let wide = ui.available_width() >= 500.;
        ui.spacing_mut().item_spacing.x = if wide { 6. } else { 4. };
        if wide {
            let label = match pin {
                Some(SliderPin::Existing(i)) => format!("Ползун {}", self.draft.pairs[i].name),
                Some(SliderPin::New(_)) => "Новый ползун".into(),
                None => "Место ползуна".into(),
            };
            ui.label(RichText::new(label).strong().color(TEAL));
            ui.separator();
        }
        ui.label("Угол от X");
        let field = ui.add(
            egui::TextEdit::singleline(&mut direction.angle)
                .hint_text(direction.pointed.or(original).map_or_else(
                    || if pin.is_some() { "0" } else { "—" }.into(),
                    |a| short(&decimal(a)),
                ))
                .desired_width(if wide { 72. } else { 56. })
                .char_limit(16),
        );
        if direction.focus {
            field.request_focus();
            direction.focus = false;
        }
        let empty = direction.angle.trim().is_empty();
        let angle = if empty {
            pin.map(|_| direction.pointed.or(original).unwrap_or(0.))
        } else {
            direction.degrees()
        };
        ui.colored_label(if empty || angle.is_some() { INK } else { RED }, "°");
        let mut commit = None;
        for (text, value) in [("0°", 0.), ("90°", 90.)] {
            if ui.button(text).clicked() {
                commit = Some(value);
            }
        }
        if ui
            .add_enabled(angle.is_some(), egui::Button::new("Развернуть"))
            .on_hover_text("Повернуть положительное направление на 180°")
            .clicked()
        {
            commit = angle.map(reversed_angle);
        }
        if pin.is_some()
            && (ui
                .add_enabled(
                    angle.is_some(),
                    egui::Button::new(RichText::new("Задать").color(Color32::WHITE)).fill(TEAL),
                )
                .clicked()
                || field.lost_focus() && ui.input(|s| s.key_pressed(egui::Key::Enter)))
        {
            commit = angle;
        }
        if ui
            .button(if full_cancel {
                "Отменить ввод"
            } else {
                "×"
            })
            .on_hover_text("Отменить (Esc)")
            .clicked()
        {
            self.escape();
        } else if let Some(degrees) = commit {
            self.apply_axis(degrees);
        }
    }
    pub(super) fn select_driver(&mut self, link: String) {
        if self.draft.drivers.len() != 1 || self.review.driver_pair(&self.draft, &link).is_none() {
            return;
        }
        if self.draft.drivers[0] != link {
            self.review.change_driver(&mut self.draft, &link);
            self.draft.drivers[0] = link.clone();
            if self.draft.groups.is_empty()
                || self.draft.groups.iter().flatten().any(|id| id == &link)
            {
                self.draft.groups.clear();
                self.draft
                    .values
                    .retain(|k, _| !matches!(k, Key::Branch(..)));
            }
        }
        self.selected = Some(Selected::Link(link));
        self.page = Page::Geometry;
    }
    fn driver_bar(&mut self, ui: &mut egui::Ui) {
        if self.draft.drivers.len() != 1 {
            ui.label("Состав ведущих звеньев меняется на вкладке «Связи».");
            return;
        }
        let choices: Vec<_> = self
            .draft
            .links()
            .into_iter()
            .filter_map(|link| {
                let (base, end) = self.review.driver_pair(&self.draft, &link)?;
                let title = match (base.kind, end.kind) {
                    (PairKind::Revolute, PairKind::Revolute) => match self.draft.bend(&link) {
                        Some(bend) => format!("Угол {}", bend.arm_name(0)),
                        None => format!("Угол {}{}", base.name, end.name),
                    },
                    (PairKind::Revolute, _) => format!("Угол звена {link}"),
                    (_, PairKind::Revolute) => format!("Ход ползуна {}", end.name),
                    _ => format!("Ход звена {link}"),
                };
                Some((link, title))
            })
            .collect();
        if choices.is_empty() {
            ui.label("Сначала проведите звено от опоры или ползуна.");
            return;
        }
        for (link, title) in choices {
            let active = self.draft.drivers[0] == link;
            let text = RichText::new(title).color(if active { Color32::WHITE } else { INK });
            if ui
                .selectable_label(active, text)
                .on_hover_text(format!("Ведущее звено {link}"))
                .clicked()
            {
                self.select_driver(link);
            }
        }
    }
    fn toolbar(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing = vec2(5., 6.);
        ui.spacing_mut().interact_size.y = 24.;
        if self.tool == Tool::Drive {
            ui.horizontal_wrapped(|ui| self.driver_bar(ui));
            return;
        }
        if self.tool == Tool::Angle {
            ui.horizontal_wrapped(|ui| self.angle_bar(ui));
            return;
        }
        if self.tool == Tool::Slot {
            ui.horizontal_wrapped(|ui| self.slot_bar(ui));
            return;
        }
        ui.horizontal(|ui| {
            if self.tool == Tool::Slider {
                self.direction_bar(ui);
                return;
            }
            if ui.button("Вписать").clicked() {
                self.fit();
            }
            ui.checkbox(&mut self.grid, "Сетка");
            if ui.checkbox(&mut self.dimensions, "Размеры").changed() {
                self.fit();
            }
            if !self.draft.pairs.is_empty() && (!self.can_calculate() || self.review.pose.is_none())
            {
                ui.separator();
                if ui
                    .button("Взять с эскиза")
                    .on_hover_text(
                        "Заполнить недостающие размеры по рисунку. Заданные значения сохранятся.",
                    )
                    .clicked()
                {
                    self.review.use_sketch(&mut self.draft);
                    self.fit();
                }
            }
        });
    }
    pub fn instruction(&self) -> &'static str {
        match self.tool {
            Tool::Link if self.tail.is_some() => {
                "Продолжите цепь или замкните её опорой, ползуном или кулисой. Esc — закончить."
            }
            Tool::Link if self.draft.pairs.is_empty() => {
                "Первый щелчок ставит опору O, следующие добавляют звенья."
            }
            Tool::Link => "Начните цепь с шарнира, звена или новой опоры. Esc — выбор.",
            Tool::Select => {
                "Чтобы изменить длины звеньев, зажмите Alt и перетащите кружок шарнира. Для точного ввода щёлкните по размеру."
            }
            Tool::Ground => "Укажите шарнир или поставьте новую опору на поле.",
            Tool::Slot => {
                "Укажите шарнир и опору. Чтобы заменить ползун или звено у опоры, щёлкните по нему. Esc — закончить."
            }
            Tool::Angle => {
                "Выберите два звена с общим шарниром на чертеже или в списке справа. Esc — отменить."
            }
            Tool::Slider if self.direction.pin.is_some() => {
                "Укажите направление оси или введите угол от +X. Enter — задать, Esc — отменить."
            }
            Tool::Slider => "Укажите шарнир или место на поле. Угол можно ввести заранее.",
            Tool::Drive if self.draft.drivers.len() > 1 => {
                "Справа задайте движение каждого ведущего звена."
            }
            Tool::Drive => "Выберите звено на схеме или над ней. Бирюзовым показано ведущее звено.",
            Tool::Point => "Щёлкните на звене, чтобы поставить исследуемую точку.",
            Tool::Force => "Щёлкните на звене, затем задайте величину и направление силы справа.",
        }
    }
    pub(super) fn canvas(&mut self, ui: &mut egui::Ui) {
        self.toolbar(ui);
        let (rect, response) = ui.allocate_exact_size(
            ui.available_size().max(Vec2::splat(1.)),
            Sense::click_and_drag(),
        );
        if rect.width() < 80. || rect.height() < 80. {
            return;
        }
        self.camera
            .init(rect, &self.draft, &self.review, self.dimensions);
        let mouse = response.hover_pos();
        if let Some(pos) = mouse {
            let scroll = ui.input(|s| s.smooth_scroll_delta.y);
            if scroll != 0. {
                let fixed = self.camera.world(rect, pos);
                self.camera.scale = (self.camera.scale * (scroll * 0.003).exp()).clamp(1e-31, 1e10);
                self.camera.pan(pos - self.camera.screen(rect, fixed));
            }
        }
        if response.secondary_clicked() {
            self.escape()
        }
        if !matches!(self.tool, Tool::Angle | Tool::Slot)
            && self.direction.pin.is_none()
            && response.drag_started_by(egui::PointerButton::Primary)
        {
            self.drag = ui
                .input(|s| s.pointer.press_origin())
                .and_then(|pos| self.closest(rect, pos));
            if let Some(i) = self.drag {
                self.selected = Some(Selected::Joint(i));
                self.tail = None;
                self.tool = Tool::Select;
                self.direction = Direction::default();
            }
        }
        if response.dragged() {
            if let Some(index) = self.drag
                && let Some(pos) = response.interact_pointer_pos()
            {
                let world = self.snapped(ui, rect, rect.shrink(12.).clamp(pos));
                if ui.input(|i| i.modifiers.alt) {
                    self.move_joint(index, world);
                } else {
                    let name = self.draft.pairs[index].name.clone();
                    for p in &mut self.draft.pairs {
                        if p.name == name {
                            p.xy = Some(world)
                        }
                    }
                }
            } else {
                self.camera.pan(response.drag_delta());
            }
        }
        if response.drag_stopped() {
            self.drag = None
        }
        let painter = ui.painter_at(rect);
        let aim = self.aim(ui, rect, mouse);
        let scene = self.paint(&painter, rect, mouse, aim.as_ref());
        if self.direction.pin.is_some() {
            let dir = &mut self.direction;
            let pointed = aim
                .as_ref()
                .filter(|_| dir.angle.trim().is_empty())
                .map(|aim| aim.degrees);
            if dir.pointed != pointed {
                dir.pointed = pointed;
                ui.ctx().request_repaint();
            }
            if mouse.is_some() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
            }
            if let Some(aim) = aim
                && response.clicked()
                && aim.target.is_some()
            {
                self.apply_axis(aim.degrees);
            }
            return;
        }
        let mut chosen = None;
        for c in &self.review.choices {
            if self.draft.values.contains_key(&c.key()) {
                continue;
            }
            for (i, xy) in c.points.into_iter().enumerate() {
                let center = self.camera.screen(rect, xy);
                let hover = mouse.is_some_and(|p| p.distance(center) < 17.);
                let n = (i + 1).to_string();
                painter.circle(
                    center,
                    13.,
                    if hover { TEAL } else { Color32::WHITE },
                    Stroke::new(2., TEAL),
                );
                painter.text(
                    center,
                    Align2::CENTER_CENTER,
                    format!("{}{n}", c.name),
                    FontId::proportional(13.),
                    if hover { Color32::WHITE } else { TEAL },
                );
                if hover {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    chosen = Some((c.key(), n));
                }
            }
        }
        if let Some((key, n)) = chosen {
            if response.clicked() {
                self.draft.values.insert(key, n);
                self.fit();
            }
            return;
        }
        let hot = mouse
            .and_then(|p| self.closest(rect, p))
            .or(scene.slider_hit);
        let hit = mouse
            .filter(|_| !matches!(self.tool, Tool::Angle | Tool::Slot))
            .and_then(|p| scene.hits.iter().find(|(r, _)| r.contains(p)).cloned());
        if let Some(pos) = mouse {
            let body = if self.tool == Tool::Drive
                && let Some(i) = scene.slider_hit
                && let Some((_, l)) = self.draft.slider_at(i)
            {
                Some((l, pos))
            } else {
                scene.near(pos)
            };
            let cursor = if self.tool == Tool::Drive
                && body
                    .as_ref()
                    .is_some_and(|(link, _)| self.review.driver_pair(&self.draft, link).is_none())
            {
                response
                    .clone()
                    .on_hover_text("Ведущее звено должно быть связано со стойкой.");
                egui::CursorIcon::NotAllowed
            } else if hit.is_some() {
                egui::CursorIcon::Text
            } else if hot.is_some() || body.is_some() {
                egui::CursorIcon::PointingHand
            } else if self.tool == Tool::Select {
                egui::CursorIcon::Grab
            } else {
                egui::CursorIcon::Crosshair
            };
            ui.ctx().set_cursor_icon(cursor);
            if hit.is_none()
                && matches!(self.tool, Tool::Link | Tool::Slot)
                && let Some(i) = self.tail
                && let Some(p) = self.draft.pairs[i].xy
            {
                let target = hot
                    .and_then(|j| self.draft.pairs[j].xy)
                    .unwrap_or_else(|| self.snapped(ui, rect, pos));
                let a = self.camera.screen(rect, p);
                let b = self.camera.screen(rect, target);
                let slot = self.tool == Tool::Slot && !self.draft.pairs[i].has(&self.draft.ground);
                let stroke = Stroke::new(1.8, TEAL);
                if slot && a.distance(b) > 8. {
                    let glyph = symbols::Symbols {
                        p: &painter,
                        stroke,
                        scale: 1.,
                    };
                    let (at, base) = if self.slot.on_link { (a, b) } else { (b, a) };
                    let u = (at - base).normalized();
                    painter.line_segment([base, at + u * 48.], stroke);
                    glyph.carriage(at, u, false);
                    if hot.is_none() {
                        glyph.support(
                            b,
                            if self.slot.on_link {
                                -u
                            } else {
                                -u.rot90() * u.x.signum()
                            },
                        );
                    }
                    for pt in [a, b] {
                        glyph.pin(pt, 7., Color32::WHITE);
                    }
                } else {
                    painter.line_segment([a, b], stroke);
                    painter.circle_stroke(b, 6., stroke);
                }
                if !slot && a.distance(b) > 55. {
                    painter.text(
                        a.lerp(b, 0.5) + vec2(0., -15.),
                        Align2::CENTER_CENTER,
                        format!("{:.1} мм", distance(p, target)),
                        FontId::proportional(14.),
                        TEAL,
                    );
                }
            }
            if response.clicked() {
                if self.tool == Tool::Select
                    && response.double_clicked()
                    && let Some(i) = scene.slider_hit
                {
                    self.finish(i, Tool::Slider);
                } else if let Some((bounds, key)) = hit {
                    self.escape();
                    self.focus_field(key.clone());
                    self.inline = Some((key, bounds));
                } else {
                    self.inline = None;
                    let world = self.snapped(ui, rect, pos);
                    self.click(rect, hot, body, world);
                }
            }
        }
        self.edit_label(ui);
    }
    fn aim(&self, ui: &egui::Ui, rect: Rect, mouse: Option<Pos2>) -> Option<Aim> {
        let direction = &self.direction;
        let pin = direction.pin?;
        let pivot = pin.position(&self.draft)?;
        let start = self.camera.screen(rect, pivot);
        let target = mouse.and_then(|m| {
            let t = self
                .closest(rect, m)
                .and_then(|j| self.draft.pairs[j].xy)
                .unwrap_or_else(|| self.snapped(ui, rect, m));
            (start.distance(self.camera.screen(rect, t)) > 4.).then_some(t)
        });
        let degrees = if direction.angle.trim().is_empty() {
            match target {
                Some(point) => (point[1] - pivot[1])
                    .atan2(point[0] - pivot[0])
                    .to_degrees(),
                None if matches!(pin, SliderPin::New(_)) => 0.,
                None => return None,
            }
        } else {
            direction.degrees()?
        };
        Some(Aim {
            pin,
            degrees,
            target: target.map(|pt| self.camera.screen(rect, pt)),
        })
    }
    fn snapped(&self, ui: &egui::Ui, rect: Rect, pos: Pos2) -> XY {
        let step = if ui.input(|i| i.modifiers.shift) {
            self.camera.grid_step()
        } else {
            0.1
        };
        self.camera
            .world(rect, pos)
            .map(|p| (p / step).round() * step)
    }
    fn closest(&self, rect: Rect, pos: Pos2) -> Option<usize> {
        self.draft
            .pairs
            .iter()
            .enumerate()
            .filter(|(_, p)| {
                p.kind == PairKind::Revolute
                    && self.review.pending_choice(&self.draft, &p.name).is_none()
            })
            .filter_map(|(i, p)| Some((i, self.camera.screen(rect, p.xy?).distance(pos))))
            .filter(|(_, dist)| *dist <= 14.)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }
    fn click(&mut self, rect: Rect, hot: Option<usize>, body: Option<(String, Pos2)>, mut xy: XY) {
        if let Some(i) = hot
            && matches!(self.tool, Tool::Ground | Tool::Slider)
        {
            self.finish(i, self.tool);
            return;
        }
        if self.draft.pairs.is_empty()
            && matches!(self.tool, Tool::Ground | Tool::Link | Tool::Slot)
        {
            self.camera.center[0] -= xy[0];
            self.camera.center[1] -= xy[1];
            xy = [0., 0.];
        }
        match self.tool {
            Tool::Select => {
                self.selected = hot
                    .map(Selected::Joint)
                    .or_else(|| body.map(|(l, _)| Selected::Link(l)))
            }
            Tool::Drive => {
                if let Some((link, _)) = body {
                    self.select_driver(link);
                }
            }
            Tool::Angle => {
                if let Some((link, _)) = body {
                    self.pick_angle_arm(&link);
                }
            }
            Tool::Slot => self.slot_click(hot, body.as_ref().map(|(l, _)| l.as_str()), xy),
            Tool::Point | Tool::Force => {
                let Some((l, hit)) = body else { return };
                let force = self.tool == Tool::Force;
                let kind = if force {
                    PairKind::ForcePoint
                } else {
                    PairKind::Point
                };
                let name = self.draft.extra_name(kind, &l);
                self.measure_extra(&l, &name, self.camera.world(rect, hit));
                self.draft.forces |= force;
                self.draft.extras.push(Extra {
                    name: name.clone(),
                    owner: l.clone(),
                    kind,
                });
                self.page = Page::Loads;
                self.selected = Some(Selected::Parameter(if force {
                    Key::Force(name)
                } else {
                    Key::Radius(l, name)
                }));
                self.focus = true;
            }
            Tool::Slider if body.is_none() => self.start_slider(SliderPin::New(xy)),
            Tool::Slider => {}
            Tool::Ground | Tool::Link => {
                let i = if let Some(from) = self.tail {
                    if hot == Some(from) {
                        self.escape();
                        return;
                    }
                    let xy = hot.and_then(|j| self.draft.pairs[j].xy).unwrap_or(xy);
                    let end = self.draft.extend(from, hot, xy);
                    if hot.is_some() && !self.draft.pairs[end].loose() {
                        self.escape()
                    }
                    end
                } else if let Some(i) = hot {
                    i
                } else if self.tool == Tool::Link
                    && let Some((l, hit)) = body
                {
                    let p = self.camera.world(rect, hit);
                    self.add_on_link(&l, p)
                } else {
                    self.draft.add_anchor(xy)
                };
                self.selected = Some(Selected::Joint(i));
                if self.tool != Tool::Select {
                    self.tool = Tool::Link;
                    self.tail = Some(i);
                }
                self.page = Page::Geometry;
            }
        }
    }
    fn edit_label(&mut self, ui: &mut egui::Ui) {
        let Some((k, rect)) = self.inline.clone() else {
            return;
        };
        let mut text = self.draft.values.get(&k).cloned().unwrap_or_default();
        let id = ui.id().with(("size", &k));
        let input = egui::TextEdit::singleline(&mut text)
            .id(id)
            .horizontal_align(egui::Align::Center)
            .font(FontId::proportional(16.));
        let resp = ui.put(
            Rect::from_center_size(rect.center(), vec2(rect.width().max(88.), 26.)),
            input,
        );
        if resp.changed() {
            self.draft.edit_value(&k, &text);
        }
        if self.focus {
            resp.request_focus();
            self.focus = false;
            if let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), id) {
                use egui::text::{CCursor, CCursorRange};
                state.cursor.set_char_range(Some(CCursorRange::two(
                    CCursor::new(0),
                    CCursor::new(text.chars().count()),
                )));
                egui::TextEdit::store_state(ui.ctx(), id, state);
            }
        } else if resp.lost_focus() {
            self.inline = None;
            self.fit();
        }
    }
}

impl Editor {
    fn add_on_link(&mut self, l: &str, pos: XY) -> usize {
        let name = self.draft.fresh_name();
        let i = self.draft.pairs.len();
        self.draft.pairs.push(Joint::new(&name, l, "", Some(pos)));
        i
    }
    fn measure_extra(&mut self, l: &str, name: &str, xy: XY) {
        let Some(m) = &self.review.pose else { return };
        let Some(link) = m.links.iter().find(|p| p.name.display() == l) else {
            return;
        };
        let Some(pair) = link
            .pairs
            .into_iter()
            .flatten()
            .map(|p| &m.pairs[p.0])
            .find(|p| p.kind == PairKind::Revolute)
        else {
            return;
        };
        let base = pair.state.display_xy().map(|x| x * 1000.);
        let angle = link
            .geometry
            .angle
            .load_extended()
            .to_display_f64()
            .to_degrees();
        let relative = (bearing(base, xy) - angle + 180.).rem_euclid(360.) - 180.;
        self.draft.values.insert(
            Key::Radius(l.into(), name.into()),
            decimal(distance(base, xy)),
        );
        self.draft
            .values
            .insert(Key::Angle(l.into(), name.into()), decimal(relative));
    }
    fn move_joint(&mut self, i: usize, xy: XY) {
        let name = self.draft.pairs[i].name.clone();
        let previous = self.draft.pairs[i].xy;
        let mut incident = BTreeSet::new();
        for p in &mut self.draft.pairs {
            if p.name == name {
                p.xy = Some(xy);
                incident.extend(p.links.iter().filter(|l| !l.is_empty()).cloned());
            }
        }
        let d = &mut self.draft;
        if incident.remove(&d.ground) {
            d.set_ground_point(i, xy);
        }
        let mut attachments = Vec::new();
        for l in incident {
            let other = d.pairs.iter().position(|q| q.has(&l) && q.name != name);
            let Some(j) = other else { continue };
            let q = &d.pairs[j];
            if let Some(bend) = d.bend(&l).cloned() {
                let (Some(base), Some(old)) = (q.xy, previous) else {
                    continue;
                };
                let scale = distance(base, xy) / distance(base, old);
                if !scale.is_finite() || scale <= 0. {
                    continue;
                }
                for k in [bend.length(0), bend.length(1)] {
                    if let Some(length) = self.review.value(d, &k).and_then(number) {
                        d.values.insert(k, decimal(length * scale));
                    }
                }
                let k = bend.heading(0);
                if let Some(angle) = self.review.value(d, &k).and_then(number) {
                    let delta = bearing(base, xy) - bearing(base, old);
                    d.values
                        .insert(k, decimal((angle + delta).rem_euclid(360.)));
                }
            } else if d.values.contains_key(&Key::Radius(l.clone(), name.clone())) {
                attachments.push(l);
            } else if q.kind == PairKind::Prismatic && q.has(&d.ground) {
                let t = d.value(&Key::Guide(q.name.clone())).to_radians();
                let normal = [-t.sin(), t.cos()];
                let h = normal[0] * xy[0] + normal[1] * xy[1] + d.value(&Key::Offset(l.clone()));
                let new = normal.map(|v| v * h);
                d.set_ground_point(j, new);
            } else if q.kind == PairKind::Revolute
                && let Some(base) = q.xy
            {
                d.values
                    .insert(Key::Length(l.clone()), decimal(distance(xy, base)));
                if d.drivers.contains(&l) {
                    let angle = if q.has(&d.ground) {
                        bearing(base, xy)
                    } else {
                        bearing(xy, base)
                    };
                    d.values.insert(Key::Start(l, true), decimal(angle));
                }
            }
        }
        for l in attachments {
            self.measure_extra(&l, &name, xy)
        }
        self.match_assemblies();
    }
    fn match_assemblies(&mut self) {
        if let Some(m) = &self.review.pose {
            for g in m.groups.iter().filter(|g| g.kind == GroupKind::Dyad) {
                if let Some(b) = g.link_b
                    && let Some(positive) = self.review.sketch_branch(&self.draft, m, g)
                {
                    self.draft.values.insert(
                        Key::Branch(
                            m.links[g.link_a.0].name.display(),
                            m.links[b.0].name.display(),
                        ),
                        if positive { "+" } else { "-" }.into(),
                    );
                }
            }
        }
    }
}
