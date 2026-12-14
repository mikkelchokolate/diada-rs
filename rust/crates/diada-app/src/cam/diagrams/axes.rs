use super::super::sheet::Sheet;
use super::super::*;
use egui::{Pos2, Rect};

#[derive(Clone, Copy, Debug)]
pub(super) struct Scale {
    pub step: f64,
    pub ticks: usize,
}

impl Scale {
    pub fn fit(maximum: f64, target: f64) -> Self {
        let step = sheet::graduation(maximum / target);
        let ticks = ((maximum / step - 1e-10).ceil() as usize).max(1);
        Self { step, ticks }
    }

    pub fn max(self) -> f64 {
        self.step * self.ticks as f64
    }

    pub fn radians(span: f64, width: f32) -> Self {
        Self::fit(span, (f64::from(width) / 63.).clamp(4., 8.))
    }

    pub fn count_through(self, length: f64) -> usize {
        ((length / self.step - 1e-10).ceil() as usize).min(self.ticks)
    }

    pub fn label(self, tick: isize) -> String {
        sheet::tick_label(self.step, tick)
    }

    pub fn x(self, r: Rect, a: f64) -> f32 {
        r.left() + r.width() * (a / self.max()) as f32
    }

    pub fn active(self, mut r: Rect, end: f64) -> Rect {
        r.max.x = self.x(r, end);
        r
    }

    pub fn draw_axis(self, s: &mut Sheet, r: Rect, start: f64, extent: f64, reverse: bool) {
        let y = if reverse { r.top() } else { r.bottom() };
        let dir = if reverse { -1. } else { 1. };
        let first = self.x(r, start);
        let x = |i: usize| first + dir * r.width() * i as f32 / self.ticks as f32;
        let count = self.count_through(extent);
        for i in 0..=count {
            let at = pos2(x(i), y);
            if at.x < r.left() - 0.1 || at.x > r.right() + 0.1 {
                continue;
            }
            s.line(at, at + vec2(0., dir * 5.), Stroke::new(1., MUTED));
            s.text(
                at + vec2(0., dir * 15.),
                Align2::CENTER_CENTER,
                self.label(i as isize),
                if s.paper { 15. } else { 12. },
                MUTED,
            );
        }
        let mid = pos2(r.center().x, y + dir * if s.paper { 38. } else { 33. });
        let text = if reverse {
            "φ₁рев, рад"
        } else {
            "φ₁осн, рад"
        };
        let label = s.text(
            mid,
            Align2::CENTER_CENTER,
            text,
            if s.paper { 16. } else { 14. },
            INK,
        );
        let d = label.width() * 0.5 + 9.;
        s.arrow(
            mid + vec2(dir * d, 0.),
            mid + vec2(dir * (d + 36.), 0.),
            Stroke::new(1.05, INK),
        );
    }
}

pub(super) fn ordinate(s: &mut Sheet, zero: Pos2, value: Pos2, label: &str, dx: f32) {
    let len = zero.distance(value);
    if len < 0.1 {
        return;
    }
    let ink = Stroke::new(1., MUTED);
    let mid = zero.lerp(value, 0.5);
    if len >= 19. {
        s.arrow(mid, zero, ink);
        s.arrow(mid, value, ink);
    } else {
        s.line(zero, value, ink);
        s.arrow(value + (value - zero).normalized() * 12., value, ink);
    }
    s.note(
        mid,
        vec2(dx, if value.y < zero.y { -10. } else { 10. }),
        label,
        INK,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn angle_labels_follow_the_active_phases_and_preserve_the_true_endpoint() {
        let c = condition::spec_75v().cycle;
        let r = Rect::from_min_size(pos2(71., 30.), vec2(876., 340.));
        let axis = Scale::radians(c.work(), r.width());
        assert_eq!(axis.max(), 3.);
        let labels: Vec<_> = (0..=axis.count_through(c.rise.to_radians()))
            .map(|i| axis.label(i as isize))
            .collect();
        assert_eq!(labels, ["0", "0,5", "1", "1,5"]);
        assert_eq!(axis.count_through(c.fall.to_radians()), 3);
        assert!(axis.x(r, c.work()) < r.right());
        let pick = axis.active(r, c.work());
        for i in 0..=155 {
            let q = (i as f64).to_radians();
            let recovered = f64::from((axis.x(r, q) - pick.left()) / pick.width()) * c.work();
            assert!((recovered - q).abs() < 4e-7);
        }
    }

    #[test]
    fn scales_are_readable_for_different_travel_angles_and_units() {
        for high in [
            0.00000241,
            0.032,
            0.07996,
            0.64,
            1.,
            3.872,
            std::f64::consts::TAU,
            23234.,
        ] {
            for target in [2., 3., 5., 8.] {
                let scale = Scale::fit(high, target);
                assert!(scale.max() + 1e-10 >= high && scale.ticks <= target.ceil() as usize);
                for i in 1..=scale.ticks as isize {
                    assert_ne!(scale.label(i), scale.label(i - 1));
                }
            }
        }
        assert_eq!(Scale::fit(0.032, 4.).label(3), "0,03");
        assert_eq!(Scale::fit(0.07996, 2.).label(-1), "-0,05");
    }
}
