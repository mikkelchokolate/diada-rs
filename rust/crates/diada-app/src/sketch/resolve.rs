//! Infer data that follow from the givens alone. Sketch positions are reserved
//! for picking an assembly, never used as measurements by this pass.
use super::joint_angle::{Bend, JointAngle, deflection};
use super::{compile::Review, model::*};
use diada_core::{Mechanism, PairKind};
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub struct Choice {
    pub name: String,
    pub points: [XY; 2],
}
impl Choice {
    pub fn key(&self) -> Key {
        Key::Choice(self.name.clone())
    }
}

pub fn blank(s: &str) -> bool {
    matches!(s.trim(), "" | "?")
}

#[derive(Clone)]
struct Segment {
    a: String,
    b: String,
    length: Key,
    angle: Key,
    relative_to: Option<Key>,
}
struct Guide {
    pin: String,
    base: String,
    link: String,
    input: bool,
}
pub(super) fn primary<'a>(d: &'a Draft, l: &str, m: Option<&Mechanism>) -> Vec<&'a Joint> {
    if let Some(model) = m
        && let Some(link) = model.links.iter().find(|q| q.name.display() == l)
    {
        return link
            .pairs
            .into_iter()
            .flatten()
            .filter_map(|i| d.pairs.get(i.0))
            .collect();
    }
    let mut ends = d
        .pairs
        .iter()
        .filter(|p| p.has(l))
        .take(2)
        .collect::<Vec<_>>();
    if d.drivers.iter().any(|id| id == l) && ends.len() == 2 && ends[1].has(&d.ground) {
        ends.swap(0, 1)
    }
    ends
}
fn relations(d: &Draft, m: Option<&Mechanism>) -> (Vec<Segment>, Vec<Guide>) {
    let mut rods = Vec::new();
    let mut guides = Vec::new();
    for l in d.links() {
        let ends = primary(d, &l, m);
        let [a, b] = ends.as_slice() else { continue };
        let input = d.drivers.contains(&l);
        match (a.kind, b.kind) {
            (PairKind::Revolute, PairKind::Revolute) => {
                let angle = if input {
                    Key::Start(l.clone(), true)
                } else {
                    Key::Heading(l.clone())
                };
                rods.push(Segment {
                    a: a.name.clone(),
                    b: b.name.clone(),
                    length: Key::Length(l.clone()),
                    angle: angle.clone(),
                    relative_to: None,
                });
                for p in d.pairs.iter().filter(|p| {
                    p.has(&l)
                        && p.kind == PairKind::Revolute
                        && p.name != a.name
                        && p.name != b.name
                }) {
                    rods.push(Segment {
                        a: a.name.clone(),
                        b: p.name.clone(),
                        length: Key::Radius(l.clone(), p.name.clone()),
                        angle: Key::Angle(l.clone(), p.name.clone()),
                        relative_to: Some(angle.clone()),
                    });
                }
            }
            (PairKind::Prismatic, PairKind::Revolute)
            | (PairKind::Revolute, PairKind::Prismatic) => {
                let (pin, guide) = if a.kind == PairKind::Revolute {
                    (a, b)
                } else {
                    (b, a)
                };
                if guide.has(&d.ground) {
                    guides.push(Guide {
                        pin: pin.name.clone(),
                        base: guide.name.clone(),
                        link: l,
                        input,
                    });
                }
            }
            _ => {}
        }
    }
    for bend in &d.bends {
        for i in 0..2 {
            rods.push(Segment {
                a: bend.points[i].clone(),
                b: bend.points[i + 1].clone(),
                length: bend.length(i),
                angle: bend.heading(i),
                relative_to: None,
            });
        }
    }
    (rods, guides)
}
struct Facts<'a> {
    known: BTreeMap<Key, f64>,
    review: &'a mut Review,
    draft: &'a Draft,
}
fn xy_keys(name: &str) -> [Key; 2] {
    [Key::X(name.into()), Key::Y(name.into())]
}
fn equivalent(k: &Key, a: f64, b: f64) -> bool {
    let delta = if k.unit() == "°" {
        (a - b + 180.).rem_euclid(360.) - 180.
    } else {
        a - b
    };
    delta.abs() <= 1e-5 + 1e-9 * a.abs().max(b.abs())
}
impl Facts<'_> {
    fn get(&self, k: &Key) -> Option<f64> {
        self.known.get(k).copied()
    }
    fn put(&mut self, k: &Key, n: f64) {
        if !n.is_finite() {
            return;
        }
        if let Some(old) = self.get(k) {
            if !equivalent(k, old, n)
                && !self
                    .review
                    .errors
                    .iter()
                    .any(|(e, _)| e.as_ref() == Some(k))
            {
                self.review.errors.push((
                    Some(k.clone()),
                    format!(
                        "{} — задано {}, по остальным данным {} {}.",
                        k.label(self.draft),
                        decimal(old),
                        decimal(n),
                        k.unit()
                    ),
                ));
            }
        } else {
            self.known.insert(k.clone(), n);
            self.review.derived.insert(k.clone(), decimal(n));
        }
    }
    fn diff(&self, a: &Key, b: &Key) -> Option<f64> {
        Some(self.get(b)? - self.get(a)?)
    }
    fn delta(&mut self, a: &Key, b: &Key, n: f64) {
        if let Some(x) = self.get(a) {
            self.put(b, x + n)
        } else if let Some(y) = self.get(b) {
            self.put(a, y - n)
        }
    }
    fn rod(&mut self, s: &Segment) {
        let a = xy_keys(&s.a);
        let b = xy_keys(&s.b);
        let dx = self.diff(&a[0], &b[0]);
        let dy = self.diff(&a[1], &b[1]);
        let reference = s.relative_to.as_ref().map_or(Some(0.), |r| self.get(r));
        if let (Some(x), Some(y)) = (dx, dy) {
            self.put(&s.length, x.hypot(y));
            if x.hypot(y) > 1e-9 {
                let theta = bearing([0., 0.], [x, y]);
                if let Some(r) = reference {
                    self.put(&s.angle, (theta - r).rem_euclid(360.))
                } else if let (Some(r), Some(v)) = (&s.relative_to, self.get(&s.angle)) {
                    self.put(r, (theta - v).rem_euclid(360.))
                }
            }
            return;
        }
        let Some(angle) = self
            .get(&s.angle)
            .zip(reference)
            .map(|(a, b)| (a + b).to_radians())
        else {
            return;
        };
        let dir = [angle.cos(), angle.sin()];
        for (i, d) in [dx, dy].into_iter().enumerate() {
            if dir[i].abs() < 1e-10 {
                self.delta(&a[i], &b[i], 0.);
            } else if let Some(x) = d {
                self.put(&s.length, x / dir[i]);
            }
        }
        if let Some(len) = self.get(&s.length) {
            for i in 0..2 {
                self.delta(&a[i], &b[i], len * dir[i]);
            }
        }
    }
    fn relate_angles(&mut self, a: &Key, b: &Key, turn: f64) {
        if let Some(angle) = self.get(a) {
            self.put(b, (angle + turn).rem_euclid(360.));
        } else if let Some(angle) = self.get(b) {
            self.put(a, (angle - turn).rem_euclid(360.));
        }
    }
    fn bend(&mut self, bend: &Bend, rods: &[Segment]) {
        let Some(chord) = rods
            .iter()
            .find(|r| r.length == Key::Length(bend.link.clone()))
        else {
            return;
        };
        let [a, b, c] = &bend.points;
        let reversed = chord.a == *c;
        if !((chord.a == *a && chord.b == *c) || (reversed && chord.b == *a)) {
            self.review.errors.push((
                None,
                format!("Проверьте концы {a} и {c} звена {}.", bend.link),
            ));
            return;
        }
        let Some(angle) = self.get(&bend.angle()) else {
            return;
        };
        let turn = deflection(angle, bend.clockwise);
        self.relate_angles(&bend.heading(0), &bend.heading(1), turn);
        let (Some(left), Some(right)) = (self.get(&bend.length(0)), self.get(&bend.length(1)))
        else {
            return;
        };
        let (s, c) = turn.to_radians().sin_cos();
        let dx = left + right * c;
        let dy = right * s;
        let length = dx.hypot(dy);
        if length < 1e-8 {
            self.review.errors.push((
                Some(bend.angle()),
                "Концы звена совпадают. Измените угол или длину плеча.".into(),
            ));
            return;
        }
        let offset = dy.atan2(dx).to_degrees();
        self.put(&chord.length, length);
        self.put(
            &Key::Radius(bend.link.clone(), b.clone()),
            if reversed { right } else { left },
        );
        self.put(
            &Key::Angle(bend.link.clone(), b.clone()),
            if reversed { turn - offset } else { -offset },
        );
        self.relate_angles(
            &bend.heading(0),
            &chord.angle,
            offset + if reversed { 180. } else { 0. },
        );
    }
    fn joint_angle(
        &mut self,
        pair: &JointAngle,
        rods: &[Segment],
    ) -> Option<(String, String, f64)> {
        let [a, b, c] = pair.points(self.draft)?;
        let rod = |l: &str| {
            rods.iter()
                .find(|r| matches!(&r.length,Key::Length(x) if x==l))
        };
        let left = rod(&pair.links[0])?;
        let right = rod(&pair.links[1])?;
        let degrees = self.get(&Key::JointAngle(pair.clone()))?;
        let turn = deflection(degrees, pair.clockwise);
        let first = if left.a == a { 0. } else { 180. };
        let second = if right.a == b { 0. } else { 180. };
        self.relate_angles(&left.angle, &right.angle, turn + second - first);
        let x = self.get(&left.length)?;
        let y = self.get(&right.length)?;
        let (s, cos) = turn.to_radians().sin_cos();
        let diagonal = (x + y * cos).hypot(y * s);
        if let (Some(o), Some(end)) = (self.position(&a), self.position(&c))
            && distance(o, end) > 1e-8
        {
            let heading = bearing(o, end) - (y * s).atan2(x + y * cos).to_degrees() + first;
            self.put(&left.angle, heading.rem_euclid(360.));
        }
        Some((a, c, diagonal))
    }
    fn projection(&mut self, a: &[Key; 2], b: &[Key; 2], v: XY, k: &Key) {
        let [x, y] = [self.diff(&a[0], &b[0]), self.diff(&a[1], &b[1])];
        let term = |factor: f64, d: Option<f64>| {
            if factor.abs() < 1e-10 {
                Some(0.)
            } else {
                d.map(|n| n * factor)
            }
        };
        let dx = term(v[0], x);
        let dy = term(v[1], y);
        if let (Some(s), Some(t)) = (dx, dy) {
            self.put(k, s + t);
        } else if let Some(length) = self.get(k) {
            if let Some(t) = dy
                && v[0].abs() >= 1e-10
            {
                self.delta(&a[0], &b[0], (length - t) / v[0]);
            }
            if let Some(s) = dx
                && v[1].abs() >= 1e-10
            {
                self.delta(&a[1], &b[1], (length - s) / v[1]);
            }
        }
    }
    fn guide(&mut self, g: &Guide) {
        let p = xy_keys(&g.pin);
        let q = xy_keys(&g.base);
        let offset = Key::Offset(g.link.clone());
        let phi = Key::Guide(g.base.clone());
        let start = Key::Start(g.link.clone(), false);
        if self.get(&phi).is_none()
            && self.get(&offset) == Some(0.)
            && let (Some(dx), Some(dy)) = (self.diff(&q[0], &p[0]), self.diff(&q[1], &p[1]))
            && dx.hypot(dy) > 1e-9
        {
            self.put(&phi, bearing([0., 0.], [dx, dy]));
        }
        let Some(t) = self.get(&phi).map(f64::to_radians) else {
            return;
        };
        let u = [t.cos(), t.sin()];
        let n = [t.sin(), -t.cos()];
        self.projection(&q, &p, n, &offset);
        if g.input {
            self.projection(&q, &p, u, &start);
            if let (Some(s), Some(h)) = (self.get(&start), self.get(&offset)) {
                for i in 0..2 {
                    self.delta(&q[i], &p[i], s * u[i] + h * n[i]);
                }
            }
        }
    }
}
impl Review {
    pub fn driver_pair<'a>(&self, d: &'a Draft, l: &str) -> Option<(&'a Joint, &'a Joint)> {
        let ends = primary(d, l, self.pose.as_ref());
        let [a, b] = ends.as_slice() else { return None };
        let fixed = |joint: &Joint| {
            d.pairs
                .iter()
                .any(|p| p.name == joint.name && p.has(&d.ground))
        };
        match (fixed(a), fixed(b)) {
            (true, _) => Some((a, b)),
            (false, true) => Some((b, a)),
            (false, false) => None,
        }
    }

    pub fn change_driver(&self, d: &mut Draft, l: &str) {
        if self.pose.is_none() {
            return;
        }
        let Some((base, other)) = self.driver_pair(d, l) else {
            return;
        };
        let (Some(a), Some(b)) = (base.xy, other.xy) else {
            return;
        };
        let (key, value) = match (base.kind, other.kind) {
            (PairKind::Revolute, PairKind::Revolute) => (Key::Start(l.into(), true), bearing(a, b)),
            (PairKind::Prismatic, PairKind::Revolute) => {
                let Some(t) = self
                    .value(d, &Key::Guide(base.name.clone()))
                    .and_then(number)
                    .map(f64::to_radians)
                else {
                    return;
                };
                (
                    Key::Start(l.into(), false),
                    dot([b[0] - a[0], b[1] - a[1]], [t.cos(), t.sin()]),
                )
            }
            _ => return,
        };
        d.values.insert(key, decimal(value));
    }
    pub fn pending_choice(&self, d: &Draft, name: &str) -> Option<&Choice> {
        self.choices
            .iter()
            .find(|c| c.name == name && !d.values.contains_key(&c.key()))
    }
    pub fn infer(&mut self, d: &Draft, m: Option<&Mechanism>) {
        let (rods, guides) = relations(d, m);
        let mut known = BTreeMap::new();
        for (k, v) in &d.values {
            if blank(v) || matches!(k, Key::Branch(..) | Key::Choice(_)) {
                continue;
            }
            if let Some(n) = number(v) {
                if matches!(k, Key::JointAngle(_) | Key::Bend(_)) && !(0. ..=180.).contains(&n) {
                    self.errors
                        .push((Some(k.clone()), "Введите угол от 0° до 180°.".into()));
                    continue;
                }
                if matches!(k, Key::Arm(..)) && n <= 0. {
                    self.errors.push((
                        Some(k.clone()),
                        "Длина плеча должна быть больше нуля.".into(),
                    ));
                    continue;
                }
                known.insert(k.clone(), n);
            } else if matches!(
                k,
                Key::X(_)
                    | Key::Y(_)
                    | Key::Heading(_)
                    | Key::JointAngle(_)
                    | Key::Bend(_)
                    | Key::Arm(..)
                    | Key::ArmHeading(..)
            ) {
                self.errors.push((
                    Some(k.clone()),
                    format!("{} — введите число или очистите поле.", k.label(d)),
                ));
            }
        }
        for r in &rods {
            if let Key::Heading(_) = &r.angle {
                self.headings
                    .push((r.angle.clone(), format!("{}{}", r.a, r.b)));
            }
        }
        let pairs = d
            .values
            .keys()
            .filter_map(|k| match k {
                Key::JointAngle(pair) => Some(pair),
                _ => None,
            })
            .collect::<Vec<_>>();
        for pair in &pairs {
            if pair.points(d).is_none() {
                self.errors.push((
                    Some(Key::JointAngle((*pair).clone())),
                    "Выбранные звенья больше не соединены. Уберите угол или восстановите шарнир."
                        .into(),
                ));
            }
        }
        let mut f = Facts {
            known,
            review: self,
            draft: d,
        };
        loop {
            let count = f.known.len();
            for bend in &d.bends {
                f.bend(bend, &rods);
            }
            let diagonals = pairs
                .iter()
                .filter_map(|pair| f.joint_angle(pair, &rods))
                .collect::<Vec<_>>();
            for s in &guides {
                f.guide(s)
            }
            for s in &rods {
                f.rod(s)
            }
            if count != f.known.len() {
                continue;
            }
            let mut possible = Vec::new();
            for p in d.pairs.iter().filter(|p| p.kind == PairKind::Revolute) {
                if f.get(&Key::X(p.name.clone())).is_some()
                    && f.get(&Key::Y(p.name.clone())).is_some()
                {
                    continue;
                }
                if let Some(choice) = f.locate(&p.name, &rods, &guides, &diagonals) {
                    if d.values.contains_key(&choice.key()) {
                        f.review.choices.push(choice);
                    } else {
                        possible.push(choice);
                    }
                }
            }
            if count == f.known.len() {
                f.review.choices.extend(possible);
                break;
            }
        }
    }
    pub fn check_pose(&mut self, d: &Draft, pose: &Mechanism) {
        let (segs, _) = relations(d, Some(pose));
        let mut positions = BTreeMap::new();
        let mut display = |k: Key, n: f64| {
            if let Some(expected) = d.values.get(&k).and_then(|s| number(s)) {
                // Legacy angle constants are rounded. Only compare the user's
                // redundant constraints, not lengths reconstructed from a pose.
                let delta = if k.unit() == "°" {
                    (n - expected + 180.).rem_euclid(360.) - 180.
                } else {
                    n - expected
                };
                if delta.abs() > 0.001 + 2e-6 * expected.abs() {
                    self.errors.push((
                        Some(k.clone()),
                        format!(
                            "{} — задано {}, в этой сборке {} {}.",
                            k.label(d),
                            decimal(expected),
                            decimal(n),
                            k.unit()
                        ),
                    ));
                }
            } else {
                self.derived.entry(k).or_insert_with(|| decimal(n));
            }
        };
        for p in pose.pairs.iter().filter(|p| p.kind == PairKind::Revolute) {
            let [x, y] = p.state.display_xy().map(|n| n * 1000.);
            positions.insert(p.name.display(), [x, y]);
            display(Key::X(p.name.display()), x);
            display(Key::Y(p.name.display()), y);
        }
        for r in &segs {
            if matches!(r.angle, Key::Heading(_))
                && let (Some(a), Some(b)) = (positions.get(&r.a), positions.get(&r.b))
            {
                display(r.angle.clone(), bearing(*a, *b));
            }
        }
    }
    pub fn use_sketch(&self, d: &mut Draft) {
        let (rods, guides) = relations(d, self.ready.as_ref().map(|doc| &doc.mechanism));
        let missing =
            |k: &Key| d.values.get(k).is_none_or(|s| blank(s)) && !self.derived.contains_key(k);
        let mut add = Vec::new();
        for p in &d.pairs {
            if p.has(&d.ground)
                && let Some(xy) = p.xy
            {
                for (key, n) in xy_keys(&p.name).into_iter().zip(xy) {
                    if missing(&key) {
                        add.push((key, decimal(n)))
                    }
                }
            }
        }
        for bend in &d.bends {
            if missing(&bend.angle())
                && let [Some(a), Some(b), Some(c)] = bend.points.each_ref().map(|name| d.xy(name))
            {
                let angle = (bearing(b, c) - bearing(b, a) + 180.).rem_euclid(360.) - 180.;
                add.push((bend.angle(), decimal(angle.abs())));
            }
        }
        for seg in &rods {
            if matches!(&seg.length, Key::Length(link) if d.bend(link).is_some()) {
                continue;
            }
            let (Some(a), Some(b)) = (d.xy(&seg.a), d.xy(&seg.b)) else {
                continue;
            };
            if missing(&seg.length) {
                add.push((seg.length.clone(), decimal(distance(a, b))))
            }
            if !missing(&seg.angle) {
                continue;
            }
            if matches!(seg.angle, Key::Start(..) | Key::ArmHeading(_, 0)) {
                add.push((seg.angle.clone(), decimal(bearing(a, b))))
            }
            if let Some(reference) = &seg.relative_to
                && let Some(primary) = rods.iter().find(|r| &r.angle == reference)
                && let (Some(x), Some(y)) = (d.xy(&primary.a), d.xy(&primary.b))
            {
                let angle = (bearing(a, b) - bearing(x, y) + 180.).rem_euclid(360.) - 180.;
                add.push((seg.angle.clone(), decimal(angle)));
            }
        }
        for g in guides {
            let (Some(a), Some(b)) = (d.xy(&g.base), d.xy(&g.pin)) else {
                continue;
            };
            let key = Key::Guide(g.base);
            let angle = self
                .value(d, &key)
                .and_then(number)
                .unwrap_or_else(|| bearing(a, b));
            if missing(&key) && distance(a, b) > 1e-8 {
                add.push((key, decimal(angle)))
            }
            let (sin, cos) = angle.to_radians().sin_cos();
            let diff = [b[0] - a[0], b[1] - a[1]];
            for (k, v) in [
                (Key::Start(g.link.clone(), false), [cos, sin]),
                (Key::Offset(g.link), [sin, -cos]),
            ] {
                if (g.input || matches!(k, Key::Offset(_))) && missing(&k) {
                    add.push((k, decimal(dot(diff, v))))
                }
            }
        }
        d.values.extend(add);
    }
}

