use super::symbols::{self, Symbols};
use super::*;
use egui::{Align2, FontId, Painter, Pos2, Sense, Stroke, Vec2, vec2};

struct Icon<'a> {
    p: &'a Painter,
    center: Pos2,
    scale: f32,
    paper: Color32,
    active: bool,
}

impl Icon<'_> {
    fn draw(&self, tool: Tool, angle: f64, driver: &crate::analysis::Motion) {
        let k = self.scale;
        let pt = |x, y| self.center + vec2(x, y) * k;
        let ink = if self.active { Color32::WHITE } else { INK };
        let accent = if self.active { Color32::WHITE } else { TEAL };
        let line = Stroke::new(2.2 * k, ink);
        let motion = Stroke::new(2.4 * k, accent);
        let p = self.p;
        let glyph = Symbols {
            p,
            stroke: line,
            scale: k,
        };
        let link = |a, b| {
            p.line_segment([a, b], line);
            for end in [a, b] {
                glyph.pin(end, 5., self.paper);
            }
        };
        match tool {
            Tool::Select => {
                let outline = vec![
                    pt(-11., -17.),
                    pt(15., 3.),
                    pt(4., 4.),
                    pt(11., 16.),
                    pt(5., 19.),
                    pt(-2., 6.),
                    pt(-10., 14.),
                ];
                p.add(egui::Shape::closed_line(outline, line));
                for (a, b) in [
                    ((-16., -12.), (-20., -8.)),
                    ((-17., -17.), (-23., -17.)),
                    ((-6., -19.), (0., -21.)),
                ] {
                    p.line_segment([pt(a.0, a.1), pt(b.0, b.1)], motion);
                }
            }
            Tool::Link => link(pt(-19., 11.), pt(19., -11.)),
            Tool::Angle => {
                let at = pt(-19., 12.);
                let ends = [pt(21., 12.), pt(3., -17.)];
                p.line(vec![ends[0], at, ends[1]], line);
                let sweep = (ends[1] - at).angle();
                p.line(
                    (0..=12)
                        .map(|i| at + Vec2::angled(sweep * i as f32 / 12.) * 19. * k)
                        .collect(),
                    motion,
                );
                for end in ends {
                    glyph.pin(end, 4., self.paper);
                }
                p.circle_filled(at, 3.3 * k, accent);
            }
            Tool::Ground => {
                let at = pt(0., -11.);
                let support = Symbols {
                    scale: 1.18 * k,
                    ..glyph
                };
                support.support(at, Vec2::Y);
                support.pin(at, 5.5, self.paper);
            }
            Tool::Slider => {
                let u = symbols::axis(angle);
                let k = k * (1. - 0.30 * u.y.abs());
                let center = self.center - u * 3. * k + u.rot90() * 3. * k;
                let slider = Symbols {
                    scale: 0.46 * k,
                    stroke: Stroke::new(1.9 * k, ink),
                    p,
                };
                slider.carriage(center, u, true);
                slider.pin(center, 8.2, self.paper);
                symbols::arrow(p, center + u * 17. * k, center + u * 34. * k, motion);
            }
            Tool::Slot => {
                let center = pt(5., -1.);
                let u = (center - pt(-23., -15.)).normalized();
                let sleeve = Symbols {
                    scale: 0.53 * k,
                    stroke: Stroke::new(1.8 * k, ink),
                    p,
                };
                Symbols {
                    scale: 0.82 * k,
                    ..sleeve
                }
                .support(center, Vec2::Y);
                p.line_segment([pt(-23., -15.), center + u * 25. * k], motion);
                sleeve.carriage(center, u, false);
                glyph.pin(pt(-23., -15.), 4., self.paper);
                glyph.pin(center, 4., self.paper);
            }
            Tool::Drive if !driver.rotational => {
                let center = pt(0., 4.);
                let slider = Symbols {
                    scale: 0.46 * k,
                    stroke: Stroke::new(1.9 * k, ink),
                    p,
                };
                slider.carriage(center, Vec2::X, true);
                slider.pin(center, 8.2, self.paper);
                let dx = if driver.reversed() == Some(true) {
                    -19.
                } else {
                    19.
                };
                symbols::arrow(p, pt(-dx, -12.), pt(dx, -12.), motion);
            }
            Tool::Drive => {
                let sign = if driver.reversed() == Some(true) {
                    -1.
                } else {
                    1.
                };
                let o = pt(-2. * sign, 3.);
                Symbols {
                    scale: 0.54 * k,
                    stroke: Stroke::new(1.7 * k, ink),
                    p,
                }
                .support(o, Vec2::Y);
                link(o, pt(18. * sign, -13.));
                let sign = f64::from(sign);
                symbols::turn_arrow(p, o, 20. * k, 90. - 20. * sign, 135. * sign, motion);
            }
            Tool::Point => {
                let (a, b) = (pt(-20., 12.), pt(20., -9.));
                link(a, b);
                let at = a.lerp(b, 0.42);
                p.circle_filled(at, 4.2 * k, accent);
                p.text(
                    at - vec2(1., 6.) * k,
                    Align2::CENTER_BOTTOM,
                    "S",
                    FontId::proportional(17. * k),
                    accent,
                );
            }
            Tool::Force => {
                let start = pt(-6., 12.);
                p.line_segment([pt(-21., 12.), pt(21., 12.)], line);
                p.circle_filled(start, 3.6 * k, ink);
                symbols::arrow(p, start, pt(15., -16.), Stroke::new(2.7 * k, accent));
                p.text(
                    pt(-8., -10.),
                    Align2::CENTER_CENTER,
                    "F",
                    FontId::proportional(17. * k),
                    accent,
                );
            }
        }
    }
}

