use super::*;
use egui::Painter;
use symbols::Symbols;

const AXIS: Color32 = Color32::from_rgb(147, 161, 171);
const ORANGE: Color32 = Color32::from_rgb(178, 70, 21);
const PIN_RADIUS: f32 = 7.;
const POINT_RADIUS: f32 = 3.6;

impl Scene {
    fn rotation(&mut self, p: &Painter, pivot: Pos2, angle: f64, reversed: bool) {
        let sign = if reversed { -1. } else { 1. };
        let sweep = sign * 96.;
        let radius = 39.;
        let at = |start, i| pivot + symbols::axis(start + sweep * f64::from(i) / 8.) * radius;
        let clip = p.clip_rect().shrink(6.);
        let start = [18., -126., 58., -166.]
            .map(|offset| angle + sign * offset)
            .into_iter()
            .min_by_key(|&start| {
                (0..=9)
                    .map(|i| self.arrow_clearance(clip, at(start, i)))
                    .sum::<usize>()
            })
            .unwrap();
        symbols::turn_arrow(p, pivot, radius, start, sweep, Stroke::new(2.2, TEAL));
        for i in 0..=8 {
            self.line(at(start, i), at(start, i + 1), 5.);
        }
    }

    fn support(&mut self, p: &Painter, center: Pos2, sleeve_axis: Option<Vec2>) {
        let mut direction = Vec2::ZERO;
        for &(a, b, _) in &self.bodies {
            if center.distance(a) < 0.1 {
                direction += (b - a).normalized();
            } else if center.distance(b) < 0.1 {
                direction += (a - b).normalized();
            }
        }
        let normal = if let Some(axis) = sleeve_axis {
            -axis.rot90() * axis.x.signum()
        } else if direction.x.abs() > direction.y.abs() {
            -Vec2::X * direction.x.signum()
        } else if direction.y > 0. {
            -Vec2::Y
        } else {
            Vec2::Y
        };
        Symbols {
            p,
            stroke: Stroke::new(1.8, INK),
            scale: 1.,
        }
        .support(center, normal);
        let size = normal.abs() * 28. + normal.rot90().abs() * 43.;
        self.block(center + normal * 14., size);
    }

    fn carriage(&mut self, p: &Painter, center: Pos2, u: Vec2, grounded: bool, color: Color32) {
        Symbols {
            p,
            stroke: Stroke::new(1.8, color),
            scale: 1.,
        }
        .carriage(center, u, grounded);
        if grounded {
            let rail = center - u.rot90() * 20.;
            self.line(rail - u * 60., rail + u * 60., 8.);
        }
        self.line(center - u * 28., center + u * 28., 16.);
    }

    fn arrow_clearance(&self, clip: Rect, point: Pos2) -> usize {
        if !clip.contains(point) {
            return 20;
        }
        let area = Rect::from_center_size(point, Vec2::splat(9.));
        self.obstacles.iter().filter(|o| o.intersects(area)).count()
    }

    fn arrow_start(&self, rect: Rect, at: Pos2, u: Vec2) -> Pos2 {
        let n = -u.rot90() * 9.;
        let positions = [
            at - u * 77. + n,
            at - u * 77. - n,
            at + u * 38. + n,
            at + u * 38. - n,
        ];
        positions
            .into_iter()
            .min_by_key(|start| {
                (0..=5)
                    .map(|i| self.arrow_clearance(rect.shrink(5.), *start + u * (i as f32 * 7.8)))
                    .sum::<usize>()
            })
            .unwrap()
    }

    fn direction(&mut self, p: &Painter, start: Pos2, u: Vec2, ink: Color32) {
        let end = start + u * 31.;
        let plus = end + u * 8.;
        let stroke = Stroke::new(1.7, ink);
        symbols::arrow(p, start, end, stroke);
        for v in [Vec2::X, Vec2::Y] {
            p.line_segment([plus - v * 3.5, plus + v * 3.5], stroke);
        }
        self.line(start, plus, 6.);
    }

