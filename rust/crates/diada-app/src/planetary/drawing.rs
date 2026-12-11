use super::model::{Layout, Solution, Stage};
use eframe::egui::{self, Color32, Painter, Pos2, Stroke, Vec2, pos2, vec2};
use std::f32::consts::{PI, TAU};

const PAPER: Color32 = Color32::from_rgb(19, 42, 48);
const LINE: Color32 = Color32::from_rgb(131, 173, 174);
const SUN: Color32 = Color32::from_rgb(249, 183, 81);
const PINION: Color32 = Color32::from_rgb(126, 207, 194);
const RING: Color32 = Color32::from_rgb(149, 177, 186);

fn polar(angle: f32, radius: f32) -> Vec2 {
    Vec2::angled(angle) * radius
}

// Each tooth is a strip between the toothed edge and a circular rim or hub.
fn gear(
    p: &Painter,
    center: Pos2,
    teeth: i32,
    unit: f32,
    angle: f32,
    internal: bool,
    color: Color32,
) {
    let pitch = teeth as f32 * unit;
    let sign = if internal { -1.0 } else { 1.0 };
    let rim = if internal {
        pitch + 4.5 * unit
    } else {
        pitch * 0.30
    };
    let mut mesh = egui::Mesh::default();
    let mut outline = Vec::with_capacity(teeth as usize * 4 + 1);
    for tooth in 0..teeth {
        for (fraction, height) in [(-0.40, -2.35), (-0.19, 2.0), (0.19, 2.0), (0.40, -2.35)] {
            let a = angle + (tooth as f32 + fraction) * TAU / teeth as f32;
            let edge = center + polar(a, pitch + sign * height * unit);
            outline.push(edge);
            mesh.colored_vertex(edge, color);
            mesh.colored_vertex(center + polar(a, rim), color);
        }
    }
    let count = mesh.vertices.len() as u32;
    for i in (0..count).step_by(2) {
        let next = (i + 2) % count;
        mesh.add_triangle(i, i + 1, next);
        mesh.add_triangle(next, i + 1, next + 1);
    }
    p.add(egui::Shape::mesh(mesh));
    p.add(egui::Shape::closed_line(outline, Stroke::new(0.7, color)));
    p.circle_stroke(center, rim, Stroke::new(1.0, color));
    if !internal {
        p.circle_filled(center, rim * 0.52, PAPER);
        p.circle_stroke(center, rim * 0.52, Stroke::new(1.2, color));
        if pitch > 13.0 {
            for i in 0..3 {
                let hole = center + polar(angle + i as f32 * TAU / 3.0, pitch * 0.60);
                p.circle_filled(hole, pitch * 0.14, PAPER);
            }
        }
    }
}

pub(super) fn show(
    ui: &mut egui::Ui,
    stage: &Stage,
    solution: Option<&Solution>,
    second: bool,
    phase: f64,
    height: f32,
) {
    let (rect, _) =
        ui.allocate_exact_size(vec2(ui.available_width(), height), egui::Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 5.0, PAPER);
    let center = rect.center();
    let axis_color = Color32::from_rgb(62, 89, 93);
    for (a, b) in [
        (
            pos2(rect.left() + 12.0, center.y),
            pos2(rect.right() - 12.0, center.y),
        ),
        (
            pos2(center.x, rect.top() + 12.0),
            pos2(center.x, rect.bottom() - 12.0),
        ),
    ] {
        p.add(egui::Shape::dashed_line(
            &[a, b],
            Stroke::new(1.0, axis_color),
            5.0,
            5.0,
        ));
    }
    let Some(s) = solution else {
        p.text(
            center,
            egui::Align2::CENTER_CENTER,
            "Проверьте параметры зацеплений",
            egui::FontId::proportional(16.0),
            Color32::WHITE,
        );
        return;
    };
    let t = stage.teeth;
    let simple = stage.layout == Layout::Simple;
    let planet = if second {
        stage.second_planet()
    } else {
        t.planet
    };
    let central = if second { t.last } else { t.first };
    let internal = if second {
        stage.layout.last_internal()
    } else {
        stage.layout.first_internal()
    };
    let span = (2.0 * s.center_mm / stage.module_mm) as f32;
    let extent = (span + t.planet.max(stage.second_planet()) as f32 + 3.0)
        .max(t.first.max(t.last) as f32 + 5.0);
    let unit = (rect.width().min(rect.height()) * 0.5 - 16.0) / extent;
    let carrier_angle = (phase * s.carrier) as f32;
    let central_angle = if second {
        0.0
    } else {
        (phase * s.first) as f32
    };
    let orbit = unit * span;
    p.circle_stroke(center, orbit, Stroke::new(0.8, axis_color));
    if simple {
        gear(
            &p,
            center,
            t.last,
            unit,
            (planet % 2) as f32 * PI / t.last as f32,
            true,
            RING,
        );
    }
    gear(
        &p,
        center,
        central,
        unit,
        central_angle,
        internal,
        if second { RING } else { SUN },
    );
    for i in 0..stage.planets {
        let angle = carrier_angle + TAU * i as f32 / stage.planets as f32;
        let pin = center + polar(angle, orbit);
        let relative = central as f32 * (angle - central_angle);
        let tooth_angle = if internal {
            angle - (PI + relative) / planet as f32
        } else {
            angle + PI + (relative - PI) / planet as f32
        };
        gear(&p, pin, planet, unit, tooth_angle, false, PINION);
        p.line_segment(
            [center, pin],
            Stroke::new(2.0, Color32::from_rgb(74, 114, 117)),
        );
        p.circle_filled(pin, 3.0, PAPER);
        p.circle_stroke(pin, 3.0, Stroke::new(1.4, LINE));
    }
    p.circle_filled(center, 4.0, PAPER);
    p.circle_stroke(center, 4.0, Stroke::new(1.3, LINE));
}
