use super::{Color32, Pos2, Rect, Sheet, Stroke, Vec2};
use eframe::egui::Galley;
use std::sync::Arc;

pub(super) enum Outline {
    Edge(Pos2, Pos2),
    Circle(Pos2, f32),
}

impl Outline {
    pub fn crosses(&self, rect: Rect) -> bool {
        match *self {
            Self::Edge(a, b) => {
                let normal = (b - a).rot90();
                rect.intersects(Rect::from_two_pos(a, b))
                    && normal.dot(rect.center() - a).abs() <= normal.abs().dot(rect.size()) * 0.5
            }
            Self::Circle(center, radius) => {
                let far = (rect.center() - center).abs() + rect.size() * 0.5;
                rect.distance_to_pos(center) <= radius && far.length_sq() >= radius * radius
            }
        }
    }
}

pub(super) struct Label {
    pub anchor: Pos2,
    pub preferred: Rect,
    pub galley: Arc<Galley>,
    pub color: Color32,
    pub badge: bool,
}

pub(super) struct Labels {
    pub bounds: Rect,
    pub text: Vec<Label>,
    pub outlines: Vec<(Outline, Color32)>,
    pub pins: Vec<Rect>,
}

impl Labels {
    pub fn new(bounds: Rect) -> Self {
        Self {
            bounds,
            text: Vec::new(),
            outlines: Vec::new(),
            pins: Vec::new(),
        }
    }

    fn place(&self, label: &Label, occupied: &[Rect]) -> Option<Rect> {
        let origin = label.preferred.center();
        let size = label.preferred.size();
        let mut best = None;
        let mut cost = f32::INFINITY;
        let consider = |center: Pos2, best: &mut Option<Rect>, cost: &mut f32| {
            let rect = Rect::from_center_size(center, size);
            if !self.bounds.contains_rect(rect)
                || occupied.iter().any(|other| other.intersects(rect))
            {
                return;
            }
            let distance = center.distance(origin);
            if distance >= *cost {
                return;
            }
            let outline_hits = self
                .outlines
                .iter()
                .filter(|(line,_)| !(label.badge && matches!(line,Outline::Edge(_,end) if end.distance_sq(label.anchor)<0.001)) && line.crosses(rect))
                .count();
            let connector = Outline::Edge(label.anchor, rect.clamp(label.anchor));
            let crossed_labels = occupied
                .iter()
                .filter(|other| !other.contains(label.anchor) && connector.crosses(**other))
                .count();
            let score = distance + 17.0 * outline_hits as f32 + 65.0 * crossed_labels as f32;
            if score < *cost {
                *cost = score;
                *best = Some(rect);
            }
        };
        consider(origin, &mut best, &mut cost);
        for radius in (5..=100).step_by(5) {
            if radius as f32 >= cost {
                break;
            }
            for i in 0..16 {
                let displacement =
                    Vec2::angled(std::f32::consts::TAU * i as f32 / 16.0) * radius as f32;
                consider(origin + displacement, &mut best, &mut cost);
            }
        }
        if best.is_none() {
            // Search the rest of the drawing when several contacts project to the same point.
            for y in (self.bounds.top() as i32..self.bounds.bottom() as i32).step_by(4) {
                for x in (self.bounds.left() as i32..self.bounds.right() as i32).step_by(4) {
                    consider(Pos2::new(x as f32, y as f32), &mut best, &mut cost);
                }
            }
        }
        best
    }

    pub fn paint(&mut self, sheet: &Sheet) {
        let mut occupied = self.pins.clone();
        // Circles and point names get their nearby space before longer gear callouts.
        self.text.sort_by_key(|l| (!l.badge, l.galley.text().len()));
        let positions: Option<Vec<_>> = self
            .text
            .iter()
            .map(|label| {
                let rect = self.place(label, &occupied)?;
                occupied.push(rect.expand(3.0));
                Some(rect)
            })
            .collect();
        let positions = positions.unwrap_or_else(|| {
            let mut cursor = self.bounds.left_top();
            let mut row_height = 0.0_f32;
            self.text
                .iter()
                .map(|label| {
                    let size = label.preferred.size();
                    if cursor.x + size.x > self.bounds.right() {
                        cursor.x = self.bounds.left();
                        cursor.y += row_height + 4.0;
                        row_height = 0.0;
                    }
                    let rect = Rect::from_min_size(cursor, size);
                    cursor.x += size.x + 4.0;
                    row_height = row_height.max(size.y);
                    rect
                })
                .collect()
        });
        for (label, rect) in self.text.iter().zip(&positions) {
            if rect.distance_to_pos(label.anchor) > if label.badge { 0.0 } else { 5.0 } {
                let edge = if label.badge {
                    rect.center() + (label.anchor - rect.center()).normalized() * 9.2
                } else {
                    rect.clamp(label.anchor)
                };
                sheet.line(label.anchor, edge, label.color.gamma_multiply(0.7), 0.75);
            }
        }
        for (label, rect) in self.text.iter().zip(positions) {
            let center = sheet.at(rect.center());
            if label.badge {
                sheet.p.circle(
                    center,
                    9.2 * sheet.zoom,
                    Color32::WHITE,
                    Stroke::new(1.3 * sheet.zoom, label.color),
                );
            } else {
                sheet.p.rect_filled(
                    Rect::from_two_pos(sheet.at(rect.min), sheet.at(rect.max)),
                    1.0,
                    Color32::WHITE,
                );
            }
            sheet.p.galley(
                center - label.galley.size() * 0.5,
                label.galley.clone(),
                label.color,
            );
        }
    }
}