    fn axes(&mut self, p: &Painter, rect: Rect, origin: Pos2) {
        let inset = rect.shrink(19.);
        for (u, end, name) in [
            (Vec2::X, egui::pos2(inset.right(), origin.y), "X"),
            (-Vec2::Y, egui::pos2(origin.x, inset.top()), "Y"),
        ] {
            if !inset.contains(end) || (end - origin).dot(u) < 55. {
                continue;
            }
            let start = rect.clamp(origin - u * 24.);
            symbols::arrow(p, start, end, Stroke::new(1., AXIS));
            self.line(start, end, 1.);
            let label = end - u * 7. + u.rot90() * 12.;
            p.text(
                label,
                Align2::CENTER_CENTER,
                name,
                FontId::proportional(13.),
                MUTED,
            );
            self.block(label, vec2(16., 16.));
        }
    }
    fn scale_bar(&mut self, p: &Painter, rect: Rect, pixels: f32, step: f64) {
        let bar = vec2(pixels * 2., 0.);
        let unit = crate::ui_numbers::compact(&format!("{}", 2. * step));
        let label = p.layout_no_wrap(format!("{unit} мм"), FontId::proportional(12.), MUTED);
        let width = bar.x + 7. + label.size().x;
        let corners = rect.shrink2(vec2(18., 20.));
        let right = vec2(width, 0.);
        let base = [
            corners.left_bottom(),
            corners.right_bottom() - right,
            corners.left_top(),
            corners.right_top() - right,
        ]
        .into_iter()
        .min_by_key(|&base| {
            let area = Rect::from_two_pos(base, base + right).expand(10.);
            self.obstacles.iter().filter(|o| o.intersects(area)).count()
        })
        .unwrap();
        let stroke = Stroke::new(1.3, MUTED);
        p.line_segment([base, base + bar], stroke);
        for pt in [base, base + bar] {
            p.line_segment([pt - vec2(0., 3.5), pt + vec2(0., 3.5)], stroke);
        }
        p.galley(base + bar + vec2(7., -label.size().y / 2.), label, MUTED);
        self.block(base + right * 0.5, vec2(width + 16., 28.));
    }

    fn dimension_line(
        &mut self,
        p: &Painter,
        rect: Rect,
        center: Pos2,
        origin: Pos2,
        horizontal_guide: bool,
        grid: bool,
    ) -> Option<Pos2> {
        let (side, span, gap) = if horizontal_guide {
            (Vec2::X, vec2(0., origin.y - center.y), 15.)
        } else {
            (-Vec2::Y, vec2(origin.x - center.x, 0.), 42.)
        };
        if span.length() < 20. {
            return None;
        }
        let (edge, direction) = self.dimension_edge(rect, center, side, span)?;
        let other = edge + span;
        let from = if grid && (other - origin).dot(side) > 0. {
            other - direction * 14.
        } else {
            origin
        };
        for (start, end) in [(center + direction * 36., edge), (from, other)] {
            let end = end + direction * 6.;
            p.line_segment([start, end], Stroke::new(1., AXIS));
            self.line(start, end, 1.);
        }
        let mid = edge + span * 0.5;
        let unit = span.normalized();
        if span.length() > gap * 2. + 12. {
            self.line(edge, mid - unit * gap, 1.);
            self.line(mid + unit * gap, other, 1.);
        } else {
            self.line(edge, other, 1.);
        }
        let stroke = Stroke::new(1., MUTED);
        p.line_segment([edge, other], stroke);
        for (x, v) in [(edge, unit), (other, -unit)] {
            for sign in [-1., 1.] {
                p.line_segment([x, x + v * 7. + direction * sign * 3.], stroke);
            }
        }
        Some(mid)
    }

    fn dimension_edge(
        &self,
        rect: Rect,
        center: Pos2,
        side: Vec2,
        span: Vec2,
    ) -> Option<(Pos2, Vec2)> {
        let room = rect.shrink2(vec2(38., 22.));
        [side, -side]
            .into_iter()
            .filter_map(|dir| {
                let distance = self
                    .bodies
                    .iter()
                    .flat_map(|(a, b, _)| [a, b])
                    .map(|&pt| (pt - center).dot(dir) + 52.)
                    .fold(86., f32::max);
                let edge = center + dir * distance;
                (room.contains(edge) && room.contains(edge + span)).then_some((edge, dir))
            })
            .min_by(|(a, _), (b, _)| a.distance_sq(center).total_cmp(&b.distance_sq(center)))
    }

