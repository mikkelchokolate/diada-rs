use super::geometry::*;
use super::motion::*;
use super::sizes::*;
use super::synthesis::*;
use std::f64::consts::TAU;

fn close(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{actual} vs {expected} ± {tolerance}"
    );
}

#[test]
fn variant_75v_matches_the_coursework() {
    let spec = Spec::default();
    let c = spec.cycle;
    close(c.omega(), 47.12389, 1e-5);
    close(c.work(), 2.70526, 1e-5);
    close(c.at(0.).a, 59.97, 0.01);
    let at = |q: f64| c.at(q.to_radians());
    let m = at(15.5);
    close(m.s, 2.29, 0.01);
    close(m.v, 17.3, 0.1);
    close(m.a, 68., 0.1);
    close(at(38.75).v, 47.32, 0.01);
    close(at(116.25).v, -47.32, 0.01);
    close(at(38.75).s, 15.2381, 1e-4);
    close(at(77.5).s, 32., 1e-12);
    close(at(155.).a, 0., 1e-12);
    let sol = calculate(spec).unwrap();
    let l = sol.layout;
    close(sol.region.apex.x, 109.1, 0.1);
    close(sol.region.apex.y, -51.6, 0.1);
    close(sol.region.apex.len(), 120.7, 0.1);
    close(sol.region.r_min, 52.4, 0.1);
    close(sol.r_limit, 56.3, 0.1);
    close(l.axis(), 125., 1e-8);
    close(l.r0, 60., 1e-8);
    close(l.initial_angle(), 0.4928, 1e-4);
    close(sol.peak.1.to_degrees(), -32.26, 0.01);
    close(sol.peak.0.to_degrees(), 116.25, 1e-5);
    close(sol.rho, 44.69, 0.01);
    assert_eq!(sol.bearing.unwrap().id, "102");
    assert_eq!(sol.roller, 16.);
    let p = l.profile(77.5_f64.to_radians(), at(77.5));
    let k = p.contact(l.sign, sol.roller);
    close(p.pitch.x, 58.7, 0.05);
    close(p.pitch.y, 70.6, 0.05);
    close(k.x, 48.5, 0.05);
    close(k.y, 58.3, 0.05);
    assert_eq!(sol.warning(spec), None);
    let trial = Spec {
        manual: Some((125., 56.)),
        ..spec
    };
    let small = calculate(trial).unwrap();
    close(small.layout.pressure(at(38.75)).to_degrees(), 35.23, 0.01);
    assert!(small.warning(trial).unwrap().contains("давления"));
}

#[test]
fn the_eight_laws_are_integrated_on_both_branches() {
    for shape in Shape::ALL {
        let law = Law {
            shape,
            split: 0.36,
            coast: 0.12,
            ratio: 1.75,
        };
        close(law.normalized(0.).s, 0., 1e-12);
        close(law.normalized(1.).s, 1., 1e-12);
        let h = 1e-6;
        for i in 1..100 {
            let u = i as f64 / 100.;
            let m = law.normalized(u);
            let left = law.normalized(u - h);
            let right = law.normalized(u + h);
            close((right.s - left.s) / (2. * h), m.v, 2e-6);
            close((right.v - left.v) / (2. * h), m.a, 2e-6);
        }
        let (p, b) = law.spans();
        for u in [p, 1. - b] {
            let left = law.normalized(u - h * h);
            let right = law.normalized(u + h * h);
            close(left.s, right.s, 1e-10);
            close(left.v, right.v, 1e-10);
        }
    }
}

#[test]
fn dwell_and_unequal_phases_use_their_own_law_and_scale() {
    let c = Cycle {
        rise: 120.,
        dwell: 15.,
        fall: 75.,
        down: Law {
            shape: Shape::Sine,
            ..Law::default()
        },
        ..Cycle::default()
    };
    assert_eq!(c.phase(122_f64.to_radians()), Phase::Far);
    let at = |q: f64| c.at(q.to_radians());
    close(at(121.).s, 32., 1e-10);
    close(at(121.).v, 0., 1e-10);
    close(at(121.).a, 0., 1e-10);
    close(at(172.5).s, 16., 1e-10);
    close(at(172.5).v, -64. / 75_f64.to_radians(), 1e-10);
    close(at(230.).s, 0., 1e-10);
    close(at(360.).v, 0., 1e-10);
    close(at(360.).a, 0., 1e-10);
    assert!(Cycle { rise: 300., ..c }.validate().is_err());
    assert!(Cycle { dwell: -1., ..c }.validate().is_err());
    assert!(Cycle { fall: 0., ..c }.validate().is_err());
}

