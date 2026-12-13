use super::*;
use egui::{Align2, FontId, Painter, Pos2, Sense, Stroke, StrokeKind, Vec2, vec2};

const STEEL: Color32 = Color32::from_rgb(62, 88, 111);
const EDGE: Color32 = Color32::from_rgb(156, 181, 199);
const CYAN: Color32 = Color32::from_rgb(100, 193, 201);
const AMBER: Color32 = Color32::from_rgb(246, 164, 50);
const GOLD: Color32 = Color32::from_rgb(255, 215, 100);
const WHITE: Color32 = Color32::WHITE;

struct Icon<'a> {
    p: &'a Painter,
    c: Pos2,
    k: f32,
    active: bool,
}
impl Icon<'_> {
    fn at(&self, x: f32, y: f32) -> Pos2 {
        self.c + vec2(x, y) * self.k
    }
    fn outline(&self) -> Color32 {
        if self.active {
            Color32::from_rgb(4, 58, 76)
        } else {
            INK
        }
    }
    fn accent(&self) -> Color32 {
        if self.active { GOLD } else { AMBER }
    }
    fn blue(&self) -> Color32 {
        if self.active { WHITE } else { CYAN }
    }
    fn stroke(&self, a: Pos2, b: Pos2, w: f32, col: Color32) {
        self.p.line_segment([a, b], Stroke::new(w * self.k, col));
    }
    fn poly(&self, pts: Vec<Pos2>, color: Color32) {
        self.p.add(egui::Shape::convex_polygon(
            pts,
            color,
            Stroke::new(1.25 * self.k, self.outline()),
        ));
    }
    fn pin(&self, at: Pos2, r: f32) {
        self.p.circle(
            at,
            r * self.k,
            self.accent(),
            Stroke::new(1.35 * self.k, self.outline()),
        );
        self.p.circle(
            at,
            r * self.k * 0.49,
            WHITE,
            Stroke::new(self.k, self.outline()),
        );
    }
    fn rod(&self, a: Pos2, b: Pos2, w: f32, color: Color32) {
        let v = (b - a).normalized().rot90() * self.k;
        let z = vec2(1.5, 2.4) * self.k;
        for (off, th, c) in [
            (z, w + 2., self.outline()),
            (z, w, STEEL),
            (Vec2::ZERO, w + 2.6, self.outline()),
            (Vec2::ZERO, w, color),
        ] {
            self.stroke(a + off, b + off, th, c);
            for pt in [a, b] {
                self.p.circle_filled(pt + off, th * self.k * 0.5, c);
            }
        }
        self.stroke(a - v * w * 0.29, b - v * w * 0.29, 1.25, WHITE);
    }
    fn foot(&self, at: Pos2, k: f32) {
        let s = k * self.k;
        let a = at + vec2(-13., 14.) * s;
        let b = at + vec2(13., 14.) * s;
        let h = vec2(4., -3.) * s;
        self.poly(vec![at, at + h, b + h, b], STEEL);
        self.poly(vec![at, a, b], self.blue());
        self.rod(a - vec2(4., 0.) * s, b + vec2(4., 0.) * s, 3. * k, EDGE);
        self.pin(at, 5. * k);
    }
    fn carriage(&self, at: Pos2, dir: Vec2, k: f32, f: f32) {
        let u = dir * self.k * k;
        let n = u.rot90();
        let shadow = vec2(3., 3.) * self.k * k;
        for t in [-1., 1.] {
            let c = at + n * 11. * t;
            self.rod(c - u * 20., c + u * 20., 3. * k, EDGE);
        }
        let c = at + u * (-5. + 10. * f);
        let corners = [
            c - u * 9. - n * 9.,
            c + u * 9. - n * 9.,
            c + u * 9. + n * 9.,
            c - u * 9. + n * 9.,
        ];
        self.poly(corners.iter().map(|p| *p + shadow).collect(), STEEL);
        self.poly(corners.to_vec(), self.blue());
        self.stroke(c - u * 7. - n * 6., c + u * 7. - n * 6., 1., WHITE);
        self.pin(c, 5.6 * k);
    }
    fn arrow(&self, a: Pos2, b: Pos2, w: f32, col: Color32) {
        let v = (b - a).normalized() * self.k * w;
        self.stroke(a, b - v * 2., w, col);
        let n = v.rot90() * 1.75;
        self.p.add(egui::Shape::convex_polygon(
            vec![b, b - v * 3.1 + n, b - v * 3.1 - n],
            col,
            Stroke::NONE,
        ));
    }
    fn draw(&self, tool: Tool, f: f32) {
        let pt = |x, y| self.at(x, y);
        let signal = if self.active {
            GOLD
        } else {
            Color32::from_rgb(0, 115, 128)
        };
        match tool {
            Tool::Select => {
                let at = pt(-11. + f * 4., -12. + f * 2.);
                self.p
                    .circle_stroke(at, 7. * self.k, Stroke::new(2. * self.k, self.accent()));
                let xy = |x, y| at + vec2(x, y) * self.k;
                let tip = xy(2., 2.);
                let a = xy(6., 29.);
                let b = xy(13., 20.);
                let c = xy(28., 18.);
                self.poly(vec![tip, a, b, c], self.blue());
                self.poly(
                    vec![xy(10., 17.), xy(15., 14.), xy(26., 29.), xy(20., 33.)],
                    self.outline(),
                );
                self.stroke(xy(13., 16.), xy(22., 29.), 3., self.blue());
            }
            Tool::Link => {
                let (a, b) = (pt(-16., 9. + f * 3.), pt(15., -9. - f * 3.));
                self.rod(a, b, 13., self.blue());
                self.stroke(a.lerp(b, 0.28), a.lerp(b, 0.72), 2.6, STEEL);
                self.pin(a, 6.6);
                self.pin(b, 6.6);
            }
            Tool::Ground => {
                let a = pt(-1., -7. - f * 2.);
                self.foot(a, 1.25);
                for i in -2..=2 {
                    let b = a + vec2(8. * i as f32, 21.) * self.k;
                    self.stroke(
                        b,
                        b + vec2(-3.5, 3.8) * self.k,
                        1.3,
                        if self.active { WHITE } else { STEEL },
                    );
                }
            }
            Tool::Slider(axis) => {
                let dir = match axis {
                    Axis::Horizontal => Vec2::X,
                    Axis::Vertical => -Vec2::Y,
                    Axis::Inclined => vec2(0.82, -0.57).normalized(),
                };
                let c = self.c - dir.rot90() * self.k * 2.;
                self.carriage(c, dir, if axis == Axis::Inclined { 0.83 } else { 0.94 }, f);
                let u = dir * self.k;
                let a = c + u.rot90() * 17.;
                for dir in [-1., 1.] {
                    self.arrow(a, a + u * 17. * dir, 1.85, signal);
                }
            }
            Tool::Drive => {
                let a = pt(-5., 7.);
                let b = pt(9. + f * 4., -10. + f * 4.);
                self.rod(a, b, 8., self.blue());
                self.pin(a, 6.);
                self.pin(b, 4.5);
                let arc = |i: f32| {
                    let ang = 2.88 + 1.93 * i / 18.;
                    a + vec2(ang.cos(), ang.sin()) * self.k * 20.
                };
                self.p.add(egui::Shape::line(
                    (0..17).map(|i| arc(i as f32)).collect(),
                    Stroke::new(2.6 * self.k, signal),
                ));
                self.arrow(arc(14.), arc(19.), 2.5, signal);
            }
            Tool::Point => {
                let a = pt(-17., 10.);
                let b = pt(16., -9.);
                self.rod(a, b, 6., EDGE);
                let c = a.lerp(b, 0.44 + f * 0.15);
                for u in [Vec2::X, Vec2::Y] {
                    self.stroke(c - u * self.k * 15., c + u * self.k * 15., 1.7, signal);
                }
                self.p
                    .circle_stroke(c, 10. * self.k, Stroke::new(1.6 * self.k, signal));
                self.pin(c, 5.);
            }
            Tool::Force => {
                let a = pt(-5., 8.);
                self.rod(pt(-19., 5.), pt(14., 12.), 6., self.blue());
                self.pin(a, 4.5);
                self.arrow(
                    a + vec2(3., -4.) * self.k,
                    pt(13. + f * 3., -17. - f * 3.),
                    3.8,
                    if self.active {
                        GOLD
                    } else {
                        Color32::from_rgb(212, 81, 28)
                    },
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
                Tool::Slider(Axis::Horizontal),
                "Ползун ↔",
                "Горизонтальная направляющая",
            ),
            (
                Tool::Slider(Axis::Vertical),
                "Ползун ↕",
                "Вертикальная направляющая",
            ),
            (
                Tool::Slider(Axis::Inclined),
                "Наклон",
                "Ползун под любым углом. Укажите две точки или введите угол в градусах",
            ),
            (Tool::Drive, "Привод", "Выбрать ведущее звено"),
            (Tool::Point, "Точка", "Поставить исследуемую точку на звене"),
            (Tool::Force, "Сила", "Поставить точку приложения силы"),
        ];
        let before = self.draft.clone();
        let gap = ui.spacing().item_spacing.x;
        let w = ((ui.available_width() - 174.) / tools.len() as f32 - gap).clamp(61., 105.);
        let h = if w < 81. { 72. } else { 82. };
        for (tool, text, tip) in tools {
            let (r, response) = ui.allocate_exact_size(vec2(w, h), Sense::click());
            if response.clicked() {
                self.choose(tool);
            }
            let active = self.tool == tool;
            response.widget_info(|| {
                egui::WidgetInfo::selected(egui::WidgetType::Button, true, active, text)
            });
            let hover = response.hovered() || response.has_focus();
            let f = ui
                .ctx()
                .animate_bool_with_time(response.id.with("active"), active, 0.16);
            let painter = ui.painter();
            let area = r.shrink(0.7);
            if matches!(tool, Tool::Link | Tool::Drive | Tool::Point) {
                let top = r.left_top() + vec2(-gap * 0.5, 9.);
                painter.line_segment(
                    [top, top + vec2(0., h - 18.)],
                    Stroke::new(1., Color32::from_rgb(203, 213, 218)),
                );
            }
            if active || hover {
                let fill = if active { TEAL } else { PALE };
                painter.rect(area, 4., fill, Stroke::new(1., TEAL), StrokeKind::Inside);
            }
            let center = area.center_top()
                + vec2(
                    0.,
                    h * 0.36
                        + if response.is_pointer_button_down_on() {
                            2.
                        } else {
                            0.
                        },
                );
            let k = if w < 81. { 0.9 } else { 1.06 };
            Icon {
                p: painter,
                c: center,
                k,
                active,
            }
            .draw(tool, f);
            painter.text(
                area.center_bottom() - vec2(0., 8.),
                Align2::CENTER_BOTTOM,
                text,
                FontId::proportional(if w < 69. {
                    12.
                } else if w < 81. {
                    13.
                } else {
                    15.
                }),
                if active { WHITE } else { INK },
            );
            if active {
                let c = area.right_top() + vec2(-10., 10.);
                painter.line(
                    vec![c + vec2(-4., 0.), c + vec2(-1., 3.), c + vec2(4., -3.)],
                    Stroke::new(1.8, GOLD),
                );
            }
            response
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(tip);
        }
        if before != self.draft {
            self.record(before, None);
        }
    }
}
pub(super) fn preset(ui: &mut egui::Ui, slider: bool) -> bool {
    let (r, response) =
        ui.allocate_exact_size(vec2(ui.available_width() - 3., 78.), Sense::click());
    let hover = response.hovered() || response.has_focus();
    let f = ui
        .ctx()
        .animate_bool_with_time(response.id.with("preview"), hover, 0.18);
    let p = ui.painter();
    if hover {
        p.rect_filled(r, 4., PALE);
    }
    p.line_segment(
        [r.left_bottom(), r.right_bottom()],
        Stroke::new(1., Color32::from_rgb(210, 221, 225)),
    );
    let icon = Icon {
        p,
        c: r.left_center() + vec2(55., 0.),
        k: 0.87,
        active: false,
    };
    let a = icon.at(-34., 14.);
    let b = icon.at(-15. + 10. * f, -19. + 8. * f);
    let c = icon.at(30. + 9. * f, if slider { 4. } else { -12. - 6. * f });
    icon.foot(a, 0.62);
    if slider {
        icon.carriage(icon.at(35. + 3. * f, 4.), Vec2::X, 0.64, f);
    } else {
        let d = icon.at(42., 14.);
        icon.foot(d, 0.62);
        icon.rod(c, d, 4.8, EDGE);
    }
    icon.rod(a, b, 6., CYAN);
    icon.rod(b, c, 5., EDGE);
    for v in [a, b, c] {
        icon.pin(v, 4.3);
    }
    let title = if slider {
        "Кривошип и ползун"
    } else {
        "Четырёхзвенник"
    };
    let subtitle = if slider {
        "Вариант 75В · геометрия"
    } else {
        "Четыре шарнира"
    };
    let label = r.left_center() + vec2(116., -10.);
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
