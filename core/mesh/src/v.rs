use engine_core_base::fm;

pub type V2 = [f32; 2];
pub type V3 = [f32; 3];
pub const X: V3 = [1.0, 0.0, 0.0];
pub const Y: V3 = [0.0, 1.0, 0.0];
pub const Z: V3 = [0.0, 0.0, 1.0];

#[inline]
pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
#[inline]
pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
#[inline]
pub fn mul(a: V3, s: f32) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
#[inline]
pub fn madd(a: V3, b: V3, s: f32) -> V3 {
    [a[0] + b[0] * s, a[1] + b[1] * s, a[2] + b[2] * s]
}
#[inline]
pub fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
#[inline]
pub fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
#[inline]
pub fn len(a: V3) -> f32 {
    fm::sqrtf(dot(a, a))
}
#[inline]
pub fn dist(a: V3, b: V3) -> f32 {
    len(sub(a, b))
}
#[inline]
pub fn norm(a: V3) -> V3 {
    let l = len(a);
    if l > 1e-20 { mul(a, 1.0 / l) } else { [0.0; 3] }
}
#[inline]
pub fn norm_or(a: V3, d: V3) -> V3 {
    let l = len(a);
    if l > 1e-20 { mul(a, 1.0 / l) } else { d }
}
#[inline]
pub fn lerp(a: V3, b: V3, t: f32) -> V3 {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}
#[inline]
pub fn vmin(a: V3, b: V3) -> V3 {
    [if b[0] < a[0] { b[0] } else { a[0] }, if b[1] < a[1] { b[1] } else { a[1] }, if b[2] < a[2] { b[2] } else { a[2] }]
}
#[inline]
pub fn vmax(a: V3, b: V3) -> V3 {
    [if b[0] > a[0] { b[0] } else { a[0] }, if b[1] > a[1] { b[1] } else { a[1] }, if b[2] > a[2] { b[2] } else { a[2] }]
}
#[inline]
pub fn rad(deg: f32) -> f32 {
    deg * (fm::PIF / 180.0)
}
pub fn perp(n: V3) -> V3 {
    let a = if fm::absf(n[1]) < 0.9 { Y } else { X };
    norm(cross(a, n))
}
pub fn rotate(v: V3, k: V3, deg: f32) -> V3 {
    let (s, c) = (fm::sinf(rad(deg)), fm::cosf(rad(deg)));
    add(add(mul(v, c), mul(cross(k, v), s)), mul(k, dot(k, v) * (1.0 - c)))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Xf {
    pub x: V3,
    pub y: V3,
    pub z: V3,
    pub t: V3,
}

impl Xf {
    pub const ID: Xf = Xf { x: X, y: Y, z: Z, t: [0.0; 3] };

    pub fn translate(t: V3) -> Xf {
        Xf { t, ..Xf::ID }
    }
    pub fn scale(s: V3) -> Xf {
        Xf { x: [s[0], 0.0, 0.0], y: [0.0, s[1], 0.0], z: [0.0, 0.0, s[2]], t: [0.0; 3] }
    }
    pub fn rotate(axis: V3, deg: f32) -> Xf {
        let k = norm_or(axis, Y);
        Xf { x: rotate(X, k, deg), y: rotate(Y, k, deg), z: rotate(Z, k, deg), t: [0.0; 3] }
    }
    pub fn euler(d: V3) -> Xf {
        Xf::rotate(Z, d[2]).mul(Xf::rotate(Y, d[1])).mul(Xf::rotate(X, d[0]))
    }
    pub fn trs(t: V3, euler_deg: V3, s: V3) -> Xf {
        Xf::translate(t).mul(Xf::euler(euler_deg)).mul(Xf::scale(s))
    }
    pub fn mul(self, b: Xf) -> Xf {
        Xf { x: self.dir(b.x), y: self.dir(b.y), z: self.dir(b.z), t: self.point(b.t) }
    }
    #[inline]
    pub fn dir(self, v: V3) -> V3 {
        [
            self.x[0] * v[0] + self.y[0] * v[1] + self.z[0] * v[2],
            self.x[1] * v[0] + self.y[1] * v[1] + self.z[1] * v[2],
            self.x[2] * v[0] + self.y[2] * v[1] + self.z[2] * v[2],
        ]
    }
    #[inline]
    pub fn point(self, p: V3) -> V3 {
        add(self.dir(p), self.t)
    }
    pub fn det(self) -> f32 {
        dot(self.x, cross(self.y, self.z))
    }
    pub fn normal(self, n: V3) -> V3 {
        let (cx, cy, cz) = (cross(self.y, self.z), cross(self.z, self.x), cross(self.x, self.y));
        let v = add(add(mul(cx, n[0]), mul(cy, n[1])), mul(cz, n[2]));
        norm(if self.det() < 0.0 { mul(v, -1.0) } else { v })
    }
    pub fn inverse(self) -> Option<Xf> {
        let d = self.det();
        if fm::absf(d) < 1e-20 {
            return None;
        }
        let (cx, cy, cz) = (cross(self.y, self.z), cross(self.z, self.x), cross(self.x, self.y));
        let k = 1.0 / d;
        let m = Xf { x: [cx[0] * k, cy[0] * k, cz[0] * k], y: [cx[1] * k, cy[1] * k, cz[1] * k], z: [cx[2] * k, cy[2] * k, cz[2] * k], t: [0.0; 3] };
        Some(Xf { t: mul(m.dir(self.t), -1.0), ..m })
    }
}
