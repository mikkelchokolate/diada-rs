mod controls;
mod diagrams;
mod entrance;
mod formulas;
mod geometry;
mod motion;
mod profiles;
mod relation;
mod sheet;
mod sheet4;
mod sizes;
mod synthesis;

#[cfg(test)]
mod tests;

use eframe::egui::{self, Align2, Color32, RichText, Stroke, Ui, pos2, vec2};
use geometry::{Follower, Point, pt, unit};
use motion::{Cycle, Law, Motion, Shape};
use sizes::Roller;
use synthesis::{Solution, Spec, calculate};

const INK: Color32 = Color32::from_rgb(32, 51, 67);
const MUTED: Color32 = Color32::from_rgb(76, 99, 119);
const TEAL: Color32 = Color32::from_rgb(0, 112, 119);
const RED: Color32 = Color32::from_rgb(180, 51, 38);
const BLUE: Color32 = Color32::from_rgb(30, 104, 181);
const GREEN: Color32 = Color32::from_rgb(0, 128, 79);
const PURPLE: Color32 = Color32::from_rgb(119, 66, 156);
const LIGHT: Color32 = Color32::from_rgb(194, 208, 218);
const HIGHLIGHT: Color32 = Color32::from_rgb(194, 82, 17);

fn fmt(x: f64, places: usize) -> String {
    let s = format!("{x:.places$}");
    let s = if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.')
    } else {
        &s
    };
    if s == "-0" {
        "0".to_owned()
    } else {
        s.replace('.', ",")
    }
}

fn num(x: f64) -> String {
    fmt(x, 2)
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
enum View {
    #[default]
    Diagrams,
    Region,
    Profiles,
    Pressure,
    Formulas,
    Table,
    Sheet,
}

pub struct Cam {
    opened_at: Option<f64>,
    origin: egui::Pos2,
    spec: Spec,
    computed: Option<(Spec, Result<Solution, &'static str>)>,
    view: View,
    equal_phases: bool,
    same_law: bool,
    construction: bool,
    domain: relation::Domain,
    full_turn: bool,
    reverse: bool,
    playing: bool,
    real_time: bool,
    degrees: f64,
    notice: String,
    zoom: f32,
}

impl Default for Cam {
    fn default() -> Self {
        Self {
            opened_at: None,
            origin: egui::Pos2::ZERO,
            spec: Spec::default(),
            computed: None,
            view: View::Diagrams,
            equal_phases: true,
            same_law: true,
            construction: true,
            domain: relation::Domain::Common,
            full_turn: false,
            reverse: false,
            playing: false,
            real_time: false,
            degrees: 0.,
            notice: String::new(),
            zoom: 1.,
        }
    }
}

impl Cam {
    pub fn is_open(&self) -> bool {
        self.opened_at.is_some()
    }
    pub fn close(&mut self) {
        self.opened_at = None;
        self.playing = false;
    }

    pub fn select_capture(&mut self, view: &str, frame: usize, ctx: &egui::Context) {
        let entrance = view == "cam-open";
        self.opened_at =
            Some(ctx.input(|i| i.time) - if entrance { frame as f64 / 60. } else { 10. });
        self.origin = ctx.content_rect().right_top() + vec2(-91., 94.);
        self.degrees = if entrance {
            0.
        } else {
            (frame as f64 / 4.).min(360.)
        };
        if view.contains("linear") {
            self.spec.follower = Follower::Translating { offset: Some(10.) };
        }
        self.domain = match view {
            "cam-region-i" | "cam-region-i-linear" => relation::Domain::Counterclockwise,
            "cam-region-ii" | "cam-region-ii-linear" => relation::Domain::Clockwise,
            _ => relation::Domain::Common,
        };
        self.view = match view.trim_end_matches("-linear") {
            "cam-region" | "cam-region-i" | "cam-region-ii" => View::Region,
            "cam-profiles" | "cam-motion" => View::Profiles,
            "cam-pressure" => View::Pressure,
            "cam-formulas" => View::Formulas,
            "cam-table" => View::Table,
            "cam-sheet" => View::Sheet,
            _ => View::Diagrams,
        };
        self.construction = !view.starts_with("cam-motion");
    }

    pub fn show(&mut self, ui: &mut Ui) -> bool {
        if !self.is_open() {
            return false;
        }
        let ctx = ui.ctx().clone();
        if !ctx.egui_wants_keyboard_input() && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.close();
            ctx.request_repaint();
            return true;
        }
        if self.intro_time(&ctx).is_some() {
            if ctx.input(|i| i.pointer.any_pressed()) {
                self.opened_at = Some(ctx.input(|i| i.time) - 10.);
                ctx.request_repaint();
                return true;
            }
            return false;
        }
        self.page(ui);
        true
    }

    fn page(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        ui.visuals_mut().selection.stroke.color = Color32::WHITE;
        ui.visuals_mut().selection.bg_fill = TEAL;
        egui::Panel::top("cam_tabs").show(ui, |ui| self.tabs(ui));
        egui::Panel::left("cam_inputs")
            .exact_size(if ctx.content_rect().width() < 1040. {
                270.
            } else {
                282.
            })
            .resizable(false)
            .show(ui, |ui| {
                ui.take_available_width();
                egui::ScrollArea::vertical()
                    .id_salt("cam_inputs_scroll")
                    .show(ui, |ui| self.inputs(ui));
            });
        if self.computed.as_ref().is_none_or(|(s, _)| *s != self.spec) {
            self.computed = Some((self.spec, calculate(self.spec)));
            self.notice.clear();
        }
        egui::Panel::bottom("cam_timeline").show(ui, |ui| self.timeline(ui));
        let result = &self.computed.as_ref().unwrap().1;
        let before = self.degrees;
        egui::CentralPanel::default()
            .frame(egui::Frame::new().inner_margin(10).fill(Color32::WHITE))
            .show(ui, |ui| {
                ui.visuals_mut().widgets.noninteractive.fg_stroke.color = INK;
                if let Err(message) = result {
                    ui.colored_label(RED, *message);
                    if self.spec.cycle.validate().is_ok() {
                        diagrams::kinematics(
                            ui,
                            self.spec.cycle,
                            &mut self.degrees,
                            self.full_turn,
                        );
                    }
                    return;
                }
                let sol = result.as_ref().unwrap();
                if let Some(message) = sol.warning(self.spec) {
                    ui.colored_label(RED, message);
                }
                if !self.notice.is_empty() {
                    ui.label(&self.notice);
                }
                let q = self.degrees.to_radians();
                match self.view {
                    View::Diagrams => {
                        diagrams::overview(
                            ui,
                            self.spec,
                            sol,
                            &mut self.degrees,
                            &mut self.full_turn,
                            self.reverse,
                        );
                    }
                    View::Region => relation::view(ui, self.spec, sol, q, &mut self.domain),
                    View::Profiles => {
                        profiles::view(ui, self.spec, sol, q, &mut self.construction, self.reverse)
                    }
                    View::Pressure => diagrams::pressure(
                        ui,
                        self.spec,
                        sol,
                        &mut self.degrees,
                        &mut self.full_turn,
                        self.reverse,
                    ),
                    View::Formulas => formulas::show(ui, self.spec, sol, q),
                    View::Table => {
                        formulas::table(ui, self.spec, sol, &mut self.degrees, &mut self.notice)
                    }
                    View::Sheet => {
                        sheet4::show(ui, self.spec, sol, &mut self.zoom, &mut self.notice)
                    }
                }
            });
        if self.degrees != before {
            self.playing = false;
            ctx.request_repaint();
        }
    }
}
