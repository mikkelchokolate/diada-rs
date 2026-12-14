mod condition;
mod controls;
mod diagrams;
mod entrance;
mod formulas;
mod geometry;
mod motion;
mod profiles;
mod relation;
mod setup;
mod sheet;
mod sheet4;
mod sizes;
mod synthesis;

#[cfg(test)]
mod tests;

use condition::Condition;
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
    Setup,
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
    input: Condition,
    previous: Option<Condition>,
    computed: Option<(Spec, Result<Solution, &'static str>)>,
    view: View,
    edit_return: bool,
    construction: bool,
    domain: relation::Domain,
    full_turn: bool,
    reverse: bool,
    playing: bool,
    real_time: bool,
    degrees: f64,
    notice: String,
    sheet_view: sheet4::Viewport,
}

impl Default for Cam {
    fn default() -> Self {
        Self {
            opened_at: None,
            origin: egui::Pos2::ZERO,
            input: Condition::default(),
            previous: None,
            computed: None,
            view: View::Setup,
            edit_return: false,
            construction: true,
            domain: relation::Domain::Common,
            full_turn: false,
            reverse: false,
            playing: false,
            real_time: false,
            degrees: 0.,
            notice: String::new(),
            sheet_view: sheet4::Viewport::default(),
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

    fn replace_input(&mut self, input: Condition, view: View) {
        let old = std::mem::replace(&mut self.input, input);
        if old != Condition::default() {
            self.previous = Some(old);
        }
        self.computed = None;
        self.view = view;
        self.edit_return = false;
        self.construction = true;
        self.domain = relation::Domain::Common;
        self.full_turn = false;
        self.degrees = 0.;
        self.reverse = false;
        self.playing = false;
        self.sheet_view = sheet4::Viewport::default();
        self.notice.clear();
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
        let small_example = view.ends_with("-47v");
        let blank = view == "cam-condition";
        let view = view.trim_end_matches("-47v").trim_end_matches("-75v");
        if entrance || blank {
            self.view = View::Setup;
            return;
        }
        self.input = if small_example {
            Condition::example_47v()
        } else {
            Condition::example_75v()
        };
        if view.contains("linear") {
            self.input.set_rocker(false);
            self.input.offset = "10".into();
        }
        self.domain = match view {
            "cam-region-i" | "cam-region-i-linear" => relation::Domain::Counterclockwise,
            "cam-region-ii" | "cam-region-ii-linear" => relation::Domain::Clockwise,
            _ => relation::Domain::Common,
        };
        self.view = match view.trim_end_matches("-linear") {
            "cam-condition" => View::Setup,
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
        let parsed = self.input.spec();
        if self.view == View::Setup || parsed.is_err() {
            self.playing = false;
            self.setup(ui, parsed.err());
            return;
        }
        let spec = parsed.unwrap();
        if self.computed.as_ref().is_none_or(|(s, _)| *s != spec) {
            self.computed = Some((spec, calculate(spec)));
            self.notice.clear();
        }
        egui::Panel::bottom("cam_timeline").show(ui, |ui| self.timeline(ui, spec));
        let result = &self.computed.as_ref().unwrap().1;
        let before = self.degrees;
        egui::CentralPanel::default()
            .frame(egui::Frame::new().inner_margin(10).fill(Color32::WHITE))
            .show(ui, |ui| {
                ui.visuals_mut().widgets.noninteractive.fg_stroke.color = INK;
                if let Err(message) = result {
                    ui.colored_label(RED, *message);
                    if spec.cycle.validate().is_ok() {
                        diagrams::kinematics(ui, spec.cycle, &mut self.degrees, self.full_turn);
                    }
                    return;
                }
                let sol = result.as_ref().unwrap();
                if let Some(message) = sol.warning(spec) {
                    ui.colored_label(RED, message);
                }
                if !self.notice.is_empty() {
                    ui.label(&self.notice);
                }
                let q = self.degrees.to_radians();
                match self.view {
                    View::Setup => unreachable!(),
                    View::Diagrams => {
                        diagrams::overview(
                            ui,
                            spec,
                            sol,
                            &mut self.degrees,
                            &mut self.full_turn,
                            self.reverse,
                        );
                    }
                    View::Region => relation::view(ui, spec, sol, q, &mut self.domain),
                    View::Profiles => {
                        profiles::view(ui, spec, sol, q, &mut self.construction, self.reverse)
                    }
                    View::Pressure => diagrams::pressure(
                        ui,
                        spec,
                        sol,
                        &mut self.degrees,
                        &mut self.full_turn,
                        self.reverse,
                    ),
                    View::Formulas => formulas::show(ui, spec, sol, q),
                    View::Table => {
                        formulas::table(ui, spec, sol, &mut self.degrees, &mut self.notice)
                    }
                    View::Sheet => {
                        sheet4::show(ui, spec, sol, &mut self.sheet_view, &mut self.notice)
                    }
                }
            });
        if self.degrees != before {
            self.playing = false;
            ctx.request_repaint();
        }
    }
}
