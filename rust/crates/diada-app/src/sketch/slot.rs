use super::*;
use diada_core::PairKind;

#[derive(Default)]
pub(super) struct SlotTool {
    pub on_link: bool,
    error: Option<String>,
}

pub(super) struct Slot<'a> {
    pub support: &'a Joint,
    pub pin: &'a Joint,
    pub fixed_link: &'a str,
    pub moving_link: &'a str,
}

impl Slot<'_> {
    pub fn on_link(&self, groups: &[[String; 2]]) -> bool {
        groups
            .iter()
            .any(|[a, b]| a == self.moving_link && b == self.fixed_link)
    }
}

impl Draft {
    pub(super) fn slot<'a>(&'a self, guide: &'a Joint) -> Option<Slot<'a>> {
        if guide.kind != PairKind::Prismatic
            || guide.has(&self.ground)
            || guide.links.iter().any(|link| self.drivers.contains(link))
        {
            return None;
        }
        let [Some(a), Some(b)] = guide.links.each_ref().map(|l| {
            self.pairs
                .iter()
                .find(|p| p.kind == PairKind::Revolute && p.has(l))
                .map(|p| (p, l))
        }) else {
            return None;
        };
        let [(support, fixed_link), (pin, moving_link)] =
            match (a.0.has(&self.ground), b.0.has(&self.ground)) {
                (true, false) => [a, b],
                (false, true) => [b, a],
                _ => return None,
            };
        Some(Slot {
            support,
            pin,
            fixed_link,
            moving_link,
        })
    }

    pub(super) fn slot_order(&mut self, guide: usize, on_link: bool) {
        let Some(slot) = self.slot(&self.pairs[guide]) else {
            return;
        };
        let mut order = [slot.fixed_link.to_string(), slot.moving_link.to_string()];
        if on_link {
            order.swap(0, 1);
        }
        if self.groups.is_empty()
            && let Ok(s) = self.structure("")
        {
            self.groups = s.dyads;
        }
        if let Some(pair) = self
            .groups
            .iter_mut()
            .find(|g| g.iter().any(|l| order.contains(l)))
        {
            *pair = order;
        } else {
            self.groups.push(order);
        }
    }

    fn mount_slot(&mut self, guide: usize, support: usize, on_link: bool) {
        let [rod, block] = self.pairs[guide].links.clone();
        self.pairs[guide].kind = PairKind::Prismatic;
        self.pairs[support].kind = PairKind::Revolute;
        let name = &self.pairs[guide].name;
        self.values.retain(|k, _| match k {
            Key::Length(l) | Key::Heading(l) => *l != rod && *l != block,
            Key::X(p) | Key::Y(p) | Key::Choice(p) => p != name,
            Key::Guide(p) => *p != self.pairs[support].name,
            Key::Branch(a, b) => ![&rod, &block].iter().any(|l| *l == a || *l == b),
            Key::JointAngle(pair) => !pair.links.contains(&rod) && !pair.links.contains(&block),
            _ => true,
        });
        for l in [rod, block] {
            self.values.insert(Key::Offset(l), "0".into());
        }
        self.slot_order(guide, on_link);
    }

    fn slot_end(&self, pin: usize) -> Option<(&str, Option<usize>)> {
        let p = self.pairs.get(pin)?;
        if !self.accepts_slider(pin) {
            return None;
        }
        let slider = self.slider_at(pin);
        let link = p
            .links
            .iter()
            .find(|l| !l.is_empty() && slider.as_ref().is_none_or(|(_, s)| *l != s))?;
        if self.rod(link).is_none()
            || p.links.iter().any(|l| self.drivers.contains(l))
            || self.pairs.iter().filter(|j| j.name == p.name).count() > 1
        {
            return None;
        }
        Some((link, slider.map(|(i, _)| i)))
    }

    fn slot_at_end(&mut self, pin: usize, on_link: bool) -> Result<(), &'static str> {
        let (rod, old) = self
            .slot_end(pin)
            .ok_or("Укажите конец ведомого звена или обычный ползун.")?;
        let xy = self.pairs[pin].xy.ok_or("Задайте положение конца звена.")?;
        if self.pairs[pin].links[1] == rod {
            self.pairs[pin].links.swap(0, 1);
        }
        let support = if let Some(i) = old {
            i
        } else {
            let block = self.fresh_link();
            self.pairs[pin].links[1] = block.clone();
            self.pairs.push(Joint::new(
                &self.fresh_name(),
                &block,
                &self.ground,
                Some(xy),
            ));
            self.pairs.len() - 1
        };
        self.set_ground_point(support, xy);
        self.mount_slot(pin, support, on_link);
        Ok(())
    }

    fn slot_from_rod(&mut self, l: &str, on_link: bool) -> Result<(), &'static str> {
        if let Some(i) = self
            .pairs
            .iter()
            .position(|p| p.has(l) && self.slot(p).is_some())
        {
            self.slot_order(i, on_link);
            return Ok(());
        }
        if let Some(i) =
            (0..self.pairs.len()).find(|&i| self.pairs[i].has(l) && self.slot_end(i).is_some())
        {
            return self.slot_at_end(i, on_link);
        }
        let hint = "Выберите свободный шарнир, ползун или ведомое звено с опорой.";
        if self.drivers.iter().any(|n| n == l) || self.rod(l).is_none() {
            return Err(hint);
        }
        let support = self
            .pairs
            .iter()
            .position(|p| p.has(l) && p.has(&self.ground))
            .ok_or(hint)?;
        let from = self
            .pairs
            .iter()
            .position(|p| p.has(l) && !p.has(&self.ground))
            .ok_or(hint)?;
        if self.extras.iter().any(|p| p.owner == l) {
            return Err("Сначала перенесите с этого звена точки и нагрузки.");
        }
        let rod = self.fresh_link();
        for link in &mut self.pairs[from].links {
            if link == l {
                link.clone_from(&rod);
            }
        }
        let guide = self.pairs.len();
        self.pairs.push(Joint::new(
            &self.fresh_name(),
            &rod,
            l,
            self.pairs[support].xy,
        ));
        self.mount_slot(guide, support, on_link);
        Ok(())
    }
}

