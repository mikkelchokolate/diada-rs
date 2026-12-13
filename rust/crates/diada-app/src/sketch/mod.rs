mod angle_tool;
mod compile;
mod joint_angle;
mod model;
mod parameters;
mod project;
mod resolve;
mod slot;
mod structure;

#[cfg(test)]
mod tests;

mod canvas;
mod panel;
mod ribbon;
mod symbols;

use crate::analysis::InputFields;
use compile::Review;
use diada_io::LoadedDialogue;
use eframe::egui::{self, Color32, RichText};
use model::*;
pub(crate) use panel::motion_fields;

const INK: Color32 = Color32::from_rgb(35, 52, 66);
const TEAL: Color32 = Color32::from_rgb(0, 112, 121);
const PALE: Color32 = Color32::from_rgb(219, 242, 241);
const MUTED: Color32 = Color32::from_rgb(80, 100, 115);
const WARN: Color32 = Color32::from_rgb(158, 72, 16);
const RED: Color32 = Color32::from_rgb(176, 52, 43);

fn option(ui: &mut egui::Ui, value: &mut bool, target: bool, name: &str) {
    let active = *value == target;
    let label = RichText::new(name).color(if active { Color32::WHITE } else { INK });
    if ui.selectable_label(active, label).clicked() {
        *value = target;
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Geometry,
    Pairs,
    Loads,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
enum Tool {
    Select,
    Link,
    Angle,
    Ground,
    Slider,
    Slot,
    Drive,
    Point,
    Force,
}
#[derive(Clone, Copy)]
enum SliderPin {
    Existing(usize),
    New(XY),
}
impl SliderPin {
    fn index(self) -> Option<usize> {
        match self {
            Self::Existing(i) => Some(i),
            Self::New(_) => None,
        }
    }
    fn position(self, d: &Draft) -> Option<XY> {
        match self {
            Self::Existing(i) => d.pairs.get(i)?.xy,
            Self::New(xy) => Some(xy),
        }
    }
}
#[derive(Default)]
struct Direction {
    pin: Option<SliderPin>,
    angle: String,
    pointed: Option<f64>,
    focus: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
enum Selected {
    Joint(usize),
    Link(String),
    Parameter(Key),
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Intent {
    Apply,
    Calculate,
    Cancel,
}

pub struct Sheet(Draft, Option<std::path::PathBuf>);

pub struct Editor {
    pub path: Option<std::path::PathBuf>,
    title: String,
    draft: Draft,
    initial: Draft,
    editing_existing: bool,
    saved: Option<Draft>,
    review: Review,
    undo: Vec<Draft>,
    redo: Vec<Draft>,
    coalesce: Option<egui::Id>,
    tool: Tool,
    direction: Direction,
    slot: slot::SlotTool,
    angle: angle_tool::AngleTool,
    tail: Option<usize>,
    selected: Option<Selected>,
    inline: Option<(Key, egui::Rect)>,
    focus: bool,
    paste_error: Option<String>,
    page: Page,
    camera: canvas::Camera,
    drag: Option<usize>,
    grid: bool,
    dimensions: bool,
}
impl Editor {
    pub fn resume_dimensions(
        source: &diada_io::DialogueController,
        m: &diada_core::Mechanism,
    ) -> Self {
        let mut d = Draft::from_answers(m, source.bindings(), source.current_journal());
        if d.forces {
            for l in d.links() {
                if !d.drivers.contains(&l) {
                    d.values.entry(Key::Moment(l)).or_default();
                }
            }
        }
        let mut editor = Self::from_draft(m.title.clone(), d, false);
        if let Some(q) = source.question() {
            editor.select(&q.path, m);
        }
        editor
    }
    pub fn recover_groups(journal: &diada_io::Journal, title: &str) -> Option<Self> {
        let doc = structure::recover_groups(journal, title)?;
        let mut editor = Self::new(Some((&doc, &InputFields::for_model(&doc.mechanism))));
        editor.editing_existing = false;
        editor.page = Page::Pairs;
        Some(editor)
    }
    pub fn new(source: Option<(&LoadedDialogue, &[InputFields])>) -> Self {
        let (title, draft) = source.map_or_else(
            || ("UNTITLED".to_owned(), Draft::default()),
            |(doc, fields)| (doc.mechanism.title.clone(), Draft::import(doc, fields)),
        );
        Self::from_draft(title, draft, source.is_some())
    }
    fn from_draft(title: String, mut draft: Draft, editing_existing: bool) -> Self {
        let tool = if draft.pairs.is_empty() {
            Tool::Link
        } else {
            Tool::Select
        };
        let review = Review::check(&mut draft, &title);
        Self {
            path: None,
            title,
            initial: draft.clone(),
            editing_existing,
            saved: None,
            draft,
            review,
            undo: Vec::new(),
            redo: Vec::new(),
            coalesce: None,
            tool,
            direction: Direction::default(),
            slot: Default::default(),
            angle: Default::default(),
            tail: None,
            selected: None,
            inline: None,
            focus: false,
            paste_error: None,
            page: Page::Geometry,
            camera: Default::default(),
            drag: None,
            grid: true,
            dimensions: true,
        }
    }
    pub fn changed(&self) -> bool {
        &self.draft != self.saved.as_ref().unwrap_or(&self.initial)
    }
    pub fn dirty(&self, was_dirty: bool) -> bool {
        self.changed() || was_dirty && self.saved.is_none()
    }
    pub fn modified(&self) -> bool {
        self.draft != self.initial
    }
    pub fn has_data(&self) -> bool {
        !self.draft.pairs.is_empty() || self.changed()
    }
    pub fn mark_saved(&mut self) {
        self.saved = Some(self.draft.clone());
    }
    pub fn remember(&self) -> Sheet {
        Sheet(self.draft.clone(), self.path.clone())
    }
    pub fn restore(&mut self, sheet: &Sheet) {
        self.draft = sheet.0.clone();
        self.path = sheet.1.clone();
        self.refresh();
        self.initial = self.draft.clone();
        self.saved = None;
    }
    pub fn restore_inputs(&mut self, sheet: &Sheet, fields: &[InputFields]) {
        self.restore(sheet);
        for field in fields {
            if let Some(saved) =
                self.review.inputs.iter().find(|f| {
                    f.name == field.name && f.motion.rotational == field.motion.rotational
                })
            {
                if saved.start != field.start {
                    if let Some(bend) = self.draft.bend(&field.name)
                        && let (Some(old), Some(new), Some(heading)) = (
                            number(&saved.start),
                            number(&field.start),
                            self.review
                                .value(&self.draft, &bend.heading(0))
                                .and_then(number),
                        )
                    {
                        self.draft.values.insert(
                            bend.heading(0),
                            decimal((heading + new - old).rem_euclid(360.)),
                        );
                        self.draft.set_motion(field);
                    } else {
                        self.draft.set_input(field);
                    }
                } else if saved.motion != field.motion {
                    self.draft.set_motion(field);
                }
            }
        }
        if self.draft != self.initial {
            self.refresh();
            self.initial = self.draft.clone();
        }
    }
    fn driver_motion(&self, link: &str) -> Option<crate::analysis::Motion> {
        let (base, _) = self.review.driver_pair(&self.draft, link)?;
        Some(
            self.draft
                .motion_for(link, base.kind == diada_core::PairKind::Revolute),
        )
    }
    pub fn positions(&self) -> usize {
        self.draft.positions
    }
    pub fn restore_positions(&mut self, positions: usize) {
        self.draft.positions = positions;
        self.initial.positions = positions;
    }
    pub fn select(&mut self, path: &diada_io::FieldPath, m: &diada_core::Mechanism) {
        if let Some(k) = Key::from_path(path, m) {
            self.focus_field(k);
        } else {
            self.page = Page::Pairs;
        }
    }
    fn focus_field(&mut self, k: Key) {
        self.page = if k.load(&self.draft) || matches!(k, Key::Radius(..) | Key::Angle(..)) {
            Page::Loads
        } else {
            Page::Geometry
        };
        self.selected = Some(Selected::Parameter(k));
        self.inline = None;
        self.focus = true;
    }
    pub fn capture(&mut self, view: &str) {
        match view {
            "sketch-slider" => self.preview_example(true),
            "sketch-slot" | "sketch-slot-ground" | "sketch-slot-moving" => {
                self.choose(Tool::Slot);
                if view != "sketch-slot" {
                    self.slot.on_link = view == "sketch-slot-moving";
                    self.slot_click(None, Some("3"), [0.; 2]);
                    self.refresh();
                }
            }
            "sketch-guide" => {
                self.preview_example(true);
                self.choose(Tool::Slider);
            }
            "sketch-aim" => {
                self.preview_example(true);
                self.selected = Some(Selected::Joint(2));
                self.choose(Tool::Slider);
                self.direction.angle = "30".into();
            }
            "sketch-inclined" | "sketch-vertical" | "sketch-horizontal" => {
                self.preview_example(true);
                let angle = match view {
                    "sketch-vertical" => -90.,
                    "sketch-horizontal" => 0.,
                    _ => 30.,
                };
                self.set_axis(2, angle);
                self.refresh();
                self.selected = Some(Selected::Joint(2));
            }
            "sketch-four" => self.preview_example(false),
            "sketch-drive-cw" | "sketch-drive-slide" => {
                self.preview_example(true);
                self.choose(Tool::Drive);
                if view == "sketch-drive-slide" {
                    self.select_driver("3".into());
                } else {
                    let mut motion = self.draft.motion_for("1", true);
                    motion.rate = "10".into();
                    motion.set_reversed(true);
                    self.draft.motion.insert("1".into(), motion);
                    self.draft.positions = 3;
                }
                self.refresh();
            }
            "sketch-choice" => {
                self.preview_example(true);
                self.draft.clear_dimensions();
                self.draft.values.insert(Key::X("A".into()), "60".into());
                self.draft
                    .values
                    .insert(Key::Length("1".into()), "100".into());
                self.refresh();
            }
            "sketch-unknown" | "sketch-xy" => {
                self.preview_example(true);
                self.draft.clear_dimensions();
                self.draft.values.insert(Key::X("A".into()), "60".into());
                self.draft.values.insert(Key::Y("A".into()), "80".into());
                if view == "sketch-xy" {
                    self.draft.values.insert(Key::X("B".into()), "260".into());
                    self.draft.values.insert(Key::Y("B".into()), "60".into());
                }
                self.refresh();
            }
            "sketch-link" | "sketch-ground" | "sketch-drive" | "sketch-point" | "sketch-force" => {
                self.escape();
                if self.draft.pairs.is_empty() {
                    self.preview_example(true)
                }
                self.tool = match view {
                    "sketch-link" => Tool::Link,
                    "sketch-ground" => Tool::Ground,
                    "sketch-drive" => Tool::Drive,
                    "sketch-point" => Tool::Point,
                    _ => Tool::Force,
                };
            }
            "sketch-pairs" => self.page = Page::Pairs,
            "sketch-loads" => self.page = Page::Loads,
            "sketch-angle" | "sketch-joined" | "sketch-initial-angle" => {
                self.choose(Tool::Angle);
                for link in self.draft.links() {
                    if self.draft.rod(&link).is_some() {
                        self.pick_angle_arm(&link);
                        if self.angle.pair.is_some() {
                            break;
                        }
                    }
                }
                if view != "sketch-angle" {
                    if view == "sketch-initial-angle" {
                        self.angle.initial_only = true;
                        self.angle.degrees = "150".into();
                    }
                    self.apply_angle();
                    self.refresh();
                }
            }
            _ => {}
        }
    }
    pub fn valid(&self) -> bool {
        self.direction.pin.is_none() && self.angle.pair.is_none() && self.review.ready.is_some()
    }
    pub fn can_calculate(&self) -> bool {
        self.valid() && self.review.missing.is_empty() && self.review.warning.is_none()
    }
    pub fn committed(&self) -> Option<(LoadedDialogue, Vec<InputFields>)> {
        if self.direction.pin.is_some() || self.angle.pair.is_some() {
            return None;
        }
        Some((self.review.ready.clone()?, self.review.inputs.clone()))
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    pub fn undo(&mut self, redo: bool) {
        let (from, to) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        if let Some(old) = from.pop() {
            to.push(std::mem::replace(&mut self.draft, old));
            self.escape();
            self.coalesce = None;
            self.selected = None;
            self.refresh();
            self.fit();
            if self.draft.pairs.is_empty() {
                self.tool = Tool::Link
            }
        }
    }
    fn refresh(&mut self) {
        self.paste_error = None;
        self.review = Review::check(&mut self.draft, &self.title);
        if self.tail.is_some_and(|i| i >= self.draft.pairs.len()) {
            self.tail = None
        }
        if let Some(SliderPin::Existing(i)) = self.direction.pin
            && !self.draft.accepts_slider(i)
        {
            self.direction = Direction::default()
        }
        if matches!(self.selected,Some(Selected::Joint(i)) if i>=self.draft.pairs.len()) {
            self.selected = None
        }
    }
    fn record(&mut self, before: Draft, token: Option<egui::Id>) {
        if self.draft == before {
            if token.is_none() {
                self.coalesce = None
            }
            return;
        }
        if token.is_none() || self.coalesce != token {
            if self.undo.len() >= 120 {
                self.undo.remove(0);
            }
            self.undo.push(before);
        }
        self.redo.clear();
        self.coalesce = token;
        self.refresh();
    }
    fn escape(&mut self) {
        self.tool = Tool::Select;
        self.tail = None;
        self.direction = Direction::default();
        self.slot = Default::default();
        self.angle = Default::default();
        self.inline = None;
        self.drag = None;
        self.focus = false;
    }
    pub fn fit(&mut self) {
        self.camera = Default::default();
    }
    pub fn preview_example(&mut self, slider: bool) {
        self.draft = Draft::template(slider);
        self.page = Page::Geometry;
        self.selected = None;
        self.escape();
        self.fit();
        self.refresh();
    }
    pub fn status(&self) -> String {
        if self.tool == Tool::Slot {
            return self.slot_status();
        }
        if self.tool == Tool::Angle {
            return self.angle.status(&self.draft);
        }
        if self.tool == Tool::Slider {
            if self.direction.invalid() {
                return "Введите угол от −36 000° до 36 000°.".into();
            }
            if let Some(pin) = self.direction.pin {
                if pin.position(&self.draft).is_none() {
                    return "Координаты шарнира неизвестны. Введите угол.".into();
                }
                return "Угол от +X отсчитывается против часовой стрелки.".into();
            }
        }
        if let Some(e) = &self.paste_error {
            return e.clone();
        }
        if let Some((_, e)) = self.review.errors.first() {
            e.clone()
        } else if let Some(c) = self
            .review
            .choices
            .iter()
            .find(|c| !self.draft.values.contains_key(&c.key()))
        {
            format!("Выберите положение {} на чертеже.", c.name)
        } else if !self.review.missing.is_empty() {
            let names = self
                .review
                .missing
                .iter()
                .take(2)
                .map(|k| k.label(&self.draft))
                .collect::<Vec<_>>()
                .join(", ");
            let n = self.review.missing.len();
            if n > 2 {
                format!("Нужны {names} и ещё {}.", n - 2)
            } else {
                format!("Уточните {names}.")
            }
        } else if let Some(e) = &self.review.warning {
            e.clone()
        } else {
            format!(
                "Звеньев со стойкой {}   ·   Пар {}   ·   W = {}",
                self.draft.links().len() + 1,
                self.draft.pairs.len(),
                self.draft.drivers.len()
            )
        }
    }
    fn remove_row(&mut self, i: usize) {
        if i >= self.draft.pairs.len() {
            return;
        }
        self.draft.remove_pair(i);
        self.selected = None;
        self.escape();
    }
    pub fn ui(&mut self, ui: &mut egui::Ui) -> Option<Intent> {
        let before = self.draft.clone();
        let ctx = ui.ctx().clone();
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.escape();
        } else if !ctx.egui_wants_keyboard_input()
            && ctx.input(|i| i.key_pressed(egui::Key::Delete))
        {
            match self.selected.take() {
                Some(Selected::Joint(i)) => self.remove_row(i),
                Some(Selected::Link(l)) => {
                    self.draft.detach_link(&l);
                    self.escape();
                }
                other => self.selected = other,
            }
        }
        let intent = egui::Panel::right("mechanism_sheet")
            .default_size(386.)
            .min_size(328.)
            .max_size((ctx.content_rect().width() - 380.).max(328.))
            .resizable(true)
            .show(ui, |ui| {
                ui.take_available_width();
                self.panel(ui)
            })
            .inner;
        let edited_in_panel = before != self.draft;
        egui::CentralPanel::default().show(ui, |ui| self.canvas(ui));
        let token = if self.drag.is_some() {
            Some(egui::Id::new("move_joint"))
        } else {
            ctx.memory(|m| m.focused())
        };
        if before != self.draft {
            ctx.request_repaint()
        }
        self.record(before, token);
        if edited_in_panel {
            self.fit()
        }
        intent.filter(|a| match a {
            Intent::Cancel => true,
            Intent::Apply => self.valid(),
            Intent::Calculate => self.can_calculate(),
        })
    }
}
