use super::model::*;
use crate::{
    analysis::{InputFields, Motion},
    ui_numbers::compact,
};
use diada_core::*;
use diada_io::{AnswerValue, FieldPath as F, LoadedDialogue};

/// Shift the decimal point in text, without a binary floating-point round trip.
fn scale(raw: &str, shift: i32) -> String {
    let text = normalize_number(raw);
    if text.parse::<f64>().is_err() {
        return text;
    }
    let (mantissa, exp) = text.split_once(['e', 'E']).unwrap_or((&text, "0"));
    let Some(exponent) = exp.parse::<i32>().ok().and_then(|e| e.checked_add(shift)) else {
        return text;
    };
    compact(&format!("{mantissa}E{exponent}"))
}
impl Key {
    pub fn to_legacy(&self, text: &str) -> String {
        if self.unit() == "мм" {
            scale(text, -3)
        } else {
            normalize_number(text)
        }
    }
    fn display_value(&self, text: &str) -> String {
        if self.unit() == "мм" {
            scale(text, 3)
        } else {
            compact(text)
        }
    }
    pub fn from_path(path: &F, m: &Mechanism) -> Option<Self> {
        let link = |l| m.link(l).map(|p| p.name.display());
        let pair = |p| m.pair(p).map(|p| p.name.display());
        let pt = |id| m.point(id).and_then(|p| pair(p.pair));
        let owner = |id| m.point(id).and_then(|p| link(p.owner));
        Some(match *path {
            F::GroundX(p) => Self::X(pair(p)?),
            F::GroundY(p) => Self::Y(pair(p)?),
            F::GroundAngle(p) => Self::Guide(pair(p)?),
            F::LinkOnGuide(l) | F::LinkParameter(l) | F::SignedOffset(l) => {
                if m.classify_link(l).ok()? == b'0' {
                    Self::Length(link(l)?)
                } else {
                    Self::Offset(link(l)?)
                }
            }
            F::InputGuideAngle(l) => Self::Between(link(l)?),
            F::Assembly(id) => {
                let g = m.group(id)?;
                Self::Branch(link(g.link_a)?, link(g.link_b?)?)
            }
            F::PointOnGuide(p) | F::PointDistance(p) => Self::Radius(owner(p)?, pt(p)?),
            F::PointAngle(p) => Self::Angle(owner(p)?, pt(p)?),
            F::Mass(l) => Self::Mass(link(l)?),
            F::Inertia(l) => Self::Inertia(link(l)?),
            F::ForceMagnitude(p) => Self::Force(pt(p)?),
            F::ForceAngle(p) => Self::Direction(pt(p)?),
            F::Moment(l) => Self::Moment(link(l)?),
            _ => return None,
        })
    }
}
impl Draft {
    pub fn import(loaded: &LoadedDialogue, inputs: &[InputFields]) -> Self {
        let mut d = Self::from_answers(&loaded.mechanism, &loaded.bindings, &loaded.journal);
        for input in inputs {
            d.set_input(input);
        }
        d
    }
    pub fn from_answers(
        m: &Mechanism,
        bindings: &[diada_io::FieldBinding],
        journal: &diada_io::Journal,
    ) -> Self {
        let link = |id: LinkId| m.links[id.0].name.display();
        let mut d = Self {
            ground: m.ground.map(link).unwrap_or_else(|| "0".into()),
            drivers: m.inputs.iter().copied().map(link).collect(),
            groups: m
                .groups
                .iter()
                .filter(|g| g.kind == GroupKind::Dyad)
                .filter_map(|g| Some([link(g.link_a), link(g.link_b?)]))
                .collect(),
            forces: m.force_analysis,
            ..Default::default()
        };
        for p in &m.pairs {
            let name = p.name.display();
            if matches!(p.kind, PairKind::Revolute | PairKind::Prismatic) {
                d.pairs.push(Joint {
                    name,
                    kind: p.kind,
                    links: p.links.map(link),
                    xy: None,
                });
            } else {
                d.extras.push(Extra {
                    name,
                    kind: p.kind,
                    owner: link(p.links[0]),
                });
            }
        }
        for b in bindings {
            let Some(k) = Key::from_path(&b.path, m) else {
                continue;
            };
            let val = match (&b.path, &b.value) {
                (F::SignedOffset(_), AnswerValue::YesNo(positive)) => {
                    let raw = d
                        .values
                        .get(&k)
                        .map_or("0", String::as_str)
                        .trim_start_matches(['-', '+']);
                    if *positive {
                        raw.into()
                    } else {
                        format!("-{raw}")
                    }
                }
                (F::Assembly(_), AnswerValue::YesNo(positive)) => {
                    if *positive { "+" } else { "-" }.into()
                }
                (F::LinkOnGuide(_) | F::PointOnGuide(_), AnswerValue::YesNo(true)) => "0".into(),
                (_, AnswerValue::Number(_)) => k.display_value(&b.answer_text(journal)),
                _ => continue,
            };
            d.values.insert(k, val);
        }
        d
    }
    pub fn set_input(&mut self, input: &InputFields) {
        let k = Key::Start(input.name.clone(), input.motion.rotational);
        self.values.insert(k.clone(), k.display_value(&input.start));
        self.set_motion(input);
    }

    pub fn set_motion(&mut self, input: &InputFields) {
        let mut motion = input.motion.clone();
        if !motion.rotational {
            motion.step = scale(&motion.step, 3);
        }
        self.motion.insert(input.name.clone(), motion);
    }

    pub fn motion_for(&self, link: &str, rotational: bool) -> Motion {
        self.motion
            .get(link)
            .filter(|m| m.rotational == rotational)
            .cloned()
            .unwrap_or_else(|| Motion::new(rotational))
    }
}
impl super::Review {
    pub fn sketch_branch(&self, d: &Draft, m: &Mechanism, g: &Group) -> Option<bool> {
        let at = |id: Option<PairId>| d.xy(&m.pair(id?)?.name.display());
        let a = at(g.pair_x)?;
        let b = at(g.pair_y)?;
        let j = at(g.more)?;
        match g.input_type {
            b'1' => Some((b[0] - a[0]) * (j[1] - a[1]) - (b[1] - a[1]) * (j[0] - a[0]) >= 0.),
            b'2' => {
                let p = m.pair(g.pair_x?)?;
                let (guide, base) = if p.kind == PairKind::Prismatic {
                    (p, b)
                } else {
                    (m.pair(g.pair_y?)?, a)
                };
                let angle = number(self.value(d, &Key::Guide(guide.name.display()))?)?.to_radians();
                Some((j[0] - base[0]) * angle.cos() + (j[1] - base[1]) * angle.sin() >= 0.)
            }
            _ => None,
        }
    }
}