#[derive(Clone, Copy)]
enum Locus {
    Line { normal: XY, rhs: f64 },
    Circle { center: XY, radius: f64 },
}
fn dot(a: XY, b: XY) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
fn along(a: XY, b: XY, s: f64) -> XY {
    [a[0] + b[0] * s, a[1] + b[1] * s]
}
impl Locus {
    fn contains(self, pt: XY) -> bool {
        match self {
            Self::Line { normal, rhs } => (dot(normal, pt) - rhs).abs() <= 1e-5,
            Self::Circle { center, radius } => (distance(center, pt) - radius).abs() <= 1e-5,
        }
    }
    // None means the two constraints are dependent, an empty vector is a contradiction.
    fn cross(self, other: Self) -> Option<Vec<XY>> {
        use Locus::*;
        match (self, other) {
            (Line { normal: a, rhs: s }, Line { normal: b, rhs: t }) => {
                let det = a[0] * b[1] - a[1] * b[0];
                if det.abs() < 1e-10 {
                    return ((s - dot(a, b) * t).abs() > 1e-5).then(Vec::new);
                }
                Some(vec![[
                    (s * b[1] - a[1] * t) / det,
                    (a[0] * t - s * b[0]) / det,
                ]])
            }
            (
                Circle {
                    center: a,
                    radius: r,
                },
                Circle {
                    center: b,
                    radius: s,
                },
            ) => {
                let d = distance(a, b);
                if d < 1e-9 {
                    return ((r - s).abs() > 1e-5).then(Vec::new);
                }
                let normal = [(b[0] - a[0]) / d, (b[1] - a[1]) / d];
                let rhs = dot(normal, a) + (r * r - s * s + d * d) / (2. * d);
                self.cross(Line { normal, rhs })
            }
            (Line { normal, rhs }, Circle { center, radius })
            | (Circle { center, radius }, Line { normal, rhs }) => {
                let offset = rhs - dot(center, normal);
                if offset.abs() > radius + 1e-6 {
                    return Some(Vec::new());
                }
                let foot = along(center, normal, offset);
                let tangent = [-normal[1], normal[0]];
                let span = (radius.powi(2) - offset.powi(2)).max(0.).sqrt();
                if span < 1e-6 {
                    return Some(vec![foot]);
                }
                Some(vec![
                    along(foot, tangent, span),
                    along(foot, tangent, -span),
                ])
            }
        }
    }
}

