use super::*;
use egui::{FontId, Painter, Pos2, Rect, Sense, StrokeKind, Vec2};

fn choice(
    ui: &mut Ui,
    size: Vec2,
    selected: bool,
    label: &str,
    draw: impl FnOnce(&Painter, Rect, Color32),
) -> bool {
    let (r, response) = ui.allocate_exact_size(size, Sense::click());
    let hover = response.hovered();
    let p = ui.painter_at(r);
    let border = if selected || hover { TEAL } else { LIGHT };
    let fill = if selected {
        Color32::from_rgb(227, 245, 244)
    } else if hover {
        Color32::from_rgb(244, 250, 250)
    } else {
        Color32::WHITE
    };
    p.rect(
        r,
        2.,
        fill,
        Stroke::new(if selected { 2. } else { 1. }, border),
        StrokeKind::Inside,
    );
    let ink = if selected { TEAL } else { INK };
    draw(
        &p,
        Rect::from_min_max(r.min + vec2(9., 7.), r.max - vec2(9., 26.)),
        ink,
    );
    let font = (r.width() / label.chars().count() as f32 * 1.62).clamp(11., 15.);
    p.text(
        r.center_bottom() - vec2(0., 14.),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(font),
        ink,
    );
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

fn follower(p: &Painter, r: Rect, color: Color32, rocker: bool) {
    let k = (r.height() / 120.).min(r.width() / 210.);
    let at = |x, y| r.center() + vec2(x, y) * k;
    let thin = Stroke::new(1.25, MUTED);
    let pen = Stroke::new(2., color);
    let bearing = |o: Pos2| {
        let foot = o + vec2(0., 12.) * k;
        for sign in [-1., 1.] {
            p.line_segment([o, foot + vec2(sign * 8., 0.) * k], thin);
        }
        p.line_segment([foot - vec2(13., 0.) * k, foot + vec2(13., 0.) * k], thin);
        for i in -2..=2 {
            let pt = foot + vec2(i as f32 * 5., 0.) * k;
            p.line_segment([pt, pt + vec2(-4., 4.) * k], thin);
        }
        p.circle(o, 4.5 * k, Color32::WHITE, pen);
    };
    let x = if rocker { 43. } else { 0. };
    let b = at(x, -21.);
    let o = at(x + 6., 25.);
    p.circle_stroke(at(x, 15.), 26. * k, pen);
    bearing(o);
    if rocker {
        let pivot = at(-77., 25.);
        p.line_segment([pivot, b], pen);
        bearing(pivot);
        let normal = (pivot - b).normalized().rot90();
        let delta = normal * 19. * k;
        let a = pivot + delta;
        let z = b + delta;
        p.line_segment([a, z], thin);
        for point in [a, z] {
            p.line_segment([point, point - delta * 0.68], thin);
        }
        p.text(
            a.lerp(z, 0.5) + normal * 10.,
            Align2::CENTER_CENTER,
            "lт",
            FontId::proportional(14.),
            INK,
        );
    } else {
        p.line_segment([at(x, -56.), b], pen);
        for side in [-1., 1.] {
            p.line_segment([at(x + side * 6., -54.), at(x + side * 6., -36.)], thin);
            for j in 0..4 {
                let t = at(x + side * 6., -36. - j as f32 * 6.);
                p.line_segment([t, t + vec2(side * 6., -4.) * k], thin);
            }
        }
        p.arrow(at(41., -15.), vec2(0., -37.) * k, pen);
        p.text(
            at(54., -34.),
            Align2::CENTER_CENTER,
            "h",
            FontId::proportional(14.),
            INK,
        );
    }
    p.circle(b, 10. * k, Color32::WHITE, pen);
    p.circle_filled(b, 2.6 * k, color);
}

fn graph(p: &Painter, rect: Rect, ink: Color32, law: Law, returning: bool) {
    let r = rect.shrink2(vec2((rect.width() * 0.1).min(26.), 4.));
    let uniform = law.shape == Shape::Uniform;
    let y = if uniform { r.bottom() } else { r.center().y };
    let axis = Stroke::new(1., MUTED);
    p.line_segment([r.left_bottom(), r.left_top()], axis);
    p.line_segment([pos2(r.left(), y), pos2(r.right(), y)], axis);
    let (a, b) = law.spans();
    let mut points = (0..=96).map(|i| i as f64 / 96.).collect::<Vec<_>>();
    for v in [a, 1. - b] {
        points.extend([v - 1e-8, v]);
    }
    points.sort_by(f64::total_cmp);
    let curve: Vec<_> = points
        .into_iter()
        .map(|u| {
            let m = law.normalized(u);
            (
                if returning { 1. - u } else { u },
                if uniform { m.s } else { m.a },
            )
        })
        .collect();
    let max = curve.iter().map(|(_, v)| v.abs()).fold(0., f64::max);
    let h = if uniform {
        r.height()
    } else {
        r.height() * 0.48
    };
    p.line(
        curve
            .into_iter()
            .map(|(x, v)| pos2(r.left() + x as f32 * r.width(), y - h * (v / max) as f32))
            .collect(),
        Stroke::new(1.85, ink),
    );
}

impl Cam {
    fn schemes(&mut self, ui: &mut Ui, height: f32) {
        let w = (ui.available_width() - ui.spacing().item_spacing.x) * 0.5;
        ui.horizontal(|ui| {
            for (rocker, name) in [
                (false, "I   Поступательный толкатель"),
                (true, "II   Качающийся толкатель"),
            ] {
                if choice(
                    ui,
                    vec2(w, height),
                    self.input.rocker == rocker,
                    name,
                    |p, r, c| follower(p, r, c, rocker),
                ) {
                    self.input.set_rocker(rocker);
                }
            }
        });
    }

    fn laws(&mut self, ui: &mut Ui, height: f32) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Закон движения")
                    .strong()
                    .size(17.)
                    .color(INK),
            );
            if self.input.down.is_some() {
                ui.selectable_value(&mut self.edit_return, false, "Удаление");
                ui.selectable_value(&mut self.edit_return, true, "Сближение");
            }
        });
        let returning = self.edit_return && self.input.down.is_some();
        let law = if returning {
            self.input.down.as_mut().unwrap()
        } else {
            &mut self.input.up
        };
        let columns = 4;
        let gap = ui.spacing().item_spacing.x;
        let w = (ui.available_width() - (columns - 1) as f32 * gap) / columns as f32;
        for row in Shape::ALL.chunks(columns) {
            ui.horizontal(|ui| {
                for &shape in row {
                    let chosen = law.shape == Some(shape);
                    let demo = Law {
                        shape,
                        ratio: 1.6,
                        ..Law::default()
                    };
                    let selected = if chosen {
                        law.law()
                            .ok()
                            .filter(|l| l.validate().is_ok())
                            .unwrap_or(demo)
                    } else {
                        demo
                    };
                    let label = if shape == Shape::Uniform {
                        "Равномерный"
                    } else {
                        shape.name()
                    };
                    if choice(ui, vec2(w, height), chosen, label, |p, r, c| {
                        graph(p, r, c, selected, returning)
                    }) {
                        law.shape = Some(shape);
                    }
                }
            });
        }
    }

    pub(super) fn setup(&mut self, ui: &mut Ui, error: Option<&str>) {
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(Color32::WHITE).inner_margin(16))
            .show(ui, |ui| {
                let h = ui.available_height();
                let compact = h < 570.;
                ui.spacing_mut().item_spacing = Vec2::splat(if compact { 7. } else { 12. });
                ui.label(
                    RichText::new("Своё условие")
                        .color(INK)
                        .size(if compact { 21. } else { 25. })
                        .strong(),
                );
                self.schemes(ui, (h * 0.285).clamp(98., 234.));
                self.laws(ui, (h * 0.185).clamp(78., 155.));
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(
                            error.is_none(),
                            egui::Button::new(
                                RichText::new("Рассчитать").size(16.).color(Color32::WHITE),
                            )
                            .fill(TEAL)
                            .min_size(vec2(132., 33.)),
                        )
                        .clicked()
                    {
                        self.view = View::Diagrams;
                        ui.ctx().request_repaint();
                    }
                    if let Some(reason) = error {
                        ui.colored_label(
                            if self.view == View::Setup { MUTED } else { RED },
                            reason,
                        );
                    } else if let Ok(spec) = self.input.spec() {
                        let c = spec.cycle;
                        ui.colored_label(
                            TEAL,
                            format!(
                                "hB = {} мм     φр = {}°     ω₁ = {} рад/с",
                                num(c.lift),
                                num(c.work().to_degrees()),
                                num(c.omega())
                            ),
                        );
                    }
                });
                if !self.notice.is_empty() {
                    ui.label(&self.notice);
                }
            });
    }
}
