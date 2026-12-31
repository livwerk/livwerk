use crate::fm;
pub use crate::sn_m4::M4;
use core::ops::{Add, Div, Mul, Neg, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V4 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quat {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}

impl V3 {
    pub const ZERO: V3 = V3::new(0.0, 0.0, 0.0);
    pub const ONE: V3 = V3::new(1.0, 1.0, 1.0);
    pub const UNIT_X: V3 = V3::new(1.0, 0.0, 0.0);
    pub const UNIT_Y: V3 = V3::new(0.0, 1.0, 0.0);
    pub const UNIT_Z: V3 = V3::new(0.0, 0.0, 1.0);

    #[inline]
    pub const fn new(x: f32, y: f32, z: f32) -> V3 {
        V3 { x, y, z }
    }

    #[inline]
    pub const fn splat(v: f32) -> V3 {
        V3 { x: v, y: v, z: v }
    }

    #[inline]
    pub fn dot(a: V3, b: V3) -> f32 {
        a.x * b.x + a.y * b.y + a.z * b.z
    }

    #[inline]
    pub fn cross(a: V3, b: V3) -> V3 {
        V3::new(a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x)
    }

    #[inline]
    pub fn length_squared(self) -> f32 {
        V3::dot(self, self)
    }

    #[inline]
    pub fn length(self) -> f32 {
        fm::sqrtf(self.length_squared())
    }

    #[inline]
    pub fn distance_squared(a: V3, b: V3) -> f32 {
        (a - b).length_squared()
    }

    #[inline]
    pub fn distance(a: V3, b: V3) -> f32 {
        fm::sqrtf(V3::distance_squared(a, b))
    }

    #[inline]
    pub fn normalize(v: V3) -> V3 {
        v / v.length()
    }

    #[inline]
    pub fn lerp(a: V3, b: V3, t: f32) -> V3 {
        a * (1.0 - t) + b * t
    }

    #[inline]
    pub fn min(a: V3, b: V3) -> V3 {
        V3::new(fm::minf(a.x, b.x), fm::minf(a.y, b.y), fm::minf(a.z, b.z))
    }

    #[inline]
    pub fn max(a: V3, b: V3) -> V3 {
        V3::new(fm::maxf(a.x, b.x), fm::maxf(a.y, b.y), fm::maxf(a.z, b.z))
    }

    #[inline]
    pub fn transform(v: V3, q: Quat) -> V3 {
        let x2 = q.x + q.x;
        let y2 = q.y + q.y;
        let z2 = q.z + q.z;
        let wx2 = q.w * x2;
        let wy2 = q.w * y2;
        let wz2 = q.w * z2;
        let xx2 = q.x * x2;
        let xy2 = q.x * y2;
        let xz2 = q.x * z2;
        let yy2 = q.y * y2;
        let yz2 = q.y * z2;
        let zz2 = q.z * z2;
        V3::new(
            v.x * (1.0 - yy2 - zz2) + v.y * (xy2 - wz2) + v.z * (xz2 + wy2),
            v.x * (xy2 + wz2) + v.y * (1.0 - xx2 - zz2) + v.z * (yz2 - wx2),
            v.x * (xz2 - wy2) + v.y * (yz2 + wx2) + v.z * (1.0 - xx2 - yy2),
        )
    }
}

impl Add for V3 {
    type Output = V3;
    #[inline]
    fn add(self, b: V3) -> V3 {
        V3::new(self.x + b.x, self.y + b.y, self.z + b.z)
    }
}
impl Sub for V3 {
    type Output = V3;
    #[inline]
    fn sub(self, b: V3) -> V3 {
        V3::new(self.x - b.x, self.y - b.y, self.z - b.z)
    }
}
impl Mul<f32> for V3 {
    type Output = V3;
    #[inline]
    fn mul(self, s: f32) -> V3 {
        V3::new(self.x * s, self.y * s, self.z * s)
    }
}
impl Mul<V3> for f32 {
    type Output = V3;
    #[inline]
    fn mul(self, v: V3) -> V3 {
        V3::new(v.x * self, v.y * self, v.z * self)
    }
}
impl Mul<V3> for V3 {
    type Output = V3;
    #[inline]
    fn mul(self, b: V3) -> V3 {
        V3::new(self.x * b.x, self.y * b.y, self.z * b.z)
    }
}
impl Div<f32> for V3 {
    type Output = V3;
    #[inline]
    fn div(self, s: f32) -> V3 {
        V3::new(self.x / s, self.y / s, self.z / s)
    }
}
impl Div<V3> for V3 {
    type Output = V3;
    #[inline]
    fn div(self, b: V3) -> V3 {
        V3::new(self.x / b.x, self.y / b.y, self.z / b.z)
    }
}
impl Neg for V3 {
    type Output = V3;
    #[inline]
    fn neg(self) -> V3 {
        V3::new(0.0 - self.x, 0.0 - self.y, 0.0 - self.z)
    }
}

impl V4 {
    pub const ZERO: V4 = V4::new(0.0, 0.0, 0.0, 0.0);

    #[inline]
    pub const fn new(x: f32, y: f32, z: f32, w: f32) -> V4 {
        V4 { x, y, z, w }
    }

    #[inline]
    pub fn dot(a: V4, b: V4) -> f32 {
        (a.x * b.x + a.y * b.y) + (a.z * b.z + a.w * b.w)
    }
}

impl Quat {
    pub const IDENTITY: Quat = Quat::new(0.0, 0.0, 0.0, 1.0);

    #[inline]
    pub const fn new(x: f32, y: f32, z: f32, w: f32) -> Quat {
        Quat { x, y, z, w }
    }

    #[inline]
    pub const fn from_parts(v: V3, w: f32) -> Quat {
        Quat { x: v.x, y: v.y, z: v.z, w }
    }

    #[inline]
    pub fn length_squared(self) -> f32 {
        Quat::dot(self, self)
    }

    #[inline]
    pub fn length(self) -> f32 {
        fm::sqrtf(self.length_squared())
    }

    #[inline]
    pub fn conjugate(q: Quat) -> Quat {
        Quat::new(-q.x, -q.y, -q.z, q.w)
    }

    #[inline]
    pub fn normalize(q: Quat) -> Quat {
        let len = q.length();
        Quat::new(q.x / len, q.y / len, q.z / len, q.w / len)
    }

    #[inline]
    pub fn inverse(q: Quat) -> Quat {
        let ls = q.length_squared();
        Quat::new(-q.x / ls, -q.y / ls, -q.z / ls, q.w / ls)
    }

    #[inline]
    pub fn dot(a: Quat, b: Quat) -> f32 {
        (a.x * b.x + a.y * b.y) + (a.z * b.z + a.w * b.w)
    }

    #[inline]
    pub fn create_from_axis_angle(axis: V3, angle: f32) -> Quat {
        let half = angle * 0.5;
        let s = fm::sinf(half);
        let c = fm::cosf(half);
        Quat::new(axis.x * s, axis.y * s, axis.z * s, c)
    }
}

impl Mul for Quat {
    type Output = Quat;
    #[inline]
    fn mul(self, b: Quat) -> Quat {
        let (q1x, q1y, q1z, q1w) = (self.x, self.y, self.z, self.w);
        let (q2x, q2y, q2z, q2w) = (b.x, b.y, b.z, b.w);
        let cx = q1y * q2z - q1z * q2y;
        let cy = q1z * q2x - q1x * q2z;
        let cz = q1x * q2y - q1y * q2x;
        let dot = q1x * q2x + q1y * q2y + q1z * q2z;
        Quat::new(q1x * q2w + q2x * q1w + cx, q1y * q2w + q2y * q1w + cy, q1z * q2w + q2z * q1w + cz, q1w * q2w - dot)
    }
}