impl Facts<'_> {
    fn position(&self, s: &str) -> Option<XY> {
        let [x, y] = xy_keys(s);
        Some([self.get(&x)?, self.get(&y)?])
    }
    fn locate(
        &mut self,
        name: &str,
        rods: &[Segment],
        guides: &[Guide],
        diagonals: &[(String, String, f64)],
    ) -> Option<Choice> {
        use Locus::*;
        let [x, y] = xy_keys(name);
        let mut loci = Vec::new();
        if let Some(rhs) = self.get(&x) {
            loci.push(Line {
                normal: [1., 0.],
                rhs,
            });
        }
        if let Some(rhs) = self.get(&y) {
            loci.push(Line {
                normal: [0., 1.],
                rhs,
            });
        }
        for (a, b, radius) in diagonals {
            let other = if a == name {
                b
            } else if b == name {
                a
            } else {
                continue;
            };
            if let Some(center) = self.position(other) {
                loci.push(Circle {
                    center,
                    radius: *radius,
                });
            }
        }
        for rod in rods {
            let from = if rod.a == name {
                &rod.b
            } else if rod.b == name {
                &rod.a
            } else {
                continue;
            };
            let Some(center) = self.position(from) else {
                continue;
            };
            if let Some(radius) = self.get(&rod.length).filter(|v| *v > 0.) {
                loci.push(Circle { center, radius });
            }
            if let Some(angle) = self.get(&rod.angle)
                && rod.relative_to.is_none()
            {
                let t = angle.to_radians();
                let normal = [-t.sin(), t.cos()];
                loci.push(Line {
                    normal,
                    rhs: dot(normal, center),
                });
            }
        }
        for g in guides.iter().filter(|g| g.pin == name) {
            if let (Some(a), Some(offset), Some(phi)) = (
                self.position(&g.base),
                self.get(&Key::Offset(g.link.clone())),
                self.get(&Key::Guide(g.base.clone())),
            ) {
                let t = phi.to_radians();
                let normal = [t.sin(), -t.cos()];
                loci.push(Line {
                    normal,
                    rhs: dot(normal, a) + offset,
                });
            }
        }
        let first = loci.first()?;
        let mut candidates = loci.iter().skip(1).find_map(|other| first.cross(*other))?;
        candidates.retain(|p| loci.iter().all(|l| l.contains(*p)));
        match candidates.as_slice() {
            [pt] => {
                self.put(&x, pt[0]);
                self.put(&y, pt[1]);
                None
            }
            [a, b] => {
                let choice = Choice {
                    name: name.into(),
                    points: [*a, *b],
                };
                if let Some(slot) = self.draft.values.get(&choice.key()) {
                    let pt = choice.points[usize::from(slot == "2")];
                    self.put(&x, pt[0]);
                    self.put(&y, pt[1]);
                }
                Some(choice)
            }
            _ => {
                if !self
                    .review
                    .errors
                    .iter()
                    .any(|(key, _)| key.as_ref() == Some(&x))
                {
                    self.review.errors.push((
                        Some(x),
                        format!("Для {name} нет пересечения. Проверьте длины и координаты."),
                    ));
                }
                None
            }
        }
    }
}