    fn line(&mut self, a: Pos2, b: Pos2, clearance: f32) {
        self.obstacles.push(Obstacle::Segment { a, b, clearance });
    }
    fn block(&mut self, center: Pos2, size: Vec2) {
        self.obstacles
            .push(Obstacle::Box(Rect::from_center_size(center, size)));
    }
    fn arm_angle(&mut self, p: &Painter, [a, b, d]: [Pos2; 3], key: Key, value: &str) {
        let Some(degrees) = number(value) else { return };
        let radius = (a.distance(b).min(a.distance(d)) * 0.32).min(26.);
        if radius < 12. {
            return;
        }
        let sweep = if matches!(key, Key::JointAngle(_) | Key::Bend(_))
            && (b - a).rot90().dot(d - a) < 0.
        {
            -degrees
        } else {
            degrees
        } % 360.;
        let start = -f64::from((b - a).angle()).to_degrees();
        let middle = symbols::axis(start + sweep * 0.5);
        let (points, anchor) = if sweep.abs() == 90. {
            let ab = (b - a).normalized() * (radius * 0.65);
            let ad = (d - a).normalized() * (radius * 0.65);
            let corner = a + ab + ad;
            (vec![a + ab, corner, a + ad], corner)
        } else {
            let steps = (sweep.abs() / 10.).ceil() as usize;
            let points = (0..=steps)
                .map(|i| a + symbols::axis(start + sweep * i as f64 / steps.max(1) as f64) * radius)
                .collect();
            (points, a + middle * radius)
        };
        if points.len() > 1 {
            for segment in points.windows(2) {
                self.line(segment[0], segment[1], 1.);
            }
            p.line(points, Stroke::new(1.4, TEAL));
        }
        let offset = if sweep.abs() < 15. {
            middle.rot90()
        } else {
            middle
        };
        self.label(
            p,
            format!("{}°", short(value)),
            Some(key),
            anchor,
            offset * 31.,
            TEAL,
        );
    }

    fn bent_link(
        &mut self,
        p: &Painter,
        points: [Pos2; 3],
        bend: &joint_angle::Bend,
        color: Color32,
        selected: bool,
        sizes: Option<[Option<&str>; 2]>,
    ) {
        let [a, b, c] = points;
        if selected {
            p.line(points.to_vec(), Stroke::new(9., PALE));
        }
        p.line(points.to_vec(), Stroke::new(2.8, color));
        let mut label = None;
        for (i, [u, v, other]) in [[a, b, c], [b, c, a]].into_iter().enumerate() {
            self.line(u, v, 4.);
            self.bodies.push((u, v, bend.link.clone()));
            let normal = (v - u).normalized().rot90();
            let outside = if normal.dot(other - u) > 0. {
                -normal
            } else {
                normal
            };
            let mid = u.lerp(v, 0.5);
            if label.is_none_or(|(size, _, _)| size < u.distance(v)) {
                label = Some((u.distance(v), mid, -outside));
            }
            if let Some(sizes) = sizes {
                let key = bend.length(i);
                let value = sizes[i];
                self.label(
                    p,
                    format!("{} мм", value.map_or_else(|| "?".to_string(), short)),
                    Some(key),
                    mid,
                    outside * 40.,
                    if value.is_some() { TEAL } else { WARN },
                );
            }
        }
        if let Some((_, mid, inside)) = label {
            self.label(p, bend.link.clone(), None, mid, inside * 20., color);
        }
        self.point(p, b, color);
        self.label(
            p,
            bend.points[1].clone(),
            None,
            b,
            ((b - a).normalized() + (b - c).normalized()).normalized() * 26.,
            INK,
        );
    }

    fn marker_radius(&self, at: Pos2) -> f32 {
        self.markers
            .iter()
            .filter(|(center, _)| center.distance(at) < 0.5)
            .map(|&(_, radius)| radius)
            .fold(0., f32::max)
    }

    fn point(&mut self, p: &Painter, at: Pos2, color: Color32) {
        p.circle_filled(at, POINT_RADIUS, color);
        self.markers.push((at, POINT_RADIUS));
        self.block(at, Vec2::splat(9.));
    }

    fn force(&mut self, p: &Painter, rect: Rect, at: Pos2, angle: f64, name: String) {
        let mut radius = self.marker_radius(at);
        if radius == 0. {
            self.point(p, at, ORANGE);
            radius = POINT_RADIUS;
        }
        let u = vec2(angle.cos() as f32, -angle.sin() as f32);
        let toward = rect.shrink(5.).contains(at - u * 65.);
        let outward = if toward { -u } else { u };
        let contact = at + outward * radius;
        let label = at + outward * 65.;
        let (start, end) = if toward {
            (label, contact)
        } else {
            (contact, label)
        };
        symbols::arrow(p, start, end, Stroke::new(2., ORANGE));
        self.line(start, end, 3.);
        self.label(p, name, None, label, vec2(-6., -16.), ORANGE);
    }

