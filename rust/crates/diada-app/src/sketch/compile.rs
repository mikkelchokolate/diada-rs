//! Adapt one editable sheet to the existing DI reader. It alone determines
//! conditional fields (zero load, on-guide joint, assembly type, etc.).
use super::resolve::blank;
use super::{
    model::*,
    structure::{Structure, spelling},
};
use crate::analysis::{self, InputFields};
use diada_core::*;
use diada_io::{DialogueState, FieldPath as F, LoadedDialogue, TpNumbers};
use std::collections::BTreeMap;

#[derive(Default)]
pub struct Review {
    pub params: Vec<Key>,
    pub derived: BTreeMap<Key, String>,
    pub headings: Vec<(Key, String)>,
    pub missing: Vec<Key>,
    pub choices: Vec<super::resolve::Choice>,
    pub errors: Vec<(Option<Key>, String)>,
    pub groups: Vec<[String; 2]>,
    pub ready: Option<LoadedDialogue>,
    pub inputs: Vec<InputFields>,
    pub pose: Option<Mechanism>,
    pub scene: Option<crate::drawing::Scene>,
    pub warning: Option<String>,
}
fn yn(b: bool) -> String {
    if b { "Y" } else { "N" }.into()
}
impl Review {
    pub fn check(d: &mut Draft, title: &str) -> Self {
        let mut r = Self::default();
        if let Err(e) = r.compile(d, title) {
            if r.groups.is_empty() {
                r.infer(d, None);
            }
            r.errors.push((None, e));
            for p in &d.pairs {
                if p.has(&d.ground) {
                    r.add(Key::X(p.name.clone()));
                    r.add(Key::Y(p.name.clone()));
                    if p.kind == PairKind::Prismatic {
                        r.add(Key::Guide(p.name.clone()));
                    }
                }
            }
            for l in d.links() {
                let mut ends = d.pairs.iter().filter(|p| p.has(&l));
                if let (Some(a), Some(b)) = (ends.next(), ends.next()) {
                    r.add(match (a.kind, b.kind) {
                        (PairKind::Revolute, PairKind::Revolute) => Key::Length(l.clone()),
                        (PairKind::Prismatic, PairKind::Prismatic) => Key::Between(l.clone()),
                        _ => Key::Offset(l.clone()),
                    });
                    if d.drivers.contains(&l) {
                        let base = if b.has(&d.ground) { b } else { a };
                        r.add(Key::Start(l.clone(), base.kind == PairKind::Revolute));
                    }
                }
                if d.forces && !d.drivers.contains(&l) {
                    r.add(Key::Moment(l));
                }
            }
            for e in d
                .extras
                .iter()
                .filter(|e| d.forces || e.kind == PairKind::Point)
            {
                r.add(Key::Radius(e.owner.clone(), e.name.clone()));
                r.add(Key::Angle(e.owner.clone(), e.name.clone()));
                match e.kind {
                    PairKind::MassCenter => {
                        r.add(Key::Mass(e.owner.clone()));
                        r.add(Key::Inertia(e.owner.clone()));
                    }
                    PairKind::ForcePoint => {
                        r.add(Key::Force(e.name.clone()));
                        r.add(Key::Direction(e.name.clone()));
                    }
                    _ => {}
                }
            }
        }
        if r.pose.is_none() && d.forces && r.missing.iter().any(|k| k.load(d)) {
            let mut geometry = d.clone();
            geometry.forces = false;
            geometry.extras.retain_mut(|e| {
                if e.kind == PairKind::Point {
                    return true;
                }
                if e.name.is_empty() {
                    return false;
                }
                let (l, p) = (e.owner.clone(), e.name.clone());
                if r.value(d, &Key::Radius(l.clone(), p.clone()))
                    .and_then(number)
                    .is_none()
                    || r.value(d, &Key::Angle(l, p)).and_then(number).is_none()
                {
                    return false;
                }
                e.kind = PairKind::Point;
                true
            });
            let preview = Self::check(&mut geometry, title);
            if let Some(pose) = preview.pose {
                d.sync_positions(&pose);
                r.pose = Some(pose);
                r.scene = preview.scene;
                for (k, v) in preview.derived {
                    r.derived.entry(k).or_insert(v);
                }
            }
        }
        if r.pose.is_none() {
            r.sync_known(d);
        } else {
            r.choices.retain(|c| d.values.contains_key(&c.key()));
        }
        r
    }
    fn sync_known(&self, d: &mut Draft) {
        for i in 0..d.bends.len() {
            if let Some(xy) = self.point(d, &d.bends[i].points[1]) {
                d.bends[i].xy = Some(xy);
            }
        }
        for p in &mut d.pairs {
            let [x, y] = [Key::X(p.name.clone()), Key::Y(p.name.clone())].map(|k| {
                d.values
                    .get(&k)
                    .filter(|s| !blank(s))
                    .or_else(|| self.derived.get(&k))
                    .and_then(|s| number(s))
            });
            if let Some([a, b]) = p.xy {
                p.xy = Some([x.unwrap_or(a), y.unwrap_or(b)]);
            } else if let (Some(x), Some(y)) = (x, y) {
                p.xy = Some([x, y]);
            }
        }
    }
    fn add(&mut self, k: Key) {
        if !self.params.contains(&k) {
            self.params.push(k)
        }
    }
    pub fn value<'a>(&'a self, d: &'a Draft, k: &Key) -> Option<&'a str> {
        d.values
            .get(k)
            .filter(|s| !blank(s))
            .or_else(|| self.derived.get(k))
            .map(String::as_str)
    }
    pub fn point(&self, d: &Draft, name: &str) -> Option<XY> {
        let [x, y] = [Key::X(name.into()), Key::Y(name.into())]
            .map(|key| self.value(d, &key).and_then(number));
        Some([x?, y?])
    }
    fn numeric(&mut self, d: &Draft, k: &Key) -> String {
        self.add(k.clone());
        let Some(raw) = self.value(d, k) else {
            if matches!(k, Key::Moment(_)) && !d.values.contains_key(k) {
                self.derived.insert(k.clone(), "0".into());
                return "0".into();
            }
            if !self.missing.contains(k) {
                self.missing.push(k.clone());
            }
            return if matches!(k, Key::Length(_) | Key::Radius(..)) {
                "0.1"
            } else {
                "0"
            }
            .into();
        };
        let value = number(raw);
        let text = k.to_legacy(raw);
        let error = match value {
            None => Some("введите число"),
            Some(v) if matches!(k, Key::Length(_)) && v <= 0. => {
                Some("длина должна быть больше нуля")
            }
            Some(v) if k.unit() == "°" && v.abs() > 36000. => {
                Some("укажите угол в пределах 100 оборотов")
            }
            _ if analysis::parse(&text).is_err() => Some("число вне диапазона ДиАДА"),
            _ => None,
        };
        if let Some(error) = error {
            if !self.errors.iter().any(|(e, _)| e.as_ref() == Some(k)) {
                self.errors
                    .push((Some(k.clone()), format!("{} — {error}.", k.label(d))));
            }
            // Traverse the rest of the form to expose all independent fields.
            // A candidate with any such placeholder is never posed or saved.
            if matches!(k, Key::Length(_)) {
                "0.1"
            } else {
                "0"
            }
            .into()
        } else {
            text
        }
    }
    fn answer(&mut self, d: &mut Draft, path: &F, m: &Mechanism) -> Result<String, String> {
        let extras = |kind| d.extras.iter().filter(move |e| e.kind == kind);
        let owner = |kind, i| {
            extras(kind)
                .nth(i)
                .map_or_else(String::new, |e| spelling(&e.owner))
        };
        let extra = |kind, i| {
            extras(kind)
                .nth(i)
                .map(|e| spelling(&e.name))
                .ok_or_else(|| "Проверьте обозначения дополнительных точек.".to_string())
        };
        Ok(match *path {
            F::Ground => spelling(&d.ground),
            F::Input(i) => spelling(d.drivers.get(i).ok_or("Укажите все ведущие звенья.")?),
            F::ForceMode => yn(d.forces),
            F::MassCenter(id) => {
                let l = m.links[id.0].name.display();
                // A legacy blank *existing* mass centre differs from a
                // massless link. Only the rename path can encode it.
                match extras(PairKind::MassCenter).find(|e| e.owner == l) {
                    Some(e) if e.name.is_empty() && m.links[id.0].mass.is_none() => d.fresh_name(),
                    Some(e) => spelling(&e.name),
                    None => String::new(),
                }
            }
            F::ConfirmMassCenters => yn(!extras(PairKind::MassCenter).any(|e| e.name.is_empty())),
            F::MassRenameOwner(i) => extras(PairKind::MassCenter)
                .filter(|e| e.name.is_empty())
                .nth(i)
                .map_or_else(String::new, |e| spelling(&e.owner)),
            F::ForceOwner(i) => owner(PairKind::ForcePoint, i),
            F::ForceName(i) => extra(PairKind::ForcePoint, i)?,
            F::AdditionalPoints => yn(extras(PairKind::Point).next().is_some()),
            F::PointOwner(i) => owner(PairKind::Point, i),
            F::PointName(i) => extra(PairKind::Point, i)?,
            F::GroupLink(i, j) => spelling(
                self.groups
                    .get(i)
                    .and_then(|g| g.get(j))
                    .ok_or("Укажите состав диад.")?,
            ),
            F::ConfirmForcePoints
            | F::ConfirmGroups
            | F::ConfirmMassValues
            | F::ConfirmDimensions
            | F::ConfirmForces => yn(true),
            _ => {
                let k = Key::from_path(path, m)
                    .ok_or_else(|| "Проверьте типы пар и имена звеньев.".to_string())?;
                match *path {
                    F::Assembly(id) => {
                        self.add(k.clone());
                        let default = self.sketch_branch(d, m, &m.groups[id.0]).unwrap_or(true);
                        if let Some(sign) = d.values.get(&k) {
                            yn(sign == "+")
                        } else {
                            self.derived
                                .insert(k, if default { "+" } else { "-" }.into());
                            yn(default)
                        }
                    }
                    F::LinkOnGuide(_) | F::PointOnGuide(_) => {
                        yn(number(&self.numeric(d, &k)) == Some(0.))
                    }
                    F::SignedOffset(_) => {
                        yn(self.value(d, &k).and_then(number).is_none_or(|v| v >= 0.))
                    }
                    F::LinkParameter(_) if matches!(k, Key::Offset(_)) => {
                        self.numeric(d, &k).trim_start_matches(['-', '+']).into()
                    }
                    _ => self.numeric(d, &k),
                }
            }
        })
    }
    fn compile(&mut self, d: &mut Draft, title: &str) -> Result<(), String> {
        let Structure {
            mut controller,
            mut state,
            dyads,
        } = d.structure(title)?;
        self.groups = dyads;
        let mut seen = Vec::new();
        let doc = loop {
            match state {
                DialogueState::Complete(doc) => break doc,
                DialogueState::Question {
                    question: q,
                    preview: m,
                } => {
                    let renaming = matches!(seen.last(), Some(F::MassRenameOwner(_)))
                        && matches!(q.path, F::MassCenter(_));
                    if !renaming && seen.contains(&q.path) {
                        return Err(format!("Проверьте поле «{}».", q.text));
                    }
                    if q.path == F::ConfirmGroups {
                        self.infer(d, Some(&m));
                        self.sync_known(d);
                    }
                    let answer = self.answer(d, &q.path, &m)?;
                    seen.push(q.path);
                    state = controller
                        .answer(&answer, &TpNumbers)
                        .map_err(|e| format!("Ошибка в данных механизма. {e}"))?;
                }
                DialogueState::ReviewRequired { .. } => {
                    return Err("Проверьте размеры и нагрузки.".into());
                }
            }
        };
        let mut fields = InputFields::for_model(&doc.mechanism);
        for f in &mut fields {
            let k = Key::Start(f.name.clone(), f.motion.rotational);
            f.start = self.numeric(d, &k);
            f.motion = d.motion_for(&f.name, f.motion.rotational);
            if !f.motion.rotational {
                f.motion.step = k.to_legacy(&f.motion.step);
            }
        }
        if !self.errors.is_empty() || self.missing.iter().any(|k| !matches!(k, Key::Start(..))) {
            return Ok(());
        }
        if !self.missing.is_empty() {
            for f in &mut fields {
                if self
                    .missing
                    .contains(&Key::Start(f.name.clone(), f.motion.rotational))
                {
                    f.start.clear();
                }
            }
            self.inputs = fields;
            self.ready = Some(doc);
            return Ok(());
        }
        let mut pose = doc.mechanism.clone();
        let steps = fields
            .iter()
            .map(|f| {
                Ok(InputPosition {
                    position: analysis::parse(&f.start)?,
                    other_position: Real48::ZERO,
                    rate: Real48::ZERO,
                    rate_derivative: Real48::ZERO,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        match pose.calculate_position(&steps) {
            Ok(()) => {
                self.check_pose(d, &pose);
                if !self.errors.is_empty() {
                    return Ok(());
                }
                d.sync_positions(&pose);
                self.scene = Some(crate::drawing::Scene::mechanism(&pose));
                self.pose = Some(pose);
            }
            Err(error) => {
                let group = match error {
                    CoreError::Unassemblable { group }
                    | CoreError::UndefinedPosition { group, .. } => group,
                    _ => None,
                };
                let which = group
                    .and_then(|id| pose.group(id))
                    .and_then(|g| {
                        Some(format!(
                            "Диада {}–{}",
                            pose.links[g.link_a.0].name, pose.links[g.link_b?.0].name
                        ))
                    })
                    .unwrap_or_else(|| "Механизм".into());
                self.warning = Some(format!(
                    "{which} не собирается в начальном положении. Проверьте угол, размеры и сборку."
                ));
            }
        }
        if self.warning.is_none()
            && let Err(error) = analysis::config(&fields, d.positions, d.forces)
        {
            self.warning = Some(format!("Ведущее звено. {error}"));
        }
        self.inputs = fields;
        self.ready = Some(doc);
        Ok(())
    }
}