impl Editor {
    pub fn ribbon(&mut self, ui: &mut egui::Ui) {
        let tools = [
            (Tool::Select, "Выбор", "Выбирать и перемещать шарниры"),
            (
                Tool::Link,
                "Звено",
                "Начать цепь или провести звено между шарнирами",
            ),
            (Tool::Ground, "Опора", "Закрепить конец звена на стойке"),
            (
                Tool::Slider,
                "Ползун",
                "Поставить ползун на поле или на конце звена. Двойной щелчок по каретке меняет направление оси.",
            ),
            (
                Tool::Slot,
                "Кулиса",
                "Провести кулису от шарнира до опоры или заменить ползун либо звено у опоры",
            ),
            (
                Tool::Angle,
                "Угол",
                "Выбрать два звена с общим шарниром и задать угол между ними",
            ),
            (
                Tool::Drive,
                "Ведущее звено",
                "Выберите, что задавать при расчёте — угол звена или ход ползуна.",
            ),
            (Tool::Point, "Точка", "Поставить исследуемую точку на звене"),
            (Tool::Force, "Сила", "Поставить точку приложения силы"),
        ];
        let gap = ui.spacing().item_spacing.x;
        let compact = ui.available_width() < 800.;
        let drive_width = if compact { 108. } else { 126. };
        let count = tools.len() as f32;
        let width = ((ui.available_width() - 174. - drive_width - gap * count) / (count - 1.))
            .clamp(54., 104.);
        let h = if compact { 72. } else { 82. };
        let driver = self
            .draft
            .drivers
            .first()
            .and_then(|l| self.driver_motion(l))
            .unwrap_or_else(|| crate::analysis::Motion::new(true));
        for (tool, text, tip) in tools {
            let w = if tool == Tool::Drive {
                drive_width
            } else {
                width
            };
            let (r, response) = ui.allocate_exact_size(vec2(w, h), Sense::click());
            if response.clicked() {
                let before = self.draft.clone();
                self.choose(tool);
                self.record(before, None);
            }
            let active = self.tool == tool;
            response.widget_info(|| {
                egui::WidgetInfo::selected(egui::WidgetType::Button, true, active, text)
            });
            let painter = ui.painter();
            if matches!(tool, Tool::Link | Tool::Angle | Tool::Point) {
                let top = r.left_top() + vec2(-gap * 0.5, 9.);
                painter.line_segment(
                    [top, top + vec2(0., h - 18.)],
                    Stroke::new(1., Color32::from_rgb(203, 213, 218)),
                );
            }
            let hover = response.hovered() || response.has_focus();
            let paper = if active {
                TEAL
            } else if hover {
                PALE
            } else {
                ui.visuals().panel_fill
            };
            if active || hover {
                painter.rect_filled(r.shrink(1.), 3., paper);
            }
            let mut angle = 0.;
            if tool == Tool::Slider && active {
                let typed = self.direction.degrees();
                angle = typed
                    .or_else(|| {
                        self.direction
                            .pin
                            .and_then(SliderPin::index)
                            .and_then(|i| self.axis_angle(i))
                    })
                    .unwrap_or(0.);
            }
            Icon {
                p: painter,
                center: r.center_top() + vec2(0., h * 0.36),
                scale: if compact { 0.86 } else { 1. },
                paper,
                active,
            }
            .draw(tool, angle, &driver);
            painter.text(
                r.center_bottom() - vec2(0., 8.),
                Align2::CENTER_BOTTOM,
                text,
                FontId::proportional(if compact { 13. } else { 15. }),
                if active { Color32::WHITE } else { INK },
            );
            response
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(tip);
        }
    }
}

pub(super) fn preset(ui: &mut egui::Ui, slider: bool) -> bool {
    let (r, response) =
        ui.allocate_exact_size(vec2(ui.available_width() - 3., 78.), Sense::click());
    let hover = response.hovered() || response.has_focus();
    let p = ui.painter();
    let paper = if hover { PALE } else { ui.visuals().panel_fill };
    if hover {
        p.rect_filled(r, 3., paper);
    }
    p.line_segment(
        [r.left_bottom(), r.right_bottom()],
        Stroke::new(1., Color32::from_rgb(210, 221, 225)),
    );
    let line = Stroke::new(1.7, INK);
    let drawing = Symbols {
        p,
        stroke: line,
        scale: 0.43,
    };
    let o = r.left_center() + vec2(14., 15.);
    let a = o + vec2(22., -38.);
    let b = o + if slider {
        vec2(70., -17.)
    } else {
        vec2(74., -30.)
    };
    p.line_segment([o, a], Stroke::new(2., TEAL));
    p.line_segment([a, b], line);
    drawing.support(o, Vec2::Y);
    if slider {
        Symbols {
            scale: 0.34,
            stroke: Stroke::new(1.35, INK),
            p,
        }
        .carriage(b, Vec2::X, true);
    } else {
        let c = o + vec2(81., 0.);
        drawing.support(c, Vec2::Y);
        p.line_segment([b, c], line);
        drawing.pin(c, 7.5, paper);
    }
    for v in [o, a, b] {
        drawing.pin(v, 7.5, paper);
    }
    let (title, subtitle) = if slider {
        ("Кривошип и ползун", "Вариант 75В · геометрия")
    } else {
        ("Четырёхзвенник", "Четыре шарнира")
    };
    let label = r.left_center() + vec2(119., -10.);
    p.text(
        label,
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(16.),
        if hover { TEAL } else { INK },
    );
    p.text(
        label + vec2(0., 22.),
        Align2::LEFT_CENTER,
        subtitle,
        FontId::proportional(13.),
        MUTED,
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, title));
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}
