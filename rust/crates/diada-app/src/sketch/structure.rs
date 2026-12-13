use super::model::*;
use crate::structure_form::StructureForm;
use diada_core::*;
use diada_io::{DialogueController, DialogueState, LegacyName};
use std::collections::HashSet;

pub(super) fn name(s: &str) -> Result<Name, String> {
    if s.is_empty() || s.len() > 2 || !s.bytes().all(|c| (b'!'..=b'_').contains(&c)) {
        return Err(format!(
            "Имя «{s}» должно содержать один или два латинских символа или цифры."
        ));
    }
    Ok(Name(LegacyName::from_text(s).map_err(|e| e.to_string())?.0))
}
// Prepare keyboard spelling for the source controller's original name mapping.
pub(super) fn spelling(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b > b'Z' {
                (b + 32) as char
            } else {
                b as char
            }
        })
        .collect()
}

pub(super) struct Structure {
    pub controller: DialogueController,
    pub state: DialogueState,
    pub dyads: Vec<[String; 2]>,
}
impl Draft {
    pub(super) fn structure(&self, title: &str) -> Result<Structure, String> {
        if self.pairs.is_empty() {
            return Err("Поставьте опору на поле или добавьте связь в таблицу.".into());
        }
        let mut m = Mechanism {
            title: title.into(),
            ..Default::default()
        };
        for (i, p) in self.pairs.iter().enumerate() {
            if p.loose() {
                return Err(format!(
                    "Свободный конец {}. Продолжите цепь или выберите опору, ползун или кулису.",
                    p.name
                ));
            }
            let a = m.add_link(name(&p.links[0])?);
            let b = m.add_link(name(&p.links[1])?);
            if a == b {
                return Err(format!(
                    "Пара {} соединяет звено {} с самим собой.",
                    p.name, p.links[0]
                ));
            }
            m.add_pair(p.kind, name(&p.name)?, [a, b])
                .map_err(|_| format!("Строка {} повторяет уже заданную связь.", i + 1))?;
        }
        if let Some((i, link)) = self.unused_support(None) {
            let point = &self.pairs[i].name;
            return Err(format!(
                "У звена {link} есть только шарнир {point}. Уберите лишнюю связь или задайте второй конец."
            ));
        }
        let mobility = m.formal_mobility();
        if mobility == 0 && !self.bends.is_empty() {
            return Err(
                "W = 0. Схема неподвижна. Для движения нужна ещё одна степень свободы.".into(),
            );
        }
        let (controller, state) = StructureForm::from_model(&m).commit()?;
        let ground = m
            .link_by_name(name(&self.ground)?)
            .ok_or_else(|| format!("Стойка {} не встречается в связях.", self.ground))?;
        for (i, l) in m.links.iter().enumerate() {
            if LinkId(i) != ground && l.pairs[1].is_none() {
                return Err(format!(
                    "У звена {} только одна пара. Укажите вторую связь.",
                    l.name
                ));
            }
        }
        if self.drivers.len() as isize != mobility {
            return Err(format!(
                "Степеней свободы {mobility}. Укажите столько же ведущих звеньев."
            ));
        }
        let mut inputs = Vec::new();
        for l in &self.drivers {
            let id = m
                .link_by_name(name(l)?)
                .ok_or_else(|| format!("Ведущее звено {l} отсутствует в связях."))?;
            if id == ground || inputs.contains(&id) {
                return Err("Выберите разные ведущие звенья, кроме стойки.".into());
            }
            inputs.push(id);
        }
        m.set_ground_and_inputs(ground, inputs).map_err(|_| {
            "Ведущее звено должно быть связано со стойкой одной из двух основных пар.".to_string()
        })?;
        let mut used = HashSet::new();
        let mut centers = HashSet::new();
        for e in self
            .extras
            .iter()
            .filter(|e| self.forces || e.kind == PairKind::Point)
        {
            let n = if e.kind == PairKind::MassCenter && e.name.is_empty() {
                Name::BLANK
            } else {
                name(&e.name)?
            };
            if m.pair_by_name(n).is_some() || !used.insert(n) {
                return Err(format!("Имя {} уже занято. Переименуйте точку.", e.name));
            }
            if e.owner == self.ground || m.link_by_name(name(&e.owner)?).is_none() {
                return Err(format!("Для точки {} выберите подвижное звено.", e.name));
            }
            if e.kind == PairKind::MassCenter && !centers.insert(&e.owner) {
                return Err(format!("У звена {} уже есть центр масс.", e.owner));
            }
        }
        m.prepare_initial_groups()
            .map_err(|_| "Проверьте пары ведущих звеньев.".to_string())?;
        let mut remaining = unassigned(&m);
        let mut dyads = Vec::new();
        if self.groups.is_empty() {
            dyads = automatic_groups(&m, &remaining).ok_or(
                "Не удалось выделить диады. Проверьте связи и входы или задайте порядок вручную.",
            )?;
        } else {
            for pair in &self.groups {
                let [a, b] = [name(&pair[0])?, name(&pair[1])?];
                if let Some(reason) = crate::dyad_feedback::rejection(&m, a, b) {
                    return Err(reason);
                }
                let (Some(a), Some(b)) = (m.link_by_name(a), m.link_by_name(b)) else {
                    return Err("Укажите оба звена диады.".into());
                };
                m.append_dyad(a, b)
                    .map_err(|_| format!("Проверьте диаду {}–{}.", pair[0], pair[1]))?;
                dyads.push(pair.clone());
                remaining.retain(|l| *l != a && *l != b);
            }
            if !remaining.is_empty() {
                return Err("Укажите оставшиеся диады или включите автоподбор.".into());
            }
        }
        Ok(Structure {
            controller,
            state,
            dyads,
        })
    }
}
fn automatic_groups(m: &Mechanism, remaining: &[LinkId]) -> Option<Vec<[String; 2]>> {
    // Bound the search on an incomplete or inconsistent linkage.
    let mut budget = 4096;
    let mut groups = Vec::new();
    decompose(m, remaining, &mut groups, &mut budget).then_some(groups)
}
fn unassigned(m: &Mechanism) -> Vec<LinkId> {
    (0..m.links.len())
        .map(LinkId)
        .filter(|l| Some(*l) != m.ground && !m.inputs.contains(l))
        .collect()
}

