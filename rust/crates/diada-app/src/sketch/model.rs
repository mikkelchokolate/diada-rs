//! The drawing can be incomplete. Only a complete, replayed journal ever
//! replaces a workbench document. Names survive arena reordering as rows move.
use super::joint_angle::{Bend, JointAngle};
use diada_core::{Mechanism, PairKind};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub type XY = [f64; 2];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Joint {
    pub name: String,
    #[serde(with = "super::project::Kind")]
    pub kind: PairKind,
    pub links: [String; 2],
    pub xy: Option<XY>,
}
impl Joint {
    pub fn new(name: &str, a: &str, b: &str, xy: Option<XY>) -> Self {
        Self {
            name: name.into(),
            kind: PairKind::Revolute,
            links: [a.into(), b.into()],
            xy,
        }
    }
    pub fn loose(&self) -> bool {
        self.links.iter().any(String::is_empty)
    }
    pub fn has(&self, link: &str) -> bool {
        !link.is_empty() && self.links.iter().any(|l| l == link)
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Extra {
    pub name: String,
    pub owner: String,
    #[serde(with = "super::project::Kind")]
    pub kind: PairKind,
}
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Key {
    X(String),
    Y(String),
    Guide(String),
    Length(String),
    Offset(String),
    Between(String),
    Start(String, bool),
    Heading(String),
    JointAngle(JointAngle),
    Arm(String, usize),
    ArmHeading(String, usize),
    Bend(String),
    Branch(String, String),
    Choice(String),
    Radius(String, String),
    Angle(String, String),
    Mass(String),
    Inertia(String),
    Force(String),
    Direction(String),
    Moment(String),
}
impl Key {
    pub fn unit(&self) -> &'static str {
        use Key::*;
        match self {
            X(_) | Y(_) | Length(_) | Offset(_) | Radius(..) | Start(_, false) | Arm(..) => "мм",
            Guide(_)
            | Angle(..)
            | Between(_)
            | Direction(_)
            | Start(_, true)
            | Heading(_)
            | JointAngle(_)
            | ArmHeading(..)
            | Bend(_) => "°",
            Mass(_) => "кг",
            Inertia(_) => "кг·м²",
            Force(_) => "Н",
            Moment(_) => "Н·м",
            Branch(..) | Choice(_) => "",
        }
    }
    pub fn label(&self, d: &Draft) -> String {
        use Key::*;
        match self {
            X(p) => format!("{p} · X"),
            Y(p) => format!("{p} · Y"),
            Guide(p) => format!("{p} · угол от X"),
            Length(l) => {
                let mut names = d.pairs.iter().filter(|p| p.has(l)).map(|p| p.name.as_str());
                match (names.next(), names.next(), names.next()) {
                    (Some(a), Some(b), None) => format!("{a}{b} · звено {l}"),
                    _ => format!("Длина звена {l}"),
                }
            }
            Offset(l) => {
                let pair = |kind| d.pairs.iter().find(|p| p.has(l) && p.kind == kind);
                match (pair(PairKind::Revolute), pair(PairKind::Prismatic)) {
                    (Some(pin), Some(axis)) => {
                        format!("Смещение {} от оси {}", pin.name, axis.name)
                    }
                    _ => format!("Смещение на звене {l}"),
                }
            }
            Between(l) => format!("Угол направляющих {l}"),
            Start(l, true) => format!("Начальный угол {l}"),
            Start(l, false) => format!("Начальный ход {l}"),
            Heading(l) => format!("Угол звена {l}"),
            JointAngle(pair) => pair.label(d),
            Arm(l, i) | ArmHeading(l, i) => {
                let part = d.bend(l).map_or_else(|| l.clone(), |b| b.arm_name(*i));
                let kind = if matches!(self, Arm(..)) {
                    "Длина"
                } else {
                    "Угол"
                };
                format!("{kind} {part}")
            }
            Bend(l) => d
                .bend(l)
                .map_or_else(|| format!("Изгиб звена {l}"), |b| b.label()),
            Branch(a, b) => format!("Сборка {a}–{b}"),
            Choice(p) => format!("Положение {p}"),
            Radius(l, p) => format!("{p} · расстояние на {l}"),
            Angle(l, p) => format!("{p} · угол на {l}"),
            Mass(l) => format!("Масса звена {l}"),
            Inertia(l) => format!("Инерция звена {l}"),
            Force(p) => format!("{p} · сила"),
            Direction(p) => format!("{p} · угол силы"),
            Moment(l) => format!("Момент на звене {l}"),
        }
    }
    pub fn load(&self, d: &Draft) -> bool {
        use Key::*;
        match self {
            Mass(_) | Inertia(_) | Force(_) | Direction(_) | Moment(_) => true,
            Radius(_, name) | Angle(_, name) => d
                .extras
                .iter()
                .any(|e| &e.name == name && e.kind != PairKind::Point),
            _ => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Draft {
    pub pairs: Vec<Joint>,
    pub ground: String,
    pub drivers: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub motion: BTreeMap<String, crate::analysis::Motion>,
    #[serde(default = "default_positions")]
    pub positions: usize,
    pub groups: Vec<[String; 2]>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bends: Vec<Bend>,
    #[serde(with = "super::project::values")]
    pub values: BTreeMap<Key, String>,
    pub forces: bool,
    pub extras: Vec<Extra>,
}
fn default_positions() -> usize {
    12
}
impl Default for Draft {
    fn default() -> Self {
        Self {
            pairs: Vec::new(),
            ground: "0".into(),
            drivers: vec!["1".into()],
            motion: BTreeMap::new(),
            positions: default_positions(),
            groups: Vec::new(),
            bends: Vec::new(),
            values: BTreeMap::new(),
            forces: false,
            extras: Vec::new(),
        }
    }
}
pub fn decimal(x: f64) -> String {
    crate::ui_numbers::compact(&format!("{x:.6}"))
}
pub fn short(raw: &str) -> String {
    number(raw)
        .map(|x| crate::ui_numbers::compact(&format!("{x:.3}")).replace('.', ","))
        .unwrap_or_else(|| raw.to_string())
}
pub fn normalize_number(raw: &str) -> String {
    raw.trim().replace(',', ".").replace('−', "-")
}
pub fn number(raw: &str) -> Option<f64> {
    normalize_number(raw)
        .parse::<f64>()
        .ok()
        .filter(|x| x.abs() <= 1e30)
}
pub fn distance(a: XY, b: XY) -> f64 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}
pub fn bearing(a: XY, b: XY) -> f64 {
    (b[1] - a[1])
        .atan2(b[0] - a[0])
        .to_degrees()
        .rem_euclid(360.0)
}
pub fn reversed_angle(degrees: f64) -> f64 {
    degrees.rem_euclid(360.) - 180.
}
pub fn opposite_axis(a: f64, b: f64) -> bool {
    reversed_angle(b - a).abs() < 1e-8
}
impl Draft {
    pub fn edit_value(&mut self, k: &Key, text: &str) {
        if super::resolve::blank(text) {
            if matches!(k, Key::Moment(_)) {
                self.values.insert(k.clone(), String::new());
            } else {
                self.values.remove(k);
            }
        } else {
            self.values.insert(k.clone(), text.to_owned());
        }
    }
    pub fn rename_point(&mut self, old: &str, new: &str) {
        if old == new
            || self.pairs.iter().any(|p| p.name == old)
            || self.extras.iter().any(|p| p.name == old)
        {
            return;
        }
        let merging = self.pairs.iter().filter(|p| p.name == new).count()
            + self.extras.iter().filter(|p| p.name == new).count()
            > 1;
        for bend in &mut self.bends {
            for name in &mut bend.points {
                if name == old {
                    *name = new.to_owned();
                }
            }
        }
        let changed = std::mem::take(&mut self.values);
        for (mut key, value) in changed {
            use Key::*;
            match &mut key {
                X(p)
                | Y(p)
                | Guide(p)
                | Choice(p)
                | Radius(_, p)
                | Angle(_, p)
                | Force(p)
                | Direction(p)
                    if p == old =>
                {
                    if merging {
                        continue;
                    }
                    *p = new.to_owned();
                }
                _ => {}
            }
            self.values.insert(key, value);
        }
    }
    pub fn prune_values(&mut self) {
        let links = self.links();
        self.bends.retain(|b| links.contains(&b.link));
        self.motion.retain(|name, _| links.contains(name));
        let point = |s: &String| {
            self.pairs.iter().any(|p| p.name == *s) || self.extras.iter().any(|p| p.name == *s)
        };
        self.values.retain(|key, _| {
            use Key::*;
            match key {
                X(p) | Y(p) | Guide(p) | Choice(p) | Force(p) | Direction(p) => point(p),
                Radius(l, p) | Angle(l, p) => point(p) && links.contains(l),
                JointAngle(pair) => pair.links.iter().all(|l| links.contains(l)),
                Arm(l, _) | ArmHeading(l, _) | Bend(l) => self.bends.iter().any(|b| b.link == *l),
                Length(l)
                | Offset(l)
                | Between(l)
                | Heading(l)
                | Start(l, _)
                | Mass(l)
                | Inertia(l)
                | Moment(l) => links.contains(l),
                Branch(a, b) => links.contains(a) && links.contains(b),
            }
        });
    }
    pub fn detach_link(&mut self, l: &str) {
        self.groups.retain(|pair| !pair.iter().any(|id| id == l));
        self.pairs.retain_mut(|p| {
            if !p.has(l) {
                return true;
            }
            if p.kind == PairKind::Prismatic && p.has(&self.ground) {
                return false;
            }
            if p.links[0] == l {
                p.links.swap(0, 1)
            }
            p.links[1].clear();
            true
        });
        self.extras.retain(|e| e.owner != l);
        self.prune_values();
    }
    pub fn coordinate_names(&self) -> Vec<(String, PairKind)> {
        let mut names = Vec::new();
        for p in &self.pairs {
            if p.name.is_empty() || names.iter().any(|(s, _)| s == &p.name) {
                continue;
            }
            if p.kind == PairKind::Revolute || p.has(&self.ground) {
                names.push((p.name.clone(), p.kind));
            }
        }
        names
    }
    pub fn add_coordinate(&mut self) -> String {
        let name = self.fresh_name();
        let link = if self.pairs.is_empty() {
            self.ground.as_str()
        } else {
            ""
        };
        self.pairs.push(Joint::new(&name, link, "", None));
        name
    }
    pub fn paste_xy(&mut self, first: &str, text: &str) -> Result<(), String> {
        let mut next = self.clone();
        let names = next.coordinate_names();
        let start = names
            .iter()
            .position(|(name, _)| name == first)
            .ok_or("Выберите ячейку X.")?;
        for (i, line) in text.lines().enumerate() {
            let row: Vec<_> = if line.contains(['\t', ';']) {
                line.split(['\t', ';']).map(str::trim).collect()
            } else {
                line.split_whitespace().collect()
            };
            let [x, y] = row.as_slice() else {
                return Err(format!("Строка {}. Вставьте два столбца X и Y.", i + 1));
            };
            let name = names
                .get(start + i)
                .map(|p| p.0.clone())
                .unwrap_or_else(|| next.add_coordinate());
            if name.is_empty() {
                return Err("Закончились свободные имена шарниров.".into());
            }
            for (k, v) in [(Key::X(name.clone()), *x), (Key::Y(name), *y)] {
                if super::resolve::blank(v) {
                    next.values.remove(&k);
                } else if number(v).is_some() {
                    next.values.insert(k, v.into());
                } else {
                    return Err(format!("Строка {}. «{v}» не является координатой.", i + 1));
                }
            }
        }
        *self = next;
        Ok(())
    }
    pub fn can_chain(&self) -> bool {
        self.pairs.len() >= 2
            && self.pairs.iter().enumerate().all(|(i, p)| {
                p.kind == PairKind::Revolute
                    && p.links[1].is_empty()
                    && if i == 0 {
                        p.links[0] == self.ground
                    } else {
                        p.links[0].is_empty()
                    }
            })
    }
    pub fn chain(&mut self) {
        if !self.can_chain() {
            return;
        }
        for i in 1..self.pairs.len() {
            let link = self.fresh_link();
            self.connect(i - 1, &link);
            self.connect(i, &link);
        }
    }
    pub fn clear_dimensions(&mut self) {
        let origin = self
            .pairs
            .iter()
            .find(|p| p.has(&self.ground) && p.kind == PairKind::Revolute)
            .map(|p| p.name.clone());
        self.values.retain(|k, v| match k {
            Key::X(p) | Key::Y(p) if Some(p) == origin.as_ref() => true,
            Key::X(p) | Key::Y(p) => {
                self.pairs
                    .iter()
                    .any(|q| q.name == *p && q.kind == PairKind::Prismatic)
                    && number(v) == Some(0.)
            }
            Key::Length(_)
            | Key::Start(..)
            | Key::Heading(_)
            | Key::JointAngle(_)
            | Key::Arm(..)
            | Key::ArmHeading(..)
            | Key::Bend(_)
            | Key::Branch(..)
            | Key::Choice(_) => false,
            Key::Offset(_) => number(v) == Some(0.),
            _ => true,
        });
    }
    pub fn links(&self) -> Vec<String> {
        self.pairs
            .iter()
            .flat_map(|p| p.links.iter())
            .filter(|l| !l.is_empty() && **l != self.ground)
            .cloned()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    }
    pub fn value(&self, k: &Key) -> f64 {
        self.values
            .get(k)
            .and_then(|s| number(s))
            .unwrap_or_default()
    }
    pub fn xy(&self, name: &str) -> Option<XY> {
        self.pairs
            .iter()
            .find(|p| p.name == name)
            .and_then(|p| p.xy)
            .or_else(|| self.bends.iter().find(|b| b.points[1] == name)?.xy)
    }
    pub fn fresh_name(&self) -> String {
        let used = |s: &str| {
            self.pairs.iter().any(|p| p.name == s) || self.extras.iter().any(|p| p.name == s)
        };
        if self.pairs.is_empty() && !used("O") {
            return "O".into();
        }
        (0..=9)
            .flat_map(|i| {
                ('A'..='Z').map(move |c| {
                    if i == 0 {
                        c.to_string()
                    } else {
                        format!("{c}{i}")
                    }
                })
            })
            .find(|n| !used(n))
            .unwrap_or_default()
    }
    pub fn fresh_link(&self) -> String {
        (1..=99)
            .map(|i| i.to_string())
            .find(|s| *s != self.ground && !self.pairs.iter().any(|p| p.has(s)))
            .unwrap_or_default()
    }
    pub fn extra_name(&self, kind: PairKind, link: &str) -> String {
        let prefix = match kind {
            PairKind::MassCenter => "S",
            PairKind::ForcePoint => "F",
            _ => "T",
        };
        let name = format!("{prefix}{link}");
        if name.len() > 2
            || self.extras.iter().any(|e| e.name == name)
            || self.pairs.iter().any(|p| p.name == name)
        {
            self.fresh_name()
        } else {
            name
        }
    }
    pub fn set_ground_point(&mut self, i: usize, xy: XY) {
        let p = &mut self.pairs[i];
        p.xy = Some(xy);
        self.values.insert(Key::X(p.name.clone()), decimal(xy[0]));
        self.values.insert(Key::Y(p.name.clone()), decimal(xy[1]));
    }
    pub fn add_anchor(&mut self, xy: XY) -> usize {
        let i = self.pairs.len();
        self.pairs
            .push(Joint::new(&self.fresh_name(), &self.ground, "", Some(xy)));
        if i == 0 {
            self.set_ground_point(i, [0., 0.]);
        }
        i
    }
    pub(super) fn connect(&mut self, i: usize, link: &str) {
        if let Some(slot) = self.pairs[i].links.iter_mut().find(|l| l.is_empty()) {
            *slot = link.to_string();
        } else {
            // A common pin joining n bodies has n−1 R-pair occurrences.
            let p = &self.pairs[i];
            self.pairs
                .push(Joint::new(&p.name, &p.links[0], link, p.xy));
        }
    }
    pub fn extend(&mut self, from: usize, target: Option<usize>, xy: XY) -> usize {
        if target == Some(from)
            || self.pairs[from]
                .xy
                .is_some_and(|p| distance(p, xy) < 0.0001)
        {
            return from;
        }
        let link = if let Some(existing) = self.unfinished_link(from) {
            existing.to_string()
        } else {
            let link = self.fresh_link();
            self.connect(from, &link);
            link
        };
        if let Some(i) = target {
            self.connect(i, &link);
            i
        } else {
            let name = self.fresh_name();
            self.pairs.push(Joint::new(&name, &link, "", Some(xy)));
            self.pairs.len() - 1
        }
    }
    pub fn fix(&mut self, i: usize) {
        if self.pairs[i].has(&self.ground) {
            return;
        }
        self.connect(i, &self.ground.clone());
    }
    fn unfinished_link(&self, i: usize) -> Option<&str> {
        let pin = &self.pairs[i];
        if pin.kind != PairKind::Revolute || pin.loose() || !pin.has(&self.ground) {
            return None;
        }
        let link = pin.links.iter().find(|l| **l != self.ground)?;
        (self.pairs.iter().filter(|p| p.has(link)).count() == 1).then_some(link)
    }

    pub fn unused_support(&self, at: Option<&str>) -> Option<(usize, &str)> {
        self.pairs.iter().enumerate().find_map(|(i, p)| {
            if at.is_some_and(|name| name != p.name) {
                return None;
            }
            let link = self.unfinished_link(i)?;
            let shared = self.pairs.iter().enumerate().any(|(j, q)| {
                i != j
                    && q.name == p.name
                    && q.kind == PairKind::Revolute
                    && q.has(&self.ground)
                    && !q.loose()
                    && self.unfinished_link(j).is_none()
            });
            let used = self.drivers.iter().any(|l| l == link)
                || self.groups.iter().flatten().any(|l| l == link)
                || self.motion.contains_key(link)
                || self.extras.iter().any(|e| e.owner == link)
                || self.values.keys().any(|k| match k {
                    Key::Start(l, _)
                    | Key::Length(l)
                    | Key::Heading(l)
                    | Key::Offset(l)
                    | Key::Between(l)
                    | Key::Mass(l)
                    | Key::Inertia(l)
                    | Key::Moment(l)
                    | Key::Radius(l, _)
                    | Key::Angle(l, _) => l == link,
                    Key::JointAngle(pair) => pair.links.iter().any(|l| l == link),
                    _ => false,
                });
            (shared && !used).then_some((i, link))
        })
    }

    pub fn remove_pair(&mut self, i: usize) {
        let pair = self.pairs.remove(i);
        self.groups.retain(|g| !g.iter().any(|l| pair.has(l)));
        self.prune_values();
    }
    pub fn slider_at(&self, i: usize) -> Option<(usize, String)> {
        let pin = self.pairs.get(i)?;
        pin.links
            .iter()
            .filter(|l| **l != self.ground)
            .find_map(|l| {
                self.pairs
                    .iter()
                    .position(|p| p.kind == PairKind::Prismatic && p.has(&self.ground) && p.has(l))
                    .map(|j| (j, l.clone()))
            })
    }
    pub fn accepts_slider(&self, i: usize) -> bool {
        self.pairs.get(i).is_some_and(|p| {
            p.kind == PairKind::Revolute
                && !p.has(&self.ground)
                && (p.loose() || self.slider_at(i).is_some())
        })
    }
    pub fn add_free_pin(&mut self, xy: XY) -> usize {
        let i = self.pairs.len();
        let name = if i == 0 {
            "A".into()
        } else {
            self.fresh_name()
        };
        self.pairs.push(Joint::new(&name, "", "", Some(xy)));
        i
    }
    fn reverse_slider(&mut self, link: &str, offset: Option<f64>, review: &super::Review) {
        for key in [Key::Offset(link.into()), Key::Start(link.into(), false)] {
            if let Some(raw) = self.values.get_mut(&key) {
                crate::analysis::negate(raw);
            }
        }
        if self.drivers.iter().any(|name| name == link) || self.motion.contains_key(link) {
            let mut motion = self.motion_for(link, false);
            for value in [&mut motion.rate, &mut motion.acceleration, &mut motion.step] {
                crate::analysis::negate(value);
            }
            self.motion.insert(link.to_owned(), motion);
        }
        // An offset slider measures local angles from BC₂, which does not reverse.
        if offset != Some(0.) {
            return;
        }
        for point in self.extras.iter().filter(|p| p.owner == link) {
            let radius = Key::Radius(link.into(), point.name.clone());
            if review.value(self, &radius).and_then(number) == Some(0.) {
                continue;
            }
            let angle = Key::Angle(link.into(), point.name.clone());
            if let Some(value) = self.values.get_mut(&angle)
                && let Some(a) = number(value)
            {
                *value = decimal(reversed_angle(a));
            }
        }
    }
    pub fn slider(&mut self, i: usize, degrees: f64, review: &super::Review) {
        let known = review.point(self, &self.pairs[i].name);
        let previous = self.slider_at(i);
        let existing = previous.is_some();
        let (j, link) = previous.unwrap_or_else(|| {
            let link = self.fresh_link();
            self.connect(i, &link);
            let mut p = Joint::new(&self.fresh_name(), &link, &self.ground, None);
            p.kind = PairKind::Prismatic;
            self.pairs.push(p);
            self.values.insert(Key::Offset(link.clone()), "0".into());
            (self.pairs.len() - 1, link)
        });
        let name = self.pairs[j].name.clone();
        let keys = [Key::X(name.clone()), Key::Y(name.clone())];
        let guide = Key::Guide(name);
        let old = review.value(self, &guide).and_then(number);
        if self.values.get(&guide).and_then(|s| number(s)) == Some(degrees) {
            return;
        }
        let offset = review
            .value(self, &Key::Offset(link.clone()))
            .and_then(number);
        self.values.insert(guide, decimal(degrees));
        if let Some(angle) = old {
            if opposite_axis(angle, degrees) {
                self.reverse_slider(&link, offset, review);
                return;
            }
            if (degrees - angle).rem_euclid(360.) == 0. {
                return;
            }
        }
        let old_angle = old.unwrap_or_default().to_radians();
        let old_cross = usize::from(old_angle.cos().abs() >= old_angle.sin().abs());
        let only_origin = self
            .values
            .get(&keys[1 - old_cross])
            .and_then(|s| number(s))
            == Some(0.)
            && self
                .values
                .get(&keys[old_cross])
                .is_none_or(|v| super::resolve::blank(v));
        if existing && known.is_none() && !only_origin {
            return;
        }
        let (sin, cos) = degrees.to_radians().sin_cos();
        let normal = [sin, -cos];
        let across = usize::from(cos.abs() >= sin.abs());
        self.values.insert(keys[1 - across].clone(), "0".into());
        self.values.remove(&keys[across]);
        let offset = offset.unwrap_or_default();
        self.pairs[j].xy = known.or(self.pairs[i].xy).map(|[x, y]| {
            let mut foot = [0.; 2];
            foot[across] = (x * sin - y * cos - offset) / normal[across];
            foot
        });
        if existing
            && !only_origin
            && let Some(base) = self.pairs[j].xy
        {
            self.values
                .insert(keys[across].clone(), decimal(base[across]));
            if let Some([x, y]) = known
                && self.drivers.contains(&link)
            {
                let travel = (x - base[0]) * cos + (y - base[1]) * sin;
                self.values.insert(Key::Start(link, false), decimal(travel));
            }
        }
    }
    pub fn sync_positions(&mut self, pose: &Mechanism) {
        for p in &mut self.pairs {
            if let Some(q) = pose.pairs.iter().find(|q| q.name.display() == p.name) {
                p.xy = Some(q.state.display_xy().map(|x| x * 1000.0));
            }
        }
        for bend in &mut self.bends {
            if let Some(q) = pose
                .pairs
                .iter()
                .find(|q| q.name.display() == bend.points[1])
            {
                bend.xy = Some(q.state.display_xy().map(|x| x * 1000.));
            }
        }
    }
    pub fn template(slider: bool) -> Self {
        let mut d = Self::default();
        let o = d.add_anchor([0., 0.]);
        let a = d.extend(o, None, [101.4, 175.63]);
        let b = d.extend(a, None, [324., 80.]);
        if slider {
            d.slider(b, 0., &super::Review::default());
            d.values.insert(Key::Y("C".into()), "80".into());
        } else {
            let c = d.extend(b, None, [375., 0.]);
            d.fix(c);
            d.set_ground_point(c, [375., 0.]);
            d.values.insert(Key::Length("3".into()), "145".into());
        }
        d.values.insert(Key::Length("1".into()), "202.8".into());
        d.values.insert(Key::Length("2".into()), "242.3".into());
        d.values.insert(Key::Start("1".into(), true), "60".into());
        d
    }
}
