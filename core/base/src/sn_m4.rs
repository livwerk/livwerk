use crate::sn::V3;
use core::ops::{Add, Mul, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct M4 {
    pub m11: f32,
    pub m12: f32,
    pub m13: f32,
    pub m14: f32,
    pub m21: f32,
    pub m22: f32,
    pub m23: f32,
    pub m24: f32,
    pub m31: f32,
    pub m32: f32,
    pub m33: f32,
    pub m34: f32,
    pub m41: f32,
    pub m42: f32,
    pub m43: f32,
    pub m44: f32,
}

impl M4 {
    pub const IDENTITY: M4 = M4::new(1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0);

    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub const fn new(
        m11: f32,
        m12: f32,
        m13: f32,
        m14: f32,
        m21: f32,
        m22: f32,
        m23: f32,
        m24: f32,
        m31: f32,
        m32: f32,
        m33: f32,
        m34: f32,
        m41: f32,
        m42: f32,
        m43: f32,
        m44: f32,
    ) -> M4 {
        M4 { m11, m12, m13, m14, m21, m22, m23, m24, m31, m32, m33, m34, m41, m42, m43, m44 }
    }

    #[inline]
    pub const fn to_array(&self) -> [f32; 16] {
        [
            self.m11, self.m12, self.m13, self.m14, self.m21, self.m22, self.m23, self.m24, self.m31, self.m32, self.m33, self.m34, self.m41,
            self.m42, self.m43, self.m44,
        ]
    }

    #[inline]
    pub const fn from_array(a: [f32; 16]) -> M4 {
        M4::new(a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7], a[8], a[9], a[10], a[11], a[12], a[13], a[14], a[15])
    }

    #[inline]
    fn map2(a: &M4, b: &M4, f: impl Fn(f32, f32) -> f32) -> M4 {
        let (x, y) = (a.to_array(), b.to_array());
        M4::from_array(core::array::from_fn(|i| f(x[i], y[i])))
    }

    #[inline]
    pub fn transform(p: V3, m: &M4) -> V3 {
        V3::new(
            p.x * m.m11 + p.y * m.m21 + p.z * m.m31 + m.m41,
            p.x * m.m12 + p.y * m.m22 + p.z * m.m32 + m.m42,
            p.x * m.m13 + p.y * m.m23 + p.z * m.m33 + m.m43,
        )
    }
}

impl Add for M4 {
    type Output = M4;
    #[inline]
    fn add(self, b: M4) -> M4 {
        M4::map2(&self, &b, |x, y| x + y)
    }
}

impl Sub for M4 {
    type Output = M4;
    #[inline]
    fn sub(self, b: M4) -> M4 {
        M4::map2(&self, &b, |x, y| x - y)
    }
}

impl Mul<f32> for M4 {
    type Output = M4;
    #[inline]
    fn mul(self, s: f32) -> M4 {
        let x = self.to_array();
        M4::from_array(core::array::from_fn(|i| x[i] * s))
    }
}

impl Mul for M4 {
    type Output = M4;
    #[inline]
    fn mul(self, r: M4) -> M4 {
        let (a, b) = (self.to_array(), r.to_array());
        M4::from_array(core::array::from_fn(|i| {
            let (row, col) = (i / 4, i % 4);
            b[col] * a[row * 4] + b[4 + col] * a[row * 4 + 1] + b[8 + col] * a[row * 4 + 2] + b[12 + col] * a[row * 4 + 3]
        }))
    }
}
