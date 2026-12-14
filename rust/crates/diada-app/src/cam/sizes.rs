const SMALL: [f64; 40] = [
    1., 1.05, 1.1, 1.15, 1.2, 1.3, 1.4, 1.5, 1.6, 1.7, 1.8, 1.9, 2., 2.1, 2.2, 2.4, 2.5, 2.6, 2.8,
    3., 3.2, 3.4, 3.6, 3.8, 4., 4.2, 4.5, 4.8, 5., 5.3, 5.6, 6., 6.3, 6.7, 7.1, 7.5, 8., 8.5, 9.,
    9.5,
];

const LARGE: [f64; 40] = [
    1000., 1060., 1120., 1180., 1250., 1320., 1400., 1500., 1600., 1700., 1800., 1900., 2000.,
    2120., 2240., 2360., 2500., 2650., 2800., 3000., 3150., 3350., 3550., 3750., 4000., 4250.,
    4500., 4750., 5000., 5300., 5600., 6000., 6300., 6700., 7100., 7500., 8000., 8500., 9000.,
    9500.,
];

pub fn ra40(start: f64) -> impl Iterator<Item = f64> {
    [0.1, 1., 10., 100.]
        .into_iter()
        .flat_map(|scale| {
            SMALL.into_iter().map(move |x| {
                let raw = x * scale;
                if scale == 100. && (x == 1.15 || x == 1.2) {
                    if x == 1.15 { 120. } else { 125. }
                } else {
                    (raw * 1000.).round() / 1000.
                }
            })
        })
        .chain(LARGE)
        .chain([10000.])
        .filter(move |x| *x + 1e-9 >= start)
}

#[derive(Clone, Copy, PartialEq, Debug, Default, serde::Serialize, serde::Deserialize)]
pub enum Roller {
    #[default]
    Bearing,
    Ra40,
    Manual(f64),
    Point,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bearing {
    pub id: &'static str,
    pub bore: f64,
    pub diameter: f64,
    pub width: f64,
}

fn bearing(min_d: f64) -> Option<Bearing> {
    [
        ("1/1,5", 1.5, 6., 2.5),
        ("12", 2., 7., 2.8),
        ("1/2,5", 2.5, 8., 2.8),
        ("13", 3., 9., 3.),
        ("14", 4., 12., 4.),
        ("15", 5., 14., 5.),
        ("16", 6., 17., 6.),
        ("17", 7., 19., 6.),
        ("18", 8., 22., 7.),
        ("19", 9., 24., 7.),
        ("100", 10., 26., 8.),
        ("101", 12., 28., 8.),
        ("102", 15., 32., 9.),
        ("103", 17., 35., 10.),
        ("104", 20., 42., 12.),
        ("1/22", 22., 44., 12.),
        ("105", 25., 47., 12.),
        ("1/28", 28., 52., 12.),
        ("106", 30., 55., 13.),
        ("1/32", 32., 58., 13.),
        ("107", 35., 62., 14.),
        ("108", 40., 68., 15.),
        ("109", 45., 75., 16.),
        ("110", 50., 80., 16.),
        ("111", 55., 90., 18.),
        ("112", 60., 95., 18.),
        ("113", 65., 100., 18.),
        ("114", 70., 110., 20.),
        ("115", 75., 115., 20.),
        ("116", 80., 125., 22.),
        ("117", 85., 130., 22.),
        ("118", 90., 140., 24.),
        ("119", 95., 145., 24.),
        ("120", 100., 150., 24.),
        ("121", 105., 160., 26.),
    ]
    .into_iter()
    .find(|&(_, _, d, _)| d >= min_d)
    .map(|(id, bore, diameter, width)| Bearing {
        id,
        bore,
        diameter,
        width,
    })
}

impl Roller {
    pub fn select(self, r0: f64, rho: f64) -> Option<(f64, Option<Bearing>)> {
        let minimum = 0.25 * r0;
        match self {
            Self::Bearing => {
                if let Some(b) = bearing(2. * minimum)
                    && b.diameter / 2. <= 0.4 * r0
                    && b.diameter / 2. < 0.7 * rho
                {
                    return Some((b.diameter / 2., Some(b)));
                }
                Self::Ra40.select(r0, rho)
            }
            Self::Ra40 => ra40(minimum)
                .next()
                .filter(|&r| r <= 0.4 * r0 && r < 0.7 * rho)
                .map(|r| (r, None)),
            Self::Manual(r) => Some((r, None)),
            Self::Point => Some((0., None)),
        }
    }
}