impl Editor {
    pub(super) fn slot_status(&self) -> String {
        if let Some(message) = &self.slot.error {
            return message.clone();
        }
        if self.slot.on_link {
            "Камень будет двигаться вместе с шарниром. Кулиса повернётся вокруг опоры.".into()
        } else {
            "Камень поворачивается на месте. Стержень скользит через него.".into()
        }
    }

    pub(super) fn slot_bar(&mut self, ui: &mut egui::Ui) {
        ui.label("Камень");
        option(ui, &mut self.slot.on_link, false, "На опоре");
        option(ui, &mut self.slot.on_link, true, "На звене");
        ui.separator();
        let d = &self.draft;
        let prompt = match self.tail {
            Some(i) if d.pairs[i].has(&d.ground) => "Укажите конец кривошипа".into(),
            Some(i) => format!("От {} до опоры", d.pairs[i].name),
            None if d.pairs.is_empty() => "Поставьте опору O".into(),
            None => "Укажите шарнир, ползун или звено у опоры".into(),
        };
        ui.label(RichText::new(prompt).color(TEAL));
        if let Some(i) = self.tail
            && d.slot_end(i).is_some()
            && ui
                .button(format!("Поставить в {}", d.pairs[i].name))
                .clicked()
        {
            self.slot_click(Some(i), None, [0.; 2]);
        }
    }

    pub(super) fn slot_click(&mut self, hot: Option<usize>, body: Option<&str>, xy: XY) {
        self.slot.error = None;
        let on_link = self.slot.on_link;
        let d = &mut self.draft;
        let result = if let Some(from) = self.tail
            && hot != Some(from)
        {
            if d.pairs[from].has(&d.ground) && d.pairs[from].loose() {
                let i = d.extend(from, hot, xy);
                self.tail = Some(i);
                self.selected = Some(Selected::Joint(i));
                return;
            }
            if hot.is_some_and(|i| {
                !d.pairs[i].has(&d.ground) || d.pairs[i].kind != PairKind::Revolute
            }) {
                self.slot.error = Some("Укажите опору или свободное место для неё.".into());
                return;
            }
            let at = hot.and_then(|i| d.pairs[i].xy).unwrap_or(xy);
            if d.pairs[from].xy.is_some_and(|p| distance(p, at) < 0.0001) {
                self.slot.error = Some("Разнесите шарнир и опору кулисы.".into());
                return;
            }
            let guide = d.extend(from, None, at);
            if let Some(support) = hot {
                let l = d.fresh_link();
                d.pairs[guide].links[1] = l.clone();
                let anchor = if d.pairs[support].loose() {
                    d.connect(support, &l);
                    support
                } else {
                    let name = &d.pairs[support].name;
                    d.pairs.push(Joint::new(name, &l, &d.ground, Some(at)));
                    d.pairs.len() - 1
                };
                d.mount_slot(guide, anchor, on_link);
                Ok(())
            } else {
                d.slot_at_end(guide, on_link)
            }
        } else if let Some(i) = hot {
            if d.slot(&d.pairs[i]).is_some() {
                d.slot_order(i, on_link);
                Ok(())
            } else if self.tail == Some(i) || d.slider_at(i).is_some() {
                d.slot_at_end(i, on_link)
            } else if d.pairs[i].kind != PairKind::Revolute
                || (d.pairs[i].has(&d.ground) && !d.pairs[i].loose())
            {
                Err("Начните с шарнира на подвижном звене или щёлкните по стержню у опоры.")
            } else {
                self.tail = Some(i);
                self.selected = Some(Selected::Joint(i));
                return;
            }
        } else if let Some(link) = body {
            d.slot_from_rod(link, on_link)
        } else if d.pairs.is_empty() {
            self.tail = Some(d.add_anchor(xy));
            self.selected = self.tail.map(Selected::Joint);
            return;
        } else {
            Err("Сначала выберите шарнир на звене или готовый ползун.")
        };
        match result {
            Ok(()) => {
                self.escape();
                self.selected = None;
                self.fit();
            }
            Err(e) => self.slot.error = Some(e.into()),
        }
    }
}