#[test]
fn both_directions_and_followers_maintain_roller_contact() {
    for follower in [
        Follower::Rocker { arm: 100. },
        Follower::Translating { offset: Some(-12.) },
        Follower::Translating { offset: Some(0.) },
        Follower::Translating { offset: None },
    ] {
        for clockwise in [true, false] {
            let spec = Spec {
                follower,
                clockwise,
                ..Spec::default()
            };
            let c = spec.cycle;
            let sol = calculate(spec).unwrap();
            let l = sol.layout;
            assert_eq!(sol.warning(spec), None, "{spec:?}");
            let eps = 1e-5;
            for i in 0..=720 {
                let q = TAU * i as f64 / 720.;
                let m = c.at(q);
                let p = l.profile(q, m);
                let k = p.contact(l.sign, sol.roller);
                let center = p.pitch.rotate(l.sign * q);
                close((center - l.position(m.s)).len(), 0., 1e-9);
                close((k - p.pitch).len(), sol.roller, 1e-9);
                close(p.tangent.dot(k - p.pitch), 0., 1e-9);
                assert!(l.pressure(m).abs() <= spec.limit.to_radians() + 1e-8);
                if c.knots().iter().any(|a| (a - q).abs() < 2. * eps) {
                    continue;
                }
                let left = l.profile(q - eps, c.at(q - eps));
                let right = l.profile(q + eps, c.at(q + eps));
                close(
                    ((right.pitch - left.pitch) * (0.5 / eps) - p.tangent).len(),
                    0.,
                    1e-6,
                );
                close(
                    ((right.tangent - left.tangent) * (0.5 / eps) - p.second).len(),
                    0.,
                    1e-6,
                );
            }
            close(
                (l.profile(0., c.at(0.)).pitch - l.profile(TAU, c.at(TAU)).pitch).len(),
                0.,
                1e-8,
            );
        }
    }
}

#[test]
fn roller_rules_keep_the_strict_curvature_limit() {
    assert_eq!(Roller::Ra40.select(60., 100.).unwrap().0, 15.);
    assert_eq!(Roller::Bearing.select(60., 100.).unwrap().0, 16.);
    assert_eq!(Roller::Bearing.select(60., 15. / 0.7), None);
    for (x, y) in [
        (0.8, 0.8),
        (11.3, 11.5),
        (56.3, 60.),
        (112., 120.),
        (121., 125.),
        (1111., 1120.),
    ] {
        assert_eq!(ra40(x).next(), Some(y));
    }
}

fn lecture_pressure(spec: Spec, axis: Point, m: Motion) -> f64 {
    match spec.follower {
        Follower::Translating { .. } => {
            let e = -axis.x;
            let h = -axis.y + m.s;
            let shift = if spec.clockwise { e } else { -e };
            ((m.v + shift) / h).atan()
        }
        Follower::Rocker { arm } => {
            let a = axis.len();
            let phi = (-axis.y / a).asin() + m.s / arm;
            let gap = arm - a * phi.cos();
            ((m.v + if spec.clockwise { gap } else { -gap }) / (a * phi.sin())).atan()
        }
    }
}

