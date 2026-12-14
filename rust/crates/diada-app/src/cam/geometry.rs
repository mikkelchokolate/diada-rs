use super::motion::Motion;
use std::ops::{Add, Mul, Sub};

#[derive(Default, Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

pub const fn pt(x: f64, y: f64) -> Point {
    Point { x, y }
}

pub fn unit(a: f64) -> Point {
    pt(a.cos(), a.sin())
}

impl Point {
    pub fn rotate(self, a: f64) -> Self {
        let (s, c) = a.sin_cos();
        pt(self.x * c - self.y * s, self.x * s + self.y * c)
    }
    pub fn normal(self) -> Self {
        pt(-self.y, self.x)
    }
    pub fn dot(self, b: Self) -> f64 {
        self.x * b.x + self.y * b.y
    }
    pub fn len(self) -> f64 {
        self.x.hypot(self.y)
    }
    pub fn angle(self) -> f64 {
        self.y.atan2(self.x)
    }
}

impl Add for Point {
    type Output = Self;
    fn add(self, b: Self) -> Self {
        pt(self.x + b.x, self.y + b.y)
    }
}
impl Sub for Point {
    type Output = Self;
    fn sub(self, b: Self) -> Self {
        pt(self.x - b.x, self.y - b.y)
    }
}
impl Mul<f64> for Point {
    type Output = Self;
    fn mul(self, k: f64) -> Self {
        pt(self.x * k, self.y * k)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Follower {
    Rocker { arm: f64 },
    Translating { offset: Option<f64> },
}

impl Follower {
    pub fn swing(self, s: f64) -> f64 {
        match self {
            Self::Rocker { arm } => s / arm,
            Self::Translating { .. } => 0.,
        }
    }

    pub fn b(self, s: f64) -> Point {
        match self {
            Self::Rocker { arm } => unit(s / arm) * arm,
            Self::Translating { .. } => pt(0., s),
        }
    }

    pub fn d(self, m: Motion, sign: f64) -> Point {
        self.b(m.s) - unit(self.swing(m.s)) * (sign * m.v)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Layout {
    pub follower: Follower,
    pub sign: f64,
    pub center: Point,
    pub r0: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Profile {
    pub pitch: Point,
    pub tangent: Point,
    pub second: Point,
}

impl Profile {
    pub fn curvature(self, sign: f64) -> f64 {
        -sign * self.tangent.normal().dot(self.second) / self.tangent.len().powi(3)
    }

    pub fn contact(self, sign: f64, roller: f64) -> Point {
        self.pitch - self.tangent.normal() * (sign * roller / self.tangent.len())
    }
}

impl Layout {
    pub fn initial_angle(self) -> f64 {
        match self.follower {
            Follower::Rocker { .. } => -self.center.angle(),
            Follower::Translating { .. } => 0.,
        }
    }

    pub fn axis(self) -> f64 {
        match self.follower {
            Follower::Rocker { .. } => self.center.len(),
            Follower::Translating { .. } => -self.center.x,
        }
    }

    pub fn pressure(self, m: Motion) -> f64 {
        let radial = unit(self.follower.swing(m.s));
        let relative = self.center - self.follower.b(m.s);
        (m.v + self.sign * relative.dot(radial)).atan2(-relative.dot(radial.normal()))
    }

    pub fn position(self, s: f64) -> Point {
        (self.follower.b(s) - self.center).rotate(self.initial_angle())
    }

    pub fn profile(self, q: f64, m: Motion) -> Profile {
        let b = self.position(m.s);
        let direction = unit(self.initial_angle() + self.follower.swing(m.s));
        let v = direction.normal() * m.v;
        let a = direction.normal() * m.a - direction * (self.follower.swing(m.v) * m.v);
        let angle = -self.sign * q;
        Profile {
            pitch: b.rotate(angle),
            tangent: (v - b.normal() * self.sign).rotate(angle),
            second: (a - v.normal() * (2. * self.sign) - b).rotate(angle),
        }
    }
}
