use super::{Align2, Color32, DIM, INK, Outline, Pos2, Rect, Sheet, Vec2, egui, f, pos2, vec2};

type Contact = (&'static str, Pos2);

fn clusters(points: &[Contact], threshold: f32) -> Vec<Vec<Contact>> {
    let mut groups = Vec::new();
    let mut visited = vec![false; points.len()];
    for (i, &first) in points.iter().enumerate() {
        if visited[i] {
            continue;
        }
        visited[i] = true;
        let mut group = vec![first];
        let mut next = 0;
        while next < group.len() {
            for (j, &contact) in points.iter().enumerate() {
                if !visited[j] && contact.1.distance(group[next].1) < threshold {
                    visited[j] = true;
                    group.push(contact);
                }
            }
            next += 1;
        }
        if group.len() > 1 {
            groups.push(group);
        }
    }
    groups
}

pub(super) fn show(
    ui: &mut egui::Ui,
    contacts: &[Contact],
    outlines: &[(Outline, Color32)],
    k: f32,
    zoom: f32,
) {
    let groups = clusters(contacts, 12.0 / zoom);
    if groups.is_empty() {
        return;
    }
    let width = ui.available_width();
    let (page, _) = ui.allocate_exact_size(vec2(width, 145.0 * zoom), egui::Sense::hover());
    ui.painter().rect_filled(page, 0.0, Color32::WHITE);
    let cell_width = width / (zoom * groups.len() as f32);
    for (index, group) in groups.iter().enumerate() {
        let origin = page.min + vec2(index as f32 * cell_width * zoom, 0.0);
        let mut s = Sheet {
            p: ui.painter_at(page),
            origin,
            zoom,
            labels: Default::default(),
        };
        let area = Rect::from_min_max(pos2(12.0, 28.0), pos2(cell_width - 12.0, 118.0));
        let bounds = Rect::from_points(&group.iter().map(|p| p.1).collect::<Vec<_>>());
        let mut shortest = f32::INFINITY;
        let mut pair = ("", "");
        for (i, a) in group.iter().enumerate() {
            for b in &group[i + 1..] {
                let d = a.1.distance(b.1);
                if d > 0.0 && d < shortest {
                    shortest = d;
                    pair = (a.0, b.0);
                }
            }
        }
        let scale = (28.0 / shortest)
            .min((area.width() - 65.0) / bounds.width().max(0.001))
            .min((area.height() - 36.0) / bounds.height().max(0.001))
            .max(1.0);
        let source = Rect::from_center_size(bounds.center(), area.size() / scale);
        let project = |p: Pos2| area.center() + (p - bounds.center()) * scale;
        let names = group.iter().map(|c| c.0).collect::<Vec<_>>().join(", ");
        s.text(
            pos2(12.0, 12.0),
            Align2::LEFT_CENTER,
            &format!("Увеличенный узел {names}    ×{}", f64::from(scale).round()),
            14.0,
            INK,
        );
        let clip = Rect::from_two_pos(s.at(area.min), s.at(area.max));
        s.p = ui.painter_at(clip);
        s.diagram(area.shrink(2.0), |s| {
            for (outline, color) in outlines {
                if !outline.crosses(source) {
                    continue;
                }
                match *outline {
                    Outline::Edge(a, b) => s.line(project(a), project(b), *color, 1.1),
                    Outline::Circle(center, radius) if radius > 4.0 => {
                        // Tessellate only the visible arc, even at a high local magnification.
                        let offset = source.center() - center;
                        let half = source.size().length() * 0.5;
                        let delta = if offset.length() <= half {
                            std::f32::consts::PI
                        } else {
                            (half / offset.length()).asin()
                        };
                        let start = offset.angle() - delta;
                        let n = (2.0 * delta * radius * scale / 3.0)
                            .ceil()
                            .clamp(2.0, 600.0) as usize;
                        let arc = |i: usize| {
                            project(
                                center
                                    + Vec2::angled(start + 2.0 * delta * i as f32 / n as f32)
                                        * radius,
                            )
                        };
                        for i in 0..n {
                            s.line(arc(i), arc(i + 1), *color, 1.1);
                        }
                    }
                    Outline::Circle(..) => {}
                }
            }
            for &(name, point) in group {
                let at = project(point);
                s.dot(at, INK);
                s.note(
                    at,
                    at + vec2(8.0, -10.0),
                    Align2::CENTER_CENTER,
                    name,
                    14.0,
                    INK,
                );
            }
        });
        s.p = ui.painter_at(page);
        if shortest.is_finite() {
            s.text(
                pos2(12.0, 132.0),
                Align2::LEFT_CENTER,
                &format!(
                    "{}{} = {} мм на основном плане",
                    pair.0,
                    pair.1,
                    f(f64::from(shortest / k))
                ),
                13.0,
                DIM,
            );
        }
    }
}