#[test]
fn the_two_families_of_rays_follow_the_limiting_positions() {
    let spec = Spec::default();
    let sol = calculate(spec).unwrap();
    let [a, b] = sol.region.borders;
    for (line, side, percent) in [
        (a, 1., [19., 22., 25., 28., 31.]),
        (b, -1., [81., 78., 75., 72., 69.]),
    ] {
        for (ray, t) in line.family(spec, side).into_iter().zip(percent) {
            close(ray.q.to_degrees(), 1.55 * t, 1e-6);
            let m = spec.cycle.at(ray.q);
            let tangent = unit(m.s / 100.).normal();
            close(ray.normal.dot(tangent), 35_f64.to_radians().sin(), 1e-10);
            close((ray.d - spec.follower.b(m.s)).len(), m.v.abs(), 1e-8);
            assert!(ray.distance(sol.region.apex) <= 1e-7);
        }
    }
    let mut asym = spec;
    asym.cycle.up.shape = Shape::Sine;
    asym.cycle.up.split = 0.36;
    asym.cycle.down.shape = Shape::Harmonic;
    asym.cycle.rise = 111.;
    asym.cycle.fall = 90.;
    asym.follower = Follower::Translating { offset: None };
    let other = calculate(asym).unwrap();
    let first = other.region.borders[0];
    assert!((first.q.to_degrees() - 0.36 * 111.).abs() > 1.);
    for ray in first.family(asym, 1.) {
        assert_eq!(ray.normal, first.normal);
    }
}

#[test]
fn diagram_intersections_and_pressure_match_lecture_equations_in_160_cases() {
    let mut count = 0;
    for (i, shape) in Shape::ALL.into_iter().enumerate() {
        for follower in [
            Follower::Rocker { arm: 105. },
            Follower::Translating { offset: Some(-9.) },
            Follower::Translating { offset: Some(0.) },
            Follower::Translating { offset: Some(9.) },
            Follower::Translating { offset: None },
        ] {
            for reversible in [false, true] {
                for clockwise in [false, true] {
                    let c = Cycle {
                        lift: 28.,
                        rise: 93.7,
                        dwell: 17.2,
                        fall: 72.4,
                        up: Law {
                            shape,
                            split: 0.43,
                            coast: 0.08,
                            ratio: 1.75,
                        },
                        down: Law {
                            shape: Shape::ALL[(i + 3) % Shape::ALL.len()],
                            split: 0.61,
                            coast: 0.,
                            ratio: 0.67,
                        },
                        ..Cycle::default()
                    };
                    let spec = Spec {
                        cycle: c,
                        follower,
                        clockwise,
                        reversible,
                        ..Spec::default()
                    };
                    let sol = calculate(spec).unwrap_or_else(|e| panic!("{spec:?} {e}"));
                    assert_eq!(sol.directions.is_some(), reversible);
                    let mut lo = f64::INFINITY;
                    let mut hi = f64::NEG_INFINITY;
                    let mut max = 0_f64;
                    for returning in [false, true] {
                        for i in 0..=2002 {
                            let m = match i {
                                2001 => Motion::default(),
                                2002 => Motion {
                                    s: c.lift,
                                    ..Motion::default()
                                },
                                _ => c.branch(returning, i as f64 / 2000.).1,
                            };
                            let t = lecture_pressure(spec, sol.layout.center, m);
                            close(sol.layout.pressure(m), t, 1e-11);
                            if returning && !reversible {
                                continue;
                            }
                            let angle = lecture_pressure(spec, sol.region.apex, m).to_degrees();
                            lo = lo.min(angle);
                            hi = hi.max(angle);
                            max = max.max(t.abs());
                            if let Some(regions) = &sol.directions {
                                let own = &regions[usize::from(clockwise != returning)];
                                let theta = lecture_pressure(spec, own.apex, m);
                                assert!(
                                    theta.abs() <= spec.limit.to_radians() + 1e-7,
                                    "{spec:?} {}",
                                    theta.to_degrees()
                                );
                            }
                        }
                    }
                    assert!(max <= spec.limit.to_radians() + 1e-7, "{spec:?}");
                    assert!(sol.peak.1.abs() + 1e-7 >= max, "{spec:?}");
                    close(lo, -spec.limit, 0.06);
                    close(hi, spec.limit, 0.06);
                    for b in sol.region.borders {
                        close(b.distance(sol.region.apex), 0., 1e-6);
                        assert!(b.distance(sol.region.apex + b.normal * 0.1) > 0.09999);
                    }
                    count += 1;
                }
            }
        }
    }
    assert_eq!(count, 160);
}