pub(crate) fn recover_groups(
    journal: &diada_io::Journal,
    title: &str,
) -> Option<diada_io::LoadedDialogue> {
    use diada_io::{FieldPath, JournalWriter, TpNumbers, load_dialogue};
    let lines = journal.lines();
    let start = lines
        .iter()
        .rposition(|line| line.text() == "_Начало_разбивки_механизма_на_группы")?;
    let following = &lines[start + 1..];
    let end = following
        .iter()
        .position(|line| !line.text().trim().is_empty())?;
    if following[end].text() != "_Конец_описания_структуры_механизма"
    {
        return None;
    }
    let mut writer = JournalWriter::new();
    for line in &lines[..=start] {
        writer.write_line(&line.bytes);
    }
    let mut flow = DialogueController::resume(writer.clone().into_journal(), title);
    let DialogueState::Question { question, preview } = flow.next(&TpNumbers).ok()? else {
        return None;
    };
    if question.path != FieldPath::GroupLink(0, 0) {
        return None;
    }
    let groups = automatic_groups(&preview, &unassigned(&preview))?;
    for link in groups.iter().flatten() {
        writer.write_name(LegacyName::from_text(&spelling(link)).ok()?);
    }
    writer.write_yes_no(true);
    for line in &following[end..] {
        writer.write_line(&line.bytes);
    }
    let candidate = writer.into_journal();
    load_dialogue(&candidate, title, &TpNumbers).ok()
}

fn decompose(
    m: &Mechanism,
    remaining: &[LinkId],
    dyads: &mut Vec<[String; 2]>,
    budget: &mut usize,
) -> bool {
    if remaining.is_empty() {
        return true;
    }
    for (i, &a) in remaining.iter().enumerate() {
        for &b in &remaining[i + 1..] {
            if *budget == 0 {
                return false;
            }
            *budget -= 1;
            let mut candidate = m.clone();
            if candidate.append_dyad(a, b).is_err() {
                continue;
            }
            dyads.push([m.links[a.0].name.display(), m.links[b.0].name.display()]);
            let rest: Vec<_> = remaining
                .iter()
                .copied()
                .filter(|l| *l != a && *l != b)
                .collect();
            if decompose(&candidate, &rest, dyads, budget) {
                return true;
            }
            dyads.pop();
        }
    }
    false
}
