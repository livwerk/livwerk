use engine_core_base::fm;
use engine_core_mesh::v::*;

pub type Q = [f32; 4];
pub const QID: Q = [0.0, 0.0, 0.0, 1.0];

pub fn axis_angle(axis: V3, deg: f32) -> Q {
    let k = norm_or(axis, Y);
    let h = rad(deg) * 0.5;
    let s = fm::sinf(h);
    [k[0] * s, k[1] * s, k[2] * s, fm::cosf(h)]
}

pub fn mul(a: Q, b: Q) -> Q {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}

pub fn normalize(q: Q) -> Q {
    let l = fm::sqrtf(q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]);
    if l > 1e-20 { [q[0] / l, q[1] / l, q[2] / l, q[3] / l] } else { QID }
}

pub fn euler(d: V3) -> Q {
    mul(axis_angle(Z, d[2]), mul(axis_angle(Y, d[1]), axis_angle(X, d[0])))
}

pub fn rotate(q: Q, v: V3) -> V3 {
    let u = [q[0], q[1], q[2]];
    let t = engine_core_mesh::v::mul(cross(u, v), 2.0);
    add(add(v, engine_core_mesh::v::mul(t, q[3])), cross(u, t))
}

pub fn to_xf(q: Q) -> Xf {
    Xf { x: rotate(q, X), y: rotate(q, Y), z: rotate(q, Z), t: [0.0; 3] }
}

pub fn from_basis(x: V3, y: V3, z: V3) -> Q {
    let (m00, m11, m22) = (x[0], y[1], z[2]);
    let tr = m00 + m11 + m22;
    let q = if tr > 0.0 {
        let s = fm::sqrtf(tr + 1.0) * 2.0;
        [(y[2] - z[1]) / s, (z[0] - x[2]) / s, (x[1] - y[0]) / s, 0.25 * s]
    } else if m00 > m11 && m00 > m22 {
        let s = fm::sqrtf(1.0 + m00 - m11 - m22) * 2.0;
        [0.25 * s, (y[0] + x[1]) / s, (z[0] + x[2]) / s, (y[2] - z[1]) / s]
    } else if m11 > m22 {
        let s = fm::sqrtf(1.0 + m11 - m00 - m22) * 2.0;
        [(y[0] + x[1]) / s, 0.25 * s, (z[1] + y[2]) / s, (z[0] - x[2]) / s]
    } else {
        let s = fm::sqrtf(1.0 + m22 - m00 - m11) * 2.0;
        [(z[0] + x[2]) / s, (z[1] + y[2]) / s, 0.25 * s, (x[1] - y[0]) / s]
    };
    normalize(q)
}

pub fn slerp(a: Q, b: Q, t: f32) -> Q {
    let mut d = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
    let b = if d < 0.0 {
        d = -d;
        [-b[0], -b[1], -b[2], -b[3]]
    } else {
        b
    };
    if d > 0.9995 {
        return normalize([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t, a[3] + (b[3] - a[3]) * t]);
    }
    let th = fm::acosf(d);
    let (sa, sb, s) = (fm::sinf((1.0 - t) * th), fm::sinf(t * th), fm::sinf(th));
    [(a[0] * sa + b[0] * sb) / s, (a[1] * sa + b[1] * sb) / s, (a[2] * sa + b[2] * sb) / s, (a[3] * sa + b[3] * sb) / s]
}

pub fn decompose(m: Xf) -> Option<(V3, Q, V3)> {
    let s = [len(m.x), len(m.y), len(m.z)];
    if s.iter().any(|k| *k < 1e-12) || m.det() <= 0.0 {
        return None;
    }
    let (x, y, z) = (engine_core_mesh::v::mul(m.x, 1.0 / s[0]), engine_core_mesh::v::mul(m.y, 1.0 / s[1]), engine_core_mesh::v::mul(m.z, 1.0 / s[2]));
    if fm::absf(dot(x, y)) > 1e-4 || fm::absf(dot(y, z)) > 1e-4 || fm::absf(dot(x, z)) > 1e-4 {
        return None;
    }
    Some((m.t, from_basis(x, y, z), s))
}

pub fn compose(t: V3, r: Q, s: V3) -> Xf {
    let m = to_xf(r);
    Xf { x: engine_core_mesh::v::mul(m.x, s[0]), y: engine_core_mesh::v::mul(m.y, s[1]), z: engine_core_mesh::v::mul(m.z, s[2]), t }
}