    fn label(
        &mut self,
        p: &Painter,
        text: String,
        key: Option<Key>,
        anchor: Pos2,
        offset: Vec2,
        color: Color32,
    ) -> &mut Request {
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
            leader_gap: 0.,
            leader_inset: if key.is_some() { 5. } else { 0. },
        };
        let label = Label {
            text,
            key,
            request,
            color,
        };
        &mut self.labels.push_mut(label).request
    }

    fn label_request(&self, label: &Label) -> Request {
        let mut r = label.request.clone();
        r.leader_gap = self.marker_radius(r.anchor);
        let clear = |point| {
            self.markers
                .iter()
                .all(|(at, radius)| at.distance(point) >= radius + 8.)
        };
        if let Some(Key::Length(link)) = &label.key
            && !clear(r.anchor)
            && let Some((a, b, _)) = self
                .bodies
                .iter()
                .find(|(a, b, name)| name == link && a.lerp(*b, 0.5).distance(r.anchor) < 0.5)
            && a.distance(*b) > 60.
        {
            let shift = (*b - *a).normalized() * (a.distance(*b) * 0.2).min(48.);
            let mut candidates = [r.anchor - shift, r.anchor + shift]
                .into_iter()
                .filter(|&point| clear(point));
            if let Some(first) = candidates.next() {
                r.anchor = first;
                r.alternate_anchors.extend(candidates);
                r.leader_gap = 0.;
            }
        }
        r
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
        p.rect_filled(rect, 0., Color32::WHITE);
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

        if self.draft.pairs.iter().all(|q| q.xy.is_none()) && aim.is_none() {
            scene.scale_bar(p, rect, pixels, step);
            let empty = self.draft.pairs.is_empty();
            if !empty || mouse.is_none() {
                empty_hint(p, rect, empty, self.tool);
            }
            if self.tool == Tool::Slider
                && self.direction.pin.is_none()
                && let Some(pt) = mouse
            {
                let u = symbols::axis(self.direction.degrees().unwrap_or_default());
                scene.carriage(p, pt, u, true, TEAL);
                p.circle(pt, 7., Color32::WHITE, Stroke::new(2., TEAL));
            }
            if empty
                && let Some(pt) = mouse
                && matches!(self.tool, Tool::Link | Tool::Ground | Tool::Slot)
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
        if self.grid {
            scene.axes(p, rect, origin);
        }
        let d = &self.draft;
        let dimensions =
            self.dimensions && !matches!(self.tool, Tool::Drive | Tool::Angle | Tool::Slot);
        let hovered = mouse.and_then(|m| self.closest(rect, m));
        let rotating_pin = aim.and_then(|a| a.pin.index());
        let rotating = rotating_pin.and_then(|i| d.slider_at(i));
        let mut numbered = BTreeSet::new();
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
                if rotating.as_ref().is_some_and(|(_, l)| *l == name) {
                    continue;
                }
                let mut longest = None;
                let mut length = 0.;
                for segment in path.points.windows(2) {
                    let a = view(millimetres(segment[0]));
                    let b = view(millimetres(segment[1]));
                    if a.distance(b) < 1.
                        || scene.bodies.iter().any(|(x, y, l)| {
                            *l == name
                                && (x.distance(a) < 0.1 && y.distance(b) < 0.1
                                    || x.distance(b) < 0.1 && y.distance(a) < 0.1)
                        })
                    {
                        continue;
                    }
                    let is_main = link
                        .pairs
                        .iter()
                        .flatten()
                        .any(|id| s.nodes[id.0].position == segment[1]);
                    let thickness = if is_main { 2.5 } else { 1.3 };
                    p.line_segment(
                        [a, b],
                        Stroke::new(
                            thickness,
                            if d.drivers.contains(&name) { TEAL } else { INK },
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
                    && numbered.insert(name.clone())
                {
                    scene.label(
                        p,
                        name,
                        None,
                        a.lerp(b, 0.5),
                        (b - a).normalized().rot90() * 18.,
                        INK,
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
            let mut joints = d
                .pairs
                .iter()
                .filter(|j| j.has(&l) && j.kind == PairKind::Revolute && used.insert(&j.name))
                .filter_map(|j| Some((j, view(j.xy?))))
                .collect::<Vec<_>>();
            if joints.len() > 2 {
                let base = resolve::primary(d, &l, self.review.pose.as_ref());
                joints
                    .sort_by_key(|(j, _)| base.iter().position(|p| p.name == j.name).unwrap_or(2));
            }
            let active = d.drivers.contains(&l);
            let selected = self.angle.contains(&l)
                || match &self.selected {
                    Some(
                        Selected::Link(k)
                        | Selected::Parameter(
                            Key::Length(k)
                            | Key::Offset(k)
                            | Key::Start(k, _)
                            | Key::Angle(k, _)
                            | Key::Radius(k, _)
                            | Key::Bend(k)
                            | Key::Arm(k, _)
                            | Key::ArmHeading(k, _),
                        ),
                    ) => *k == l,
                    Some(Selected::Parameter(Key::JointAngle(pair))) => pair.links.contains(&l),
                    Some(Selected::Joint(i)) => d.pairs.get(*i).is_some_and(|q| q.has(&l)),
                    _ => false,
                };
            let color = if active { TEAL } else { INK };
            if let Some(bend) = d.bend(&l) {
                let [a, b, c] = &bend.points;
                if let (Some(a), Some(b), Some(c)) = (d.xy(a), d.xy(b), d.xy(c)) {
                    let [a, b, c] = [a, b, c].map(view);
                    let sizes =
                        dimensions.then(|| [0, 1].map(|i| self.review.value(d, &bend.length(i))));
                    scene.bent_link(p, [a, b, c], bend, color, selected, sizes);
                    let key = bend.angle();
                    if dimensions && let Some(value) = self.review.value(d, &key) {
                        scene.arm_angle(p, [b, a, c], key, value);
                    }
                    continue;
                }
            }
            if joints.len() >= 2 {
                let (a, b) = (joints[0].1, joints[1].1);
                if selected && aim.is_none() {
                    p.line_segment([a, b], Stroke::new(8., PALE));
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
                    p.line_segment([a, b], Stroke::new(2.6, color));
                }
                scene.bodies.push((a, b, l.clone()));
                scene.line(a, b, 4.);
                let mut n = (b - a).normalized().rot90();
                if n.y > 0. {
                    n = -n;
                }
                let mid = a.lerp(b, 0.5);
                let key = Key::Length(l.clone());
                if dimensions && self.review.params.contains(&key) {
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
                        if selected && aim.is_none() {
                            p.line_segment([end, *pt], Stroke::new(6., PALE));
                        }
                        p.line_segment([end, *pt], Stroke::new(1.6, color));
                        scene.line(end, *pt, 2.);
                        scene.bodies.push((end, *pt, l.clone()));
                    }
                    if !dimensions {
                        continue;
                    }
                    let k = Key::Radius(l.clone(), j.name.clone());
                    if let Some(s) = self.review.value(d, &k) {
                        let normal = (*pt - a).normalized().rot90();
                        let away = if (b - a).dot(normal) > 0. {
                            -normal
                        } else {
                            normal
                        };
                        scene.label(
                            p,
                            format!("{} мм", short(s)),
                            Some(k),
                            a.lerp(*pt, 0.5),
                            away * 42.,
                            TEAL,
                        );
                    }
                    let k = Key::Angle(l.clone(), j.name.clone());
                    if self.review.pose.is_some()
                        && let Some(s) = self.review.value(d, &k)
                    {
                        scene.arm_angle(p, [a, b, *pt], k, s);
                    }
                }
            }
        }

        if dimensions {
            for (key, value) in &d.values {
                if let Key::JointAngle(pair) = key
                    && let Some([a, b, c]) = pair.points(d)
                    && let (Some(a), Some(b), Some(c)) = (d.xy(&a), d.xy(&b), d.xy(&c))
                {
                    scene.arm_angle(p, [view(b), view(a), view(c)], key.clone(), value);
                }
            }
        }
        if let Some(pair) = &self.angle.pair
            && let Some([a, b, c]) = pair.points(d)
            && let (Some(from), Some(at), Some(to)) = (d.xy(&a), d.xy(&b), d.xy(&c))
            && let Some(degrees) = number(&self.angle.degrees).filter(|v| (0. ..=180.).contains(v))
        {
            let heading = bearing(from, at) + joint_angle::deflection(degrees, pair.clockwise);
            let arm = self
                .review
                .value(d, &Key::Length(pair.links[1].clone()))
                .and_then(number)
                .unwrap_or_else(|| distance(at, to));
            let tip = view(at) + symbols::axis(heading) * arm as f32 * self.camera.scale;
            p.extend(egui::Shape::dashed_line(
                &[view(at), tip],
                Stroke::new(2.4, TEAL),
                8.,
                4.,
            ));
            p.circle_stroke(tip, PIN_RADIUS, Stroke::new(2., TEAL));
            scene.arm_angle(
                p,
                [view(at), view(from), tip],
                Key::JointAngle(pair.clone()),
                &self.angle.degrees,
            );
        }
        let mut guides = BTreeSet::new();
        let mut sleeves = Vec::new();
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
            let grounded = guide.has(&d.ground);
            let slot = d.slot(guide);
            let slot_geometry = slot.as_ref().and_then(|slot| {
                let groups = if d.groups.is_empty() {
                    &self.review.groups
                } else {
                    &d.groups
                };
                let fixed = (view(slot.support.xy?), slot.fixed_link);
                let moving = (view(slot.pin.xy?), slot.moving_link);
                Some(if slot.on_link(groups) {
                    [moving, fixed]
                } else {
                    [fixed, moving]
                })
            });
            let theta = if grounded {
                angle.unwrap_or_default().to_radians()
            } else {
                self.review
                    .pose
                    .as_ref()
                    .and_then(|m| m.pairs.iter().find(|q| q.name.display() == guide.name))
                    .map_or(0., |q| q.state.fi.load_extended().to_display_f64())
            };
            let u = if self.review.pose.is_none()
                && let Some([(at, _), (other, _)]) = slot_geometry
                && at.distance(other) > 0.1
            {
                (at - other).normalized()
            } else {
                vec2(theta.cos() as f32, -theta.sin() as f32)
            };
            let n = vec2(-u.y, u.x);
            let a = view(xy);
            let pin = candidate.map_or(a, |(_, x)| view(x));
            let solved = self
                .review
                .scene
                .as_ref()
                .and_then(|s| s.nodes.iter().find(|q| q.name == guide.name));
            let center = solved.map_or_else(
                || slot_geometry.map_or_else(|| a + u * (pin - a).dot(u), |[(at, _), _]| at),
                |n| view(millimetres(n.position)),
            );
            let driver = candidate
                .filter(|(link, _)| self.tool == Tool::Drive && d.drivers.contains(link))
                .map(|(link, _)| d.motion_for(link, false));
            let movement = driver.as_ref().and_then(crate::analysis::Motion::reversed);
            let direction = if movement == Some(true) { -u } else { u };
            let arrow =
                (grounded && angle.is_some() && (self.tool != Tool::Drive || movement.is_some()))
                    .then(|| scene.arrow_start(rect, center, direction));
            if grounded
                && matches!(
                    self.tool,
                    Tool::Slider | Tool::Select | Tool::Drive | Tool::Slot
                )
                && let (Some((l, _)), Some(mouse)) = (candidate, mouse)
            {
                let delta = mouse - center;
                let (along, across) = (delta.dot(u).abs(), delta.dot(n));
                if (along <= 33. && across.abs() <= 19.)
                    || (along <= 64. && (across - 20.).abs() <= 8.)
                    || arrow.is_some_and(|start| {
                        let relative = mouse - start;
                        (-3. ..=43.).contains(&relative.dot(direction))
                            && relative.dot(n).abs() <= 6.
                    })
                {
                    scene.slider_hit = d
                        .pairs
                        .iter()
                        .position(|p| p.kind == PairKind::Revolute && p.has(l));
                }
            }
            if let Some([_, (base, bar)]) = slot_geometry {
                let along = (center - base).dot(u);
                if along.abs() > 0.1 {
                    let end = center + u * along.signum() * 48.;
                    let start = if solved.is_none() { base } else { center };
                    p.line_segment([start, end], Stroke::new(2.5, INK));
                    scene.bodies.push((start, end, bar.into()));
                    scene.line(start, end, 2.5);
                    if solved.is_none() && numbered.insert(bar.into()) {
                        scene.label(p, bar.into(), None, base.lerp(center, 0.5), n * 18., INK);
                    }
                }
            } else if solved.is_none() && center.distance(pin) > 3. {
                p.line_segment([center, pin], Stroke::new(3., INK));
                scene.line(center, pin, 3.);
            }
            let hovered = scene
                .slider_hit
                .is_some_and(|i| candidate.is_some_and(|(l, _)| d.pairs[i].has(l)));
            if let Some(arrow) = arrow {
                if dimensions
                    && let Some(reference) = self.review.point(d, &guide.name).map(view)
                    && reference.distance(center) > 48.
                {
                    p.line_segment([reference, center], Stroke::new(1., AXIS));
                    scene.line(reference, center, 1.);
                    if rect.contains(reference) {
                        p.circle_filled(reference, 2.5, MUTED);
                        scene.markers.push((reference, 2.5));
                        scene.block(reference, Vec2::splat(7.));
                        scene.label(
                            p,
                            format!("{}₁", guide.name),
                            None,
                            reference,
                            -n * 15. - u * 15.,
                            MUTED,
                        );
                    }
                }
                if driver.is_some() {
                    let end = arrow + direction * 38.;
                    symbols::arrow(p, arrow, end, Stroke::new(2.3, TEAL));
                    scene.line(arrow, end, 6.);
                } else {
                    scene.direction(p, arrow, u, if hovered { TEAL } else { INK });
                }
            }
            scene.carriage(
                p,
                center,
                u,
                grounded,
                if hovered || driver.is_some() {
                    TEAL
                } else {
                    INK
                },
            );
            let sleeve = self.review.pose.as_ref().and_then(|m| {
                let g = m.groups.iter().find(|g| {
                    g.kind == GroupKind::Dyad
                        && g.input_type == b'3'
                        && g.more
                            .is_some_and(|id| m.pairs[id.0].name.display() == guide.name)
                })?;
                Some(m.links[g.link_a.0].name.display())
            });
            let sleeve = sleeve.or_else(|| slot_geometry.map(|[(_, block), _]| block.to_owned()));
            if sleeve.is_some() {
                sleeves.push((center, u));
            }
            if let Some(l) = sleeve.as_ref().or_else(|| candidate.map(|(l, _)| l)) {
                scene
                    .bodies
                    .push((center - u * 29., center + u * 29., l.clone()));
                if (grounded || sleeve.is_some()) && numbered.insert(l.clone()) {
                    let label = scene.label(
                        p,
                        l.clone(),
                        None,
                        center + u * 23. - n * 16.,
                        -n * 14.,
                        INK,
                    );
                    label.alternate_anchors = vec![
                        center - u * 23. - n * 16.,
                        center - u * 30.,
                        center + u * 30.,
                    ];
                }
                if grounded && pin.distance(center) > 4. && dimensions {
                    let key = Key::Offset(l.clone());
                    let value = self.review.value(d, &key);
                    scene.label(
                        p,
                        format!("{} мм", value.map_or_else(|| "?".into(), short)),
                        Some(key),
                        center.lerp(pin, 0.5),
                        u * 56.,
                        if value.is_some() { TEAL } else { WARN },
                    );
                    scene.label(
                        p,
                        format!("{}₂", guide.name),
                        None,
                        center,
                        u * 42. - n * 14.,
                        MUTED,
                    );
                }
            }
            let edge = center + n * if grounded { 20. } else { 16. };
            if let Some([_, (base, _)]) = slot_geometry {
                let end = u * (center - base).dot(u).signum();
                let normal = n * u.x.signum();
                let label = scene.label(
                    p,
                    guide.name.clone(),
                    None,
                    center + end * 27. + normal * 16.,
                    end * 5. + normal * 19.,
                    INK,
                );
                label.alternate_anchors = vec![
                    center - end * 28. + normal * 16.,
                    center + end * 27. - normal * 16.,
                    center - end * 28. - normal * 16.,
                ];
            } else {
                scene.label(p, guide.name.clone(), None, edge, n * 23., INK);
            }
            if dimensions && grounded {
                let k = if angle.is_some() && n.x.abs() < 1e-6 {
                    Some(Key::Y(guide.name.clone()))
                } else if angle.is_some() && n.y.abs() < 1e-6 {
                    Some(Key::X(guide.name.clone()))
                } else {
                    None
                };
                if let Some(key) = k {
                    let value = self.review.value(d, &key);
                    if value.and_then(number) == Some(0.) {
                        continue;
                    }
                    let (anchor, offset) = scene
                        .dimension_line(
                            p,
                            rect,
                            center,
                            origin,
                            matches!(key, Key::Y(_)),
                            self.grid,
                        )
                        .map_or((center, -n * 50.), |mid| (mid, Vec2::ZERO));
                    scene.label(
                        p,
                        format!("{} мм", value.map_or_else(|| "?".into(), short)),
                        Some(key),
                        anchor,
                        offset,
                        if value.is_some() { TEAL } else { WARN },
                    );
                } else {
                    let text =
                        angle.map_or_else(|| "?°".into(), |x| format!("{}°", short(&decimal(x))));
                    let label = scene.label(
                        p,
                        text,
                        Some(angle_key),
                        edge + u * 48.,
                        -n * 30.,
                        if angle.is_some() { TEAL } else { WARN },
                    );
                    label.alternate_anchors.push(edge - u * 48.);
                }
            }
        }

        if let Some(aim) = aim
            && let Some(xy) = aim.pin.position(d)
        {
            let start = view(xy);
            let u = symbols::axis(aim.degrees);
            let n = vec2(-u.y, u.x);
            let offset = rotating
                .as_ref()
                .and_then(|(_, l)| self.review.value(d, &Key::Offset(l.clone())))
                .and_then(number)
                .unwrap_or_default();
            let offset = if rotating_pin
                .and_then(|i| self.axis_angle(i))
                .is_some_and(|angle| opposite_axis(angle, aim.degrees))
            {
                -offset
            } else {
                offset
            };
            let center = start - n * offset as f32 * self.camera.scale;
            let span = u * rect.size().length();
            scene.line(center - span, center + span, 1.5);
            p.extend(egui::Shape::dashed_line(
                &[center - span, center + span],
                Stroke::new(1.3, TEAL),
                9.,
                5.,
            ));
            let arrow = scene.arrow_start(rect, center, u);
            scene.carriage(p, center, u, true, TEAL);
            if matches!(aim.pin, SliderPin::New(_)) {
                p.circle(start, 7., Color32::WHITE, Stroke::new(2., TEAL));
            }
            if offset != 0. {
                p.line_segment([start, center], Stroke::new(2., TEAL));
                scene.line(start, center, 2.);
            }
            scene.direction(p, arrow, u, TEAL);
            if let Some(pt) = aim.target
                && self.direction.angle.trim().is_empty()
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
                let axis = sleeves
                    .iter()
                    .find(|(at, _)| at.distance(a) < 0.1)
                    .map(|(_, u)| *u);
                scene.support(p, a, axis);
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
            p.circle(a, PIN_RADIUS, Color32::WHITE, Stroke::new(2., color));
            scene.markers.push((a, PIN_RADIUS));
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
            let mut forces = Vec::new();
            for (index, q) in pose.pairs.iter().enumerate() {
                if q.kind == PairKind::Point
                    && d.bends.iter().any(|b| b.points[1] == q.name.display())
                {
                    continue;
                }
                let col = match q.kind {
                    PairKind::Point => TEAL,
                    PairKind::MassCenter => INK,
                    PairKind::ForcePoint => ORANGE,
                    _ => continue,
                };
                if let Some((_, owner)) = &rotating
                    && pose.points.iter().any(|pt| {
                        pt.pair.0 == index && pose.links[pt.owner.0].name.display() == *owner
                    })
                {
                    continue;
                }
                let xy = view(q.state.display_xy().map(|x| x * 1000.));
                if q.kind == PairKind::ForcePoint && !q.state.rx.is_zero() {
                    forces.push((
                        xy,
                        q.state.ry.load_extended().to_display_f64(),
                        q.name.display(),
                    ));
                } else {
                    scene.point(p, xy, col);
                    scene.label(p, q.name.display(), None, xy, vec2(15., 14.), col);
                }
            }
            for (at, angle, name) in forces {
                scene.force(p, rect, at, angle, name);
            }
        }
        if self.tool == Tool::Drive {
            for link in &d.drivers {
                if let Some((base, end)) = self.review.driver_pair(d, link)
                    && base.kind == PairKind::Revolute
                    && let (Some(a), Some(b)) = (base.xy, end.xy)
                    && let Some(reversed) = d.motion_for(link, true).reversed()
                {
                    scene.rotation(p, view(a), bearing(a, b), reversed);
                }
            }
        }
        let clip = rect.shrink(5.);
        if let Some((key, bounds)) = &self.inline {
            scene.labels.retain(|l| l.key.as_ref() != Some(key));
            scene.block(bounds.center(), vec2(bounds.width().max(88.), 26.));
        }
        scene.scale_bar(p, rect, pixels, step);
        scene
            .labels
            .retain(|l| clip.expand(12.).contains(l.request.anchor));
        let reqs = scene
            .labels
            .iter()
            .map(|l| scene.label_request(l))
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
            if let Some(k) = &l.key {
                let active = mouse.is_some_and(|x| r.contains(x))
                    || self.selected == Some(Selected::Parameter(k.clone()));
                p.rect_filled(r, 2., if active { PALE } else { Color32::WHITE });
                scene.hits.push((r, k.clone()));
            }
            if let Some(line) = place.leader {
                symbols::leader(p, line, Stroke::new(1., MUTED));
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
fn empty_hint(p: &Painter, rect: Rect, empty: bool, tool: Tool) {
    let c = rect.center();
    if empty {
        for dir in [Vec2::X, Vec2::Y] {
            p.line_segment([c - dir * 18., c + dir * 18.], Stroke::new(1.3, TEAL));
        }
        p.circle_stroke(c, 7., Stroke::new(2., TEAL));
        p.text(
            c + vec2(0., 41.),
            Align2::CENTER_CENTER,
            if tool == Tool::Slider {
                "Укажите положение ползуна"
            } else {
                "Укажите положение опоры O"
            },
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
