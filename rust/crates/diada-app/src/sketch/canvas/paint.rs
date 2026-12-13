use super::*;
use egui::{Painter, StrokeKind};

const STEEL: Color32 = Color32::from_rgb(63, 84, 108);
const ORANGE: Color32 = Color32::from_rgb(199, 99, 26);
const LIGHT: Color32 = Color32::from_rgb(198, 213, 218);

impl Scene {
    fn carriage(&mut self, p: &Painter, center: Pos2, u: Vec2, fixed: bool, color: Color32) {
        let n = vec2(-u.y, u.x);
        let corners = [
            -u * 30. - n * 16.,
            u * 30. - n * 16.,
            u * 30. + n * 16.,
            -u * 30. + n * 16.,
        ];
        let poly = corners.map(|v| center + v).to_vec();
        p.add(egui::Shape::convex_polygon(
            poly,
            Color32::from_rgba_unmultiplied(212, 230, 241, 95),
            Stroke::new(2., color),
        ));
        let rail = center + n * 20.;
        let ends = [rail - u * 60., rail + u * 60.];
        p.line_segment(ends, Stroke::new(2., color));
        if fixed {
            for step in -7..=7 {
                let t = rail + u * step as f32 * 8.;
                p.line_segment([t, t - u * 5. + n * 6.], Stroke::new(1., color));
            }
        } else {
            let opposite = center - n * 20.;
            p.line_segment(
                [opposite - u * 60., opposite + u * 60.],
                Stroke::new(2., color),
            );
            self.line(opposite - u * 60., opposite + u * 60., 3.);
        }
        self.line(ends[0], ends[1], 8.);
        self.line(center - u * 28., center + u * 28., 16.);
    }
    fn line(&mut self, a: Pos2, b: Pos2, clearance: f32) {
        self.obstacles.push(Obstacle::Segment { a, b, clearance });
    }
    fn block(&mut self, center: Pos2, size: Vec2) {
        self.obstacles
            .push(Obstacle::Box(Rect::from_center_size(center, size)));
    }
    fn label(
        &mut self,
        p: &Painter,
        text: String,
        key: Option<Key>,
        anchor: Pos2,
        offset: Vec2,
        color: Color32,
    ) {
        let size = p
            .layout_no_wrap(text.clone(), FontId::proportional(15.), color)
            .size()
            + if key.is_some() {
                vec2(16., 10.)
            } else {
                vec2(6., 4.)
            };
        let request = Request {
            anchor,
            size,
            alternate_anchors: vec![],
            preferred: Rect::from_center_size(anchor + offset, size),
            priority: if key.is_some() { 2 } else { 3 },
            force_leader: false,
            leader_gap: 5.,
        };
        self.labels.push(Label {
            text,
            key,
            request,
            color,
        });
    }
}
impl Editor {
    pub(super) fn paint(
        &mut self,
        p: &Painter,
        rect: Rect,
        mouse: Option<Pos2>,
        aim: Option<&Aim>,
    ) -> Scene {
        let mut scene = Scene::default();
        p.rect_filled(rect, 5., Color32::WHITE);
        let view = |xy| self.camera.screen(rect, xy);
        let step = self.camera.grid_step();
        let pixels = step as f32 * self.camera.scale;
        let origin = view([0., 0.]);
        if self.grid && pixels.is_finite() && pixels > 5. {
            let delta = origin - rect.min;
            let offset = vec2(delta.x.rem_euclid(pixels), delta.y.rem_euclid(pixels));
            for i in 0..=(rect.width() / pixels) as i32 {
                for j in 0..=(rect.height() / pixels) as i32 {
                    p.circle_filled(
                        rect.min + offset + vec2(i as f32, j as f32) * pixels,
                        0.9,
                        Color32::from_rgb(217, 227, 232),
                    );
                }
            }
        }
        let base = rect.left_bottom() + vec2(18., -20.);
        let bar = vec2(pixels * 2., 0.);
        p.line_segment([base, base + bar], Stroke::new(1.3, MUTED));
        for pt in [base, base + bar] {
            p.line_segment(
                [pt - vec2(0., 3.5), pt + vec2(0., 3.5)],
                Stroke::new(1.3, MUTED),
            );
        }
        let unit = crate::ui_numbers::compact(&format!("{}", 2. * step));
        p.text(
            base + bar + vec2(7., 0.),
            Align2::LEFT_CENTER,
            format!("{unit} мм"),
            FontId::proportional(12.),
            MUTED,
        );
        scene.block(base + vec2(70., 0.), vec2(160., 28.));
        if self.draft.pairs.iter().all(|q| q.xy.is_none()) {
            let empty = self.draft.pairs.is_empty();
            if !empty || mouse.is_none() {
                empty_hint(p, rect, empty);
            }
            if empty
                && let Some(pt) = mouse
                && matches!(self.tool, Tool::Link | Tool::Ground)
            {
                for dir in [Vec2::X, Vec2::Y] {
                    p.line_segment([pt - dir * 18., pt + dir * 18.], Stroke::new(1.2, TEAL));
                }
                p.circle_stroke(pt, 7., Stroke::new(1.8, TEAL));
                p.text(
                    pt + vec2(12., -12.),
                    Align2::LEFT_BOTTOM,
                    "O",
                    FontId::proportional(14.),
                    INK,
                );
            }
            return scene;
        }
        let d = &self.draft;
        let hovered = mouse.and_then(|m| self.closest(rect, m));
        // P-pair coordinates describe a carrier, not necessarily the slider.
        // Use the same feet and bent member paths as the kinematics view.
        if let (Some(m), Some(s)) = (&self.review.pose, &self.review.scene) {
            for path in &s.paths {
                let crate::drawing::ObjectKey::Link(i) = path.key else {
                    continue;
                };
                let link = &m.links[i];
                if link
                    .pairs
                    .iter()
                    .flatten()
                    .all(|q| m.pairs[q.0].kind == PairKind::Revolute)
                {
                    continue;
                }
                let name = link.name.display();
                let mut longest = None;
                let mut length = 0.;
                for segment in path.points.windows(2) {
                    let a = view(millimetres(segment[0]));
                    let b = view(millimetres(segment[1]));
                    if a.distance(b) < 1. {
                        continue;
                    }
                    let is_main = link
                        .pairs
                        .iter()
                        .flatten()
                        .any(|id| s.nodes[id.0].position == segment[1]);
                    let thickness = if is_main { 4. } else { 1.3 };
                    p.line_segment(
                        [a, b],
                        Stroke::new(
                            thickness,
                            if d.drivers.contains(&name) {
                                TEAL
                            } else {
                                STEEL
                            },
                        ),
                    );
                    scene.bodies.push((a, b, name.clone()));
                    scene.line(a, b, thickness);
                    if is_main && a.distance(b) > length {
                        length = a.distance(b);
                        longest = Some((a, b));
                    }
                }
                if let Some((a, b)) = longest
                    && length > 64.
                {
                    scene.label(
                        p,
                        name,
                        None,
                        a.lerp(b, 0.5),
                        (b - a).normalized().rot90() * 18.,
                        STEEL,
                    );
                }
            }
        }
        for l in d.links() {
            let mut used = BTreeSet::new();
            let mut candidates = false;
            for joint in d.pairs.iter().filter(|j| j.has(&l)) {
                if let Some(choice) = self.review.pending_choice(d, &joint.name) {
                    candidates = true;
                    for target in choice.points.map(view) {
                        scene.block(target, vec2(32., 32.));
                        for pin in d.pairs.iter().filter(|j| {
                            j.has(&l) && j.name != joint.name && j.kind == PairKind::Revolute
                        }) {
                            if let Some(xy) = pin.xy {
                                let a = view(xy);
                                p.extend(egui::Shape::dashed_line(
                                    &[a, target],
                                    Stroke::new(
                                        2.,
                                        if d.drivers.contains(&l) { TEAL } else { MUTED },
                                    ),
                                    7.,
                                    5.,
                                ));
                                scene.line(a, target, 2.);
                            }
                        }
                    }
                }
            }
            if candidates {
                continue;
            }
            let joints = d
                .pairs
                .iter()
                .filter(|j| j.has(&l) && j.kind == PairKind::Revolute && used.insert(&j.name))
                .filter_map(|j| Some((j, view(j.xy?))))
                .collect::<Vec<_>>();
            let active = d.drivers.contains(&l);
            let selected = match &self.selected {
                Some(
                    Selected::Link(k)
                    | Selected::Parameter(Key::Length(k) | Key::Offset(k) | Key::Start(k, _)),
                ) => *k == l,
                Some(Selected::Joint(i)) => d.pairs.get(*i).is_some_and(|q| q.has(&l)),
                _ => false,
            };
            let color = if active { TEAL } else { STEEL };
            if joints.len() >= 2 {
                let (a, b) = (joints[0].1, joints[1].1);
                if selected {
                    p.line_segment([a, b], Stroke::new(13., PALE));
                }
                if self.review.pose.is_none()
                    && joints.iter().any(|(j, _)| {
                        [Key::X(j.name.clone()), Key::Y(j.name.clone())]
                            .iter()
                            .any(|k| self.review.value(d, k).is_none())
                    })
                {
                    p.extend(egui::Shape::dashed_line(
                        &[a, b],
                        Stroke::new(2.5, color),
                        10.,
                        5.,
                    ));
                } else {
                    p.line_segment([a, b], Stroke::new(5., color));
                }
                scene.bodies.push((a, b, l.clone()));
                scene.line(a, b, 4.);
                let mut n = (b - a).normalized().rot90();
                if n.y > 0. {
                    n = -n;
                }
                let mid = a.lerp(b, 0.5);
                let key = Key::Length(l.clone());
                if self.dimensions && self.review.params.contains(&key) {
                    let val = self.review.value(d, &key);
                    let text = format!("{} мм", val.map_or_else(|| "?".to_string(), short));
                    scene.label(
                        p,
                        text,
                        Some(key),
                        mid,
                        n * 40.,
                        if val.is_some() { TEAL } else { WARN },
                    );
                }
                scene.label(p, l.clone(), None, mid, -n * 20., color);
                for (j, pt) in joints.iter().skip(2) {
                    for end in [a, b] {
                        p.line_segment([end, *pt], Stroke::new(1.6, color));
                        scene.line(end, *pt, 2.);
                        scene.bodies.push((end, *pt, l.clone()));
                    }
                    let k = Key::Radius(l.clone(), j.name.clone());
                    if self.dimensions
                        && let Some(s) = d.values.get(&k)
                    {
                        scene.label(
                            p,
                            format!("{} мм", s.replace('.', ",")),
                            Some(k),
                            *pt,
                            vec2(0., -48.),
                            TEAL,
                        );
                    }
                }
            }
        }

        let mut guides = BTreeSet::new();
        let rotating = aim.and_then(|a| d.slider_at(a.pin));
        for guide in d
            .pairs
            .iter()
            .filter(|q| q.kind == PairKind::Prismatic && guides.insert(&q.name))
        {
            if rotating
                .as_ref()
                .is_some_and(|(j, _)| d.pairs[*j].name == guide.name)
            {
                continue;
            }
            let Some(xy) = guide.xy else { continue };
            let candidate = guide
                .links
                .iter()
                .filter(|l| **l != d.ground)
                .find_map(|l| {
                    d.pairs
                        .iter()
                        .find(|q| q.kind == PairKind::Revolute && q.has(l))
                        .and_then(|q| Some((l, q.xy?)))
                });
            let angle_key = Key::Guide(guide.name.clone());
            let angle = self.review.value(d, &angle_key).and_then(number);
            let theta = if guide.has(&d.ground) {
                angle.unwrap_or_default().to_radians()
            } else {
                self.review
                    .pose
                    .as_ref()
                    .and_then(|m| m.pairs.iter().find(|q| q.name.display() == guide.name))
                    .map_or(0., |q| q.state.fi.load_extended().to_display_f64())
            };
            let u = vec2(theta.cos() as f32, -theta.sin() as f32);
            let n = vec2(-u.y, u.x);
            let a = view(xy);
            let pin = candidate.map_or(a, |(_, x)| view(x));
            let solved = self
                .review
                .scene
                .as_ref()
                .and_then(|s| s.nodes.iter().find(|q| q.name == guide.name));
            let center = solved.map_or_else(
                || a + u * (pin - a).dot(u),
                |n| view(millimetres(n.position)),
            );
            if guide.has(&d.ground)
                && matches!(self.tool, Tool::Slider(_) | Tool::Select | Tool::Drive)
                && let (Some((l, _)), Some(mouse)) = (candidate, mouse)
            {
                let delta = mouse - center;
                let (along, across) = (delta.dot(u).abs(), delta.dot(n));
                if (along <= 33. && across.abs() <= 19.)
                    || (along <= 64. && (across - 20.).abs() <= 8.)
                {
                    scene.slider_hit = d
                        .pairs
                        .iter()
                        .position(|p| p.kind == PairKind::Revolute && p.has(l));
                }
            }
            if solved.is_none() && center.distance(pin) > 3. {
                p.line_segment([center, pin], Stroke::new(3., STEEL));
                scene.line(center, pin, 3.);
            }
            let hovered = scene
                .slider_hit
                .is_some_and(|i| candidate.is_some_and(|(l, _)| d.pairs[i].has(l)));
            scene.carriage(
                p,
                center,
                u,
                guide.has(&d.ground),
                if hovered { TEAL } else { STEEL },
            );
            let lab = if let Some((l, _)) = candidate {
                scene
                    .bodies
                    .push((center - u * 29., center + u * 29., l.clone()));
                if guide.has(&d.ground) {
                    format!("{} · {}", guide.name, l)
                } else {
                    guide.name.clone()
                }
            } else {
                guide.name.clone()
            };
            scene.label(p, lab, None, center - u * 25. + n * 14., n * 30., STEEL);
            if self.dimensions && guide.has(&d.ground) {
                let k = if angle.is_some() && n.x.abs() < 1e-6 {
                    Some(Key::Y(guide.name.clone()))
                } else if angle.is_some() && n.y.abs() < 1e-6 {
                    Some(Key::X(guide.name.clone()))
                } else {
                    None
                };
                if let Some(key) = k {
                    let s = self
                        .review
                        .value(d, &key)
                        .map_or_else(|| "?".to_string(), short);
                    let horizontal = matches!(key, Key::Y(_));
                    let side = if horizontal {
                        vec2(1., 0.)
                    } else {
                        vec2(0., -1.)
                    };
                    let span = if horizontal {
                        vec2(0., origin.y - center.y)
                    } else {
                        vec2(origin.x - center.x, 0.)
                    };
                    let direction = if rect.shrink(35.).contains(center + side * 78.) {
                        side
                    } else {
                        -side
                    };
                    let edge = center + direction * 76.;
                    if span.length() > 58. && rect.contains(edge + span) {
                        for x in [edge, edge + span] {
                            scene.line(x - direction * 12., x + direction * 6., 4.);
                            p.line_segment(
                                [x - direction * 12., x + direction * 6.],
                                Stroke::new(1., MUTED),
                            );
                        }
                        p.line_segment([edge, edge + span], Stroke::new(1., MUTED));
                        for (x, v) in [(edge, span.normalized()), (edge + span, -span.normalized())]
                        {
                            for sign in [-1., 1.] {
                                p.line_segment(
                                    [x, x + v * 7. + direction * sign * 3.],
                                    Stroke::new(1., MUTED),
                                );
                            }
                        }
                        scene.label(
                            p,
                            format!("{} мм", s.replace('.', ",")),
                            Some(key),
                            edge + span * 0.5,
                            Vec2::ZERO,
                            if s == "?" { WARN } else { TEAL },
                        );
                    } else {
                        scene.label(
                            p,
                            format!("{} мм", s.replace('.', ",")),
                            Some(key),
                            center,
                            -n * 50.,
                            if s == "?" { WARN } else { TEAL },
                        );
                    }
                } else {
                    let text =
                        angle.map_or_else(|| "?°".into(), |x| format!("{}°", short(&decimal(x))));
                    scene.label(
                        p,
                        text,
                        Some(angle_key),
                        center - n * 17. + u * 18.,
                        -n * 30.,
                        if angle.is_some() { TEAL } else { WARN },
                    );
                }
            }
        }

        if let Some(aim) = aim
            && let Some(xy) = d.pairs[aim.pin].xy
        {
            let start = view(xy);
            let (sin, cos) = aim.degrees.to_radians().sin_cos();
            let u = vec2(cos as f32, -sin as f32);
            let n = vec2(-u.y, u.x);
            let offset = rotating.map_or(0., |(_, l)| d.value(&Key::Offset(l)));
            let center = start - n * offset as f32 * self.camera.scale;
            let span = u * rect.size().length();
            p.extend(egui::Shape::dashed_line(
                &[center - span, center + span],
                Stroke::new(1.3, TEAL),
                9.,
                5.,
            ));
            scene.carriage(p, center, u, true, TEAL);
            if offset != 0. {
                p.line_segment([start, center], Stroke::new(2., TEAL));
            }
            p.arrow(center + u * 30., u * 43., Stroke::new(2., TEAL));
            scene.line(center, center + u * 73., 3.);
            if let Some(pt) = aim.target
                && self.direction.as_ref().is_some_and(|a| a.angle.is_empty())
            {
                p.circle_stroke(pt, 6., Stroke::new(1.8, TEAL));
            }
            scene.label(
                p,
                format!("{}°", short(&decimal(aim.degrees))),
                None,
                center + u * 49.,
                -n * 30.,
                TEAL,
            );
        }

        let mut names = BTreeSet::new();
        for j in d.pairs.iter().filter(|j| {
            j.kind == PairKind::Revolute
                && names.insert(&j.name)
                && self.review.pending_choice(d, &j.name).is_none()
        }) {
            let Some(point) = j.xy else { continue };
            let a = view(point);
            let fixed = d.pairs.iter().any(|q| q.name == j.name && q.has(&d.ground));
            let active = [self.tail, self.selected_joint(), hovered]
                .into_iter()
                .flatten()
                .any(|k| d.pairs.get(k).is_some_and(|q| q.name == j.name));
            if fixed {
                let b = a + vec2(-13., 20.);
                let c = a + vec2(13., 20.);
                p.add(egui::Shape::convex_polygon(
                    vec![a, b, c],
                    Color32::WHITE,
                    Stroke::new(1.7, STEEL),
                ));
                p.line_segment([b - vec2(6., 0.), c + vec2(6., 0.)], Stroke::new(2., STEEL));
                for k in -2..=2 {
                    let x = a + vec2(7. * k as f32, 20.);
                    p.line_segment([x, x + vec2(-5., 6.)], Stroke::new(1., STEEL));
                }
                scene.block(a + vec2(0., 14.), vec2(43., 28.));
            }
            if active {
                p.circle_filled(a, 13., PALE);
            }
            let color = if j.loose() && !fixed {
                ORANGE
            } else if active {
                TEAL
            } else {
                INK
            };
            p.circle(a, 7., Color32::WHITE, Stroke::new(2.4, color));
            if active || j.loose() {
                p.circle_filled(a, 2.7, color);
            }
            scene.block(a, Vec2::splat(21.));
            let offset = if fixed {
                vec2(-18., -13.)
            } else {
                vec2(1., -28.)
            };
            scene.label(p, j.name.clone(), None, a, offset, color);
        }
        if let Some(pose) = &self.review.pose {
            for q in &pose.pairs {
                let col = match q.kind {
                    PairKind::Point => TEAL,
                    PairKind::MassCenter => STEEL,
                    PairKind::ForcePoint => ORANGE,
                    _ => continue,
                };
                let xy = view(q.state.display_xy().map(|x| x * 1000.));
                p.circle_filled(xy, 3.8, col);
                scene.block(xy, Vec2::splat(9.));
                if q.kind == PairKind::ForcePoint && !q.state.rx.is_zero() {
                    let phi = q.state.ry.load_extended().to_display_f64();
                    let v = vec2(phi.cos() as f32, -phi.sin() as f32) * 50.;
                    p.arrow(xy, v, Stroke::new(2., col));
                    scene.line(xy, xy + v, 3.);
                }
                scene.label(p, q.name.display(), None, xy, vec2(15., 14.), col);
            }
        }
        let clip = rect.shrink(5.);
        scene
            .labels
            .retain(|l| clip.expand(12.).contains(l.request.anchor));
        let reqs = scene
            .labels
            .iter()
            .map(|l| l.request.clone())
            .collect::<Vec<_>>();
        let key = label_layout::CacheKey::new(
            clip,
            &scene.obstacles,
            &reqs,
            scene.labels.iter().map(|l| l.text.clone()).collect(),
        );
        let positions = self.camera.labels.get(&key).unwrap_or_else(|| {
            let result = label_layout::layout(clip, &scene.obstacles, &reqs);
            self.camera.labels.insert(key, result.clone());
            result
        });
        for (l, place) in scene.labels.iter().zip(&positions) {
            let r = place.rect;
            if let Some(line) = place.leader {
                p.line(line.to_vec(), Stroke::new(1., MUTED));
            }
            if let Some(k) = &l.key {
                let active = mouse.is_some_and(|x| r.contains(x))
                    || self.selected == Some(Selected::Parameter(k.clone()));
                let color = if active { TEAL } else { LIGHT };
                p.rect(
                    r,
                    4.,
                    if active {
                        PALE
                    } else {
                        Color32::from_rgb(245, 251, 251)
                    },
                    Stroke::new(1., color),
                    StrokeKind::Inside,
                );
                scene.hits.push((r, k.clone()));
            }
            p.text(
                r.center(),
                Align2::CENTER_CENTER,
                &l.text,
                FontId::proportional(15.),
                l.color,
            );
        }
        scene
    }
}
fn empty_hint(p: &Painter, rect: Rect, empty: bool) {
    let c = rect.center();
    if empty {
        for dir in [Vec2::X, Vec2::Y] {
            p.line_segment([c - dir * 18., c + dir * 18.], Stroke::new(1.3, TEAL));
        }
        p.circle_stroke(c, 7., Stroke::new(2., TEAL));
        p.text(
            c + vec2(0., 41.),
            Align2::CENTER_CENTER,
            "Укажите положение опоры O",
            FontId::proportional(15.),
            MUTED,
        );
    } else {
        p.text(
            c,
            Align2::CENTER_CENTER,
            "Укажите связи и длины звеньев",
            FontId::proportional(17.),
            MUTED,
        );
    }
}
