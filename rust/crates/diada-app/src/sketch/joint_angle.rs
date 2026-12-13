use super::{Review, model::*, resolve};
use diada_core::PairKind;
use serde::{Deserialize, Serialize};

impl super::Sheet {
    pub(crate) fn driver_angles(&self, input: &crate::analysis::InputFields) -> Option<String> {
        let bend = self.0.bend(&input.name)?;
        let [first, vertex, last] = &bend.points;
        let [a, b, c] = [first, vertex, last].map(|s| self.0.xy(s));
        let (a, b, c) = (a?, b?, c?);
        let (base, tip, reference) = if self
            .0
            .pairs
            .iter()
            .any(|p| p.name == *last && p.has(&self.0.ground))
        {
            (last, first, bearing(c, a))
        } else {
            (first, last, bearing(a, c))
        };
        let arm = (number(&input.start)? + bearing(a, b) - reference).rem_euclid(360.);
        Some(format!(
            "Отсчёт по {base}{tip}. Угол {first}{vertex} = {}°",
            short(&decimal(arm))
        ))
    }

    pub(crate) fn draw_bends(&self, scene: &mut crate::drawing::Scene) {
        for bend in &self.0.bends {
            let Some(link) = scene.members.iter().find(|m| m.name == bend.link) else {
                continue;
            };
            let [Some(a), Some(b), Some(c)] = bend
                .points
                .each_ref()
                .map(|name| scene.nodes.iter().find(|n| n.name == *name))
            else {
                continue;
            };
            scene.paths.retain(|p| {
                p.key != link.key
                    || (p.points != [a.position, c.position]
                        && p.points != [c.position, a.position])
            });
            if let Some(angle) = scene
                .rigid_angles
                .iter_mut()
                .find(|angle| angle.key == b.key)
            {
                let first = if bend.clockwise { a } else { c };
                angle.position = b.position;
                angle.from = (first.position - b.position).angle();
                let u = a.position - b.position;
                let v = c.position - b.position;
                angle.sweep = u.rot90().dot(v).abs().atan2(u.dot(v));
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bend {
    pub link: String,
    pub points: [String; 3],
    pub clockwise: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub xy: Option<XY>,
}

impl Bend {
    pub fn arm_name(&self, i: usize) -> String {
        let [a, b, c] = &self.points;
        if i == 0 {
            format!("{a}{b}")
        } else {
            format!("{b}{c}")
        }
    }
    pub fn label(&self) -> String {
        format!("Угол {}", self.points.concat())
    }
    pub fn angle(&self) -> Key {
        Key::Bend(self.link.clone())
    }
    pub fn length(&self, index: usize) -> Key {
        Key::Arm(self.link.clone(), index)
    }
    pub fn heading(&self, index: usize) -> Key {
        Key::ArmHeading(self.link.clone(), index)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct JointAngle {
    pub links: [String; 2],
    pub clockwise: bool,
}

pub fn deflection(angle: f64, clockwise: bool) -> f64 {
    if clockwise {
        angle - 180.
    } else {
        180. - angle
    }
}

pub fn side(a: XY, b: XY, c: XY) -> bool {
    (b[0] - a[0]) * (c[1] - b[1]) < (b[1] - a[1]) * (c[0] - b[0])
}

impl JointAngle {
    pub fn between(d: &Draft, first: &str, second: &str) -> Option<Self> {
        if first == second {
            return None;
        }
        let mut pair = Self {
            links: [first.into(), second.into()],
            clockwise: false,
        };
        let [a, b, c] = pair.points(d)?;
        if d.drivers.contains(&pair.links[1])
            || (d.pairs.iter().any(|p| p.name == c && p.has(&d.ground))
                && !d.drivers.contains(&pair.links[0]))
        {
            pair.links.swap(0, 1);
        }
        let reverse = pair.links[0] != first;
        if let (Some(x), Some(y), Some(z)) = (d.xy(&a), d.xy(&b), d.xy(&c)) {
            pair.clockwise = side(x, y, z) != reverse;
        }
        Some(pair)
    }
    pub fn points(&self, d: &Draft) -> Option<[String; 3]> {
        let [first, second] = &self.links;
        let [u, v] = d.rod(first)?;
        let [s, t] = d.rod(second)?;
        let [a, b, c] = if u == s {
            [v, u, t]
        } else if u == t {
            [v, u, s]
        } else if v == s {
            [u, v, t]
        } else if v == t {
            [u, v, s]
        } else {
            return None;
        };
        (a != c).then(|| [a.into(), b.into(), c.into()])
    }
    pub fn label(&self, d: &Draft) -> String {
        let [a, b] = &self.links;
        self.points(d).map_or_else(
            || format!("Угол {a}–{b}"),
            |p| format!("Угол {} · {a}–{b}", p.concat()),
        )
    }
    pub fn same_links(&self, other: &Self) -> bool {
        self.links == other.links
            || self.links[0] == other.links[1] && self.links[1] == other.links[0]
    }
    pub fn opening(&self, d: &Draft, r: &Review) -> Option<f64> {
        let [a, b, c] = self.points(d)?;
        let at = |name: &str| r.point(d, name).or_else(|| d.xy(name));
        let turn =
            (bearing(at(&b)?, at(&c)?) - bearing(at(&a)?, at(&b)?) + 180.).rem_euclid(360.) - 180.;
        Some(180. - turn.abs())
    }

    pub fn merge(&self, d: &mut Draft, r: &Review, degrees: &str) -> Result<(), String> {
        let [first, second] = &self.links;
        let points = self
            .points(d)
            .ok_or("Выберите два стержня с общим шарниром.")?;
        let [start, vertex, _] = &points;
        if d.pairs.iter().filter(|p| p.name == *vertex).count() != 1
            || d.pairs
                .iter()
                .any(|p| p.name == *vertex && !(p.has(first) && p.has(second)))
        {
            return Err(format!(
                "В {vertex} есть ещё одно звено или опора. Сохраните этот шарнир и задайте общее звено на вкладке «Связи»."
            ));
        }
        let loaded = d.values.iter().any(|(key, value)| {
            matches!(key, Key::Mass(l)|Key::Inertia(l)|Key::Moment(l) if self.links.contains(l))
                && !resolve::blank(value)
                && number(value) != Some(0.)
        });
        if loaded || d.extras.iter().any(|p| self.links.contains(&p.owner)) {
            return Err("Сначала перенесите точки и нагрузки с этих звеньев.".into());
        }
        if d.drivers.contains(first) && d.drivers.contains(second) {
            return Err("Оставьте одно ведущее звено для этой пары.".into());
        }
        let bend = Bend {
            link: first.clone(),
            points: points.clone(),
            clockwise: self.clockwise,
            xy: d.xy(vertex),
        };
        let mut inputs = Vec::new();
        for (i, l) in self.links.iter().enumerate() {
            if let Some(size) = r.value(d, &Key::Length(l.clone())).and_then(number) {
                inputs.push((bend.length(i), decimal(size)));
            }
        }
        let ends = resolve::primary(d, first, r.pose.as_ref());
        let phi = r
            .value(d, &d.heading_key(first))
            .and_then(number)
            .map(|x| {
                if ends.first().is_some_and(|p| p.name == *start) {
                    x
                } else {
                    x + 180.
                }
            })
            .or_else(|| Some(bearing(r.point(d, start)?, r.point(d, vertex)?)));
        if let Some(angle) = phi {
            inputs.push((bend.heading(0), decimal(angle.rem_euclid(360.))));
        }
        inputs.push((bend.angle(), degrees.into()));
        if let [Some(a), Some(b), Some(c)] = points.each_ref().map(|name| d.xy(name))
            && let Some(opening) = number(degrees)
        {
            let angle = (bearing(a, b) + deflection(opening, self.clockwise)).to_radians();
            let len = distance(b, c);
            for p in d
                .pairs
                .iter_mut()
                .filter(|p| p.name == points[2] && !p.has(&d.ground))
            {
                p.xy = Some([b[0] + len * angle.cos(), b[1] + len * angle.sin()]);
            }
        }
        d.values.retain(|key, _| match key {
            Key::Length(l) | Key::Heading(l) | Key::Start(l, _) => !self.links.contains(l),
            Key::JointAngle(pair) => !pair.links.iter().any(|l| self.links.contains(l)),
            Key::Choice(p) => !points.contains(p),
            Key::Branch(a, b) => !self.links.contains(a) && !self.links.contains(b),
            _ => true,
        });
        d.pairs.retain(|p| p.name != *vertex);
        for p in &mut d.pairs {
            for link in &mut p.links {
                if link == second {
                    link.clone_from(first);
                }
            }
        }
        d.extras.push(Extra {
            name: vertex.clone(),
            owner: first.clone(),
            kind: PairKind::Point,
        });
        d.bends.push(bend);
        d.groups
            .retain(|g| !g.iter().any(|l| self.links.contains(l)));
        d.prune_values();
        d.values.extend(inputs);
        Ok(())
    }
}

impl Draft {
    pub fn bend(&self, link: &str) -> Option<&Bend> {
        self.bends.iter().find(|b| b.link == link)
    }
    pub fn rod(&self, link: &str) -> Option<[&str; 2]> {
        if self.bend(link).is_some() || link == self.ground || link.is_empty() {
            return None;
        }
        let mut pins = self.pairs.iter().filter(|p| p.has(link));
        let a = pins.next()?;
        let b = pins.next()?;
        (a.kind == PairKind::Revolute
            && b.kind == PairKind::Revolute
            && a.name != b.name
            && pins.next().is_none())
        .then_some([a.name.as_str(), b.name.as_str()])
    }
    pub fn heading_key(&self, link: &str) -> Key {
        if self.drivers.iter().any(|l| l == link) {
            Key::Start(link.into(), true)
        } else {
            Key::Heading(link.into())
        }
    }
}