#[test]
fn roller_selection_rechecks_pressure_after_increasing_the_pitch_radius() {
    let spec = Spec {
        cycle: Cycle {
            rise: 120.,
            fall: 35.,
            ..Cycle::default()
        },
        reversible: false,
        ..Spec::default()
    };
    let selected = calculate(spec).unwrap();
    assert!(selected.first_radius < selected.layout.r0);
    assert_eq!(selected.warning(spec), None);
    assert!(selected.roller < 0.7 * selected.rho);
    assert!(selected.peak.1.abs() < spec.limit.to_radians());
    let fixed = Spec {
        manual: Some((125., 60.)),
        ..spec
    };
    let trial = calculate(fixed).unwrap();
    close(trial.layout.r0, 60., 1e-12);
    assert!(!trial.roller_found);
    assert!(!trial.can_draw_contact(fixed));
    assert!(trial.warning(fixed).unwrap().contains("нет ролика"));
}

#[test]
fn hard_impacts_keep_the_two_limits_and_block_an_ambiguous_contact_normal() {
    let mut spec = Spec::default();
    spec.cycle.down.shape = Shape::Uniform;
    spec.cycle.dwell = 30.;
    let c = spec.cycle;
    let down = c.moving(&c.samples(360), true);
    close(down[0].0, down[1].0, 1e-12);
    assert_eq!(down[0].1.v, 0.);
    assert!(down[1].1.v < 0.);
    assert_eq!(down.last().unwrap().1.v, 0.);
    let sol = calculate(spec).unwrap();
    assert!(!sol.can_draw_contact(spec));
    assert!(sol.warning(spec).unwrap().contains("скачком"));
    let point = Spec {
        roller: Roller::Point,
        ..spec
    };
    let sol = calculate(point).unwrap();
    assert!(sol.can_draw_contact(point));
    assert_eq!(sol.roller, 0.);
}

#[test]
fn stations_include_both_sides_of_a_long_dwell_and_a_short_return() {
    let c = Cycle {
        rise: 103.5,
        dwell: 212.05,
        fall: 3.75,
        ..Cycle::default()
    };
    let angles = c.stations().collect::<Vec<_>>();
    assert_eq!(angles.len(), 14);
    for (index, degrees) in [(0, 0.), (6, 103.5), (7, 315.55), (10, 317.425), (13, 319.3)] {
        close(angles[index].to_degrees(), degrees, 1e-10);
    }
    assert!(angles.windows(2).all(|pair| pair[0] < pair[1]));
    assert_eq!(Cycle::default().stations().count(), 13);
}

#[test]
fn switching_laws_does_not_depend_on_hidden_fields() {
    let mut spec = Spec::default();
    spec.cycle.up.ratio = 0.;
    assert!(calculate(spec).is_err());
    spec.cycle.up.shape = Shape::Sine;
    assert!(calculate(spec).is_ok());
    spec.cycle.up.coast = 1.;
    spec.cycle.up.split = -0.2;
    assert!(calculate(spec).is_err());
    spec.cycle.up.shape = Shape::Uniform;
    assert!(calculate(spec).is_ok());
    let m = spec.cycle.up.normalized(0.37);
    assert_eq!((m.s, m.v, m.a), (0.37, 1., 0.));
}

#[test]
fn the_rounded_axis_intersects_the_region_between_two_pressure_limits() {
    let spec = Spec::default();
    let sol = calculate(spec).unwrap();
    let hi = sol.r_upper.unwrap();
    close(hi, 82.877465, 1e-5);
    for (r, inside) in [
        (sol.r_limit - 0.01, false),
        (sol.r_limit + 0.01, true),
        (hi - 0.01, true),
        (hi + 0.01, false),
    ] {
        let trial = Spec {
            manual: Some((125., r)),
            roller: Roller::Point,
            ..spec
        };
        let layout = calculate(trial).unwrap().layout;
        let max = trial
            .cycle
            .samples(36000)
            .into_iter()
            .map(|(_, m)| lecture_pressure(spec, layout.center, m).to_degrees().abs())
            .fold(0., f64::max);
        assert_eq!(max <= spec.limit, inside, "r = {r}, maximum {max}");
    }
}
