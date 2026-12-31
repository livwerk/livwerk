use crate::blend_mesh::{ID4, M4, mul as mmul};
use engine_core_mesh::v::*;

pub type M3 = [[f32; 3]; 3];
pub const ID3: M3 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

pub fn m3(m: &M4) -> M3 {
    [[m[0][0], m[0][1], m[0][2]], [m[1][0], m[1][1], m[1][2]], [m[2][0], m[2][1], m[2][2]]]
}

pub fn m4(r: &M3) -> M4 {
    let mut m = ID4;
    for c in 0..3 {
        (m[c][0], m[c][1], m[c][2]) = (r[c][0], r[c][1], r[c][2]);
    }
    m
}

pub fn col(m: &M4, c: usize) -> V3 {
    [m[c][0], m[c][1], m[c][2]]
}

pub fn set_col(m: &mut M4, c: usize, v: V3) {
    (m[c][0], m[c][1], m[c][2]) = (v[0], v[1], v[2]);
}

pub fn mul3(a: &M3, b: &M3) -> M3 {
    let mut r = [[0f32; 3]; 3];
    for c in 0..3 {
        for row in 0..3 {
            r[c][row] = a[0][row] * b[c][0] + a[1][row] * b[c][1] + a[2][row] * b[c][2];
        }
    }
    r
}

pub fn mul3v(m: &M3, v: V3) -> V3 {
    [0, 1, 2].map(|r| m[0][r] * v[0] + m[1][r] * v[1] + m[2][r] * v[2])
}

pub fn transpose3(m: &M3) -> M3 {
    [[m[0][0], m[1][0], m[2][0]], [m[0][1], m[1][1], m[2][1]], [m[0][2], m[1][2], m[2][2]]]
}

pub fn det3(m: &M3) -> f32 {
    m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[1][0] * (m[0][1] * m[2][2] - m[0][2] * m[2][1]) + m[2][0] * (m[0][1] * m[1][2] - m[0][2] * m[1][1])
}

pub fn inv3(m: &M3) -> Option<M3> {
    let a = |c: usize, r: usize| m[c][r] as f64;
    let det = a(0, 0) * (a(1, 1) * a(2, 2) - a(1, 2) * a(2, 1)) - a(1, 0) * (a(0, 1) * a(2, 2) - a(0, 2) * a(2, 1)) + a(2, 0) * (a(0, 1) * a(1, 2) - a(0, 2) * a(1, 1));
    if det == 0.0 {
        return None;
    }
    let mut r = [[0f32; 3]; 3];
    for c in 0..3 {
        for row in 0..3 {
            let (c1, c2, r1, r2) = ((row + 1) % 3, (row + 2) % 3, (c + 1) % 3, (c + 2) % 3);
            r[c][row] = ((a(c1, r1) * a(c2, r2) - a(c1, r2) * a(c2, r1)) / det) as f32;
        }
    }
    Some(r)
}

pub fn mul_m3_m4(r: &M3, m: &M4) -> M4 {
    let mut out = m4(&mul3(r, &m3(m)));
    out[3] = m[3];
    out
}

pub fn normalize_v(v: &mut V3) -> f32 {
    let l = len(*v);
    if l > 1e-35 {
        *v = [v[0] / l, v[1] / l, v[2] / l];
        l
    } else {
        *v = [0.0; 3];
        0.0
    }
}

pub fn size(m: &M4) -> V3 {
    [len(col(m, 0)), len(col(m, 1)), len(col(m, 2))]
}

pub fn rescale(m: &mut M4, s: V3) {
    for c in 0..3 {
        for row in 0..3 {
            m[c][row] *= s[c];
        }
    }
}

pub fn normalize3(m: &mut M3) {
    for c in m.iter_mut() {
        normalize_v(c);
    }
}

pub fn normalize_m4(m: &mut M4) -> V3 {
    let mut s = [0f32; 3];
    for c in 0..3 {
        let mut v = col(m, c);
        s[c] = normalize_v(&mut v);
        set_col(m, c, v);
    }
    s
}

pub fn is_negative(m: &M4) -> bool {
    det3(&m3(m)) < 0.0
}

pub fn to_loc_rot_size(m: &M4) -> (V3, M3, V3) {
    let mut rot = m3(m);
    let mut s = [0f32; 3];
    for c in 0..3 {
        s[c] = normalize_v(&mut rot[c]);
    }
    if det3(&rot) < 0.0 {
        rot = rot.map(|c| c.map(|x| -x));
        s = s.map(|x| -x);
    }
    ([m[3][0], m[3][1], m[3][2]], rot, s)
}

pub fn loc_rot_size(loc: V3, rot: &M3, s: V3) -> M4 {
    let mut m = m4(rot);
    rescale(&mut m, s);
    m[3] = [loc[0], loc[1], loc[2], 1.0];
    m
}

pub fn ortho_stable(m: &mut M4, normalize: bool) {
    let (mut v1, mut v2, mut v3) = (col(m, 1), col(m, 0), col(m, 2));
    let l1 = dot(v1, v1);
    if l1 > 0.0 {
        v2 = madd(v2, v1, -dot(v2, v1) / l1);
        v3 = madd(v3, v1, -dot(v3, v1) / l1);
        if normalize {
            v1 = mul(v1, 1.0 / l1.sqrt());
        }
    }
    let (len2, len3) = (len(v2), len(v3));
    let unit = |v: V3, l: f32| if l > 0.0 { mul(v, 1.0 / l) } else { [0.0; 3] };
    let (mut n2, mut n3) = (unit(v2, len2), unit(v3, len3));
    let cos = dot(n2, n3);
    if cos.abs() > 1e-4 && cos.abs() < 1.0 - f32::EPSILON {
        let angle = cos.acos();
        let target = angle + (std::f32::consts::FRAC_PI_2 - angle) / 2.0;
        n2 = madd(n2, n3, -cos);
        n2 = mul(n2, target.sin() / len(n2));
        n2 = madd(n2, n3, target.cos());
        n3 = norm_or(cross(cross(n2, n3), n2), n3);
        if !normalize {
            let k = angle.sin().sqrt();
            (v2, v3) = (mul(n2, len2 * k), mul(n3, len3 * k));
        }
    }
    if normalize {
        (v2, v3) = (n2, n3);
    }
    set_col(m, 1, v1);
    set_col(m, 0, v2);
    set_col(m, 2, v3);
}

pub fn size_fix_shear(m: &M4) -> V3 {
    let s = size(m);
    let vol = s[0] * s[1] * s[2];
    if vol == 0.0 { s } else { s.map(|x| x * (det3(&m3(m)) / vol).abs().cbrt()) }
}

fn eig_sym(a: [[f64; 3]; 3]) -> ([[f64; 3]; 3], [f64; 3]) {
    let (mut a, mut v) = (a, [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
    for _ in 0..60 {
        let off = a[0][1].abs() + a[0][2].abs() + a[1][2].abs();
        if off < 1e-300 || off < 1e-17 * (a[0][0].abs() + a[1][1].abs() + a[2][2].abs()) {
            break;
        }
        for (p, q) in [(0, 1), (0, 2), (1, 2)] {
            if a[p][q].abs() < 1e-300 {
                continue;
            }
            let theta = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
            let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
            let c = 1.0 / (t * t + 1.0).sqrt();
            let s = t * c;
            for k in 0..3 {
                let (akp, akq) = (a[k][p], a[k][q]);
                (a[k][p], a[k][q]) = (c * akp - s * akq, s * akp + c * akq);
            }
            for k in 0..3 {
                let (apk, aqk) = (a[p][k], a[q][k]);
                (a[p][k], a[q][k]) = (c * apk - s * aqk, s * apk + c * aqk);
            }
            for row in v.iter_mut() {
                let (vp, vq) = (row[p], row[q]);
                (row[p], row[q]) = (c * vp - s * vq, s * vp + c * vq);
            }
        }
    }
    (v, [a[0][0], a[1][1], a[2][2]])
}

pub fn polar3(m: &M3) -> (M3, M3) {
    let a = |c: usize, r: usize| m[c][r] as f64;
    let mut mtm = [[0f64; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            mtm[i][j] = (0..3).map(|r| a(i, r) * a(j, r)).sum();
        }
    }
    let (v, lam) = eig_sym(mtm);
    let s = lam.map(|x| x.max(0.0).sqrt());
    let big = s.iter().cloned().fold(0.0, f64::max);
    let (mut p, mut w) = ([[0f32; 3]; 3], [[0f64; 3]; 3]);
    for i in 0..3 {
        for j in 0..3 {
            p[i][j] = (0..3).map(|k| v[j][k] * s[k] * v[i][k]).sum::<f64>() as f32;
        }
    }
    let mut ok = [true; 3];
    for k in 0..3 {
        if s[k] > 1e-12 * big.max(1e-300) && s[k] > 0.0 {
            for r in 0..3 {
                w[k][r] = (0..3).map(|c| a(c, r) * v[c][k]).sum::<f64>() / s[k];
            }
        } else {
            ok[k] = false;
        }
    }
    for k in 0..3 {
        if !ok[k] {
            let (i, j) = ((k + 1) % 3, (k + 2) % 3);
            if ok[i] && ok[j] {
                w[k] = [w[i][1] * w[j][2] - w[i][2] * w[j][1], w[i][2] * w[j][0] - w[i][0] * w[j][2], w[i][0] * w[j][1] - w[i][1] * w[j][0]];
            } else {
                w[k] = [(k == 0) as u8 as f64, (k == 1) as u8 as f64, (k == 2) as u8 as f64];
            }
        }
    }
    let mut u = [[0f32; 3]; 3];
    for c in 0..3 {
        for r in 0..3 {
            u[c][r] = (0..3).map(|k| w[k][r] * v[c][k]).sum::<f64>() as f32;
        }
    }
    (u, p)
}

pub fn interp(a: &M4, b: &M4, t: f32) -> M4 {
    let ((mut ua, mut pa), (mut ub, mut pb)) = (polar3(&m3(a)), polar3(&m3(b)));
    if det3(&ua) < 0.0 {
        (ua, pa) = (ua.map(|c| c.map(|x| -x)), pa.map(|c| c.map(|x| -x)));
    }
    if det3(&ub) < 0.0 {
        (ub, pb) = (ub.map(|c| c.map(|x| -x)), pb.map(|c| c.map(|x| -x)));
    }
    let q = crate::blend_rot::interp_quat(crate::blend_rot::mat3_to_quat(&ua), crate::blend_rot::mat3_to_quat(&ub), t);
    let u = crate::blend_rot::quat_to_mat3(q);
    let mut p = [[0f32; 3]; 3];
    for c in 0..3 {
        for r in 0..3 {
            p[c][r] = pa[c][r] + (pb[c][r] - pa[c][r]) * t;
        }
    }
    let mut out = m4(&mul3(&u, &p));
    for r in 0..3 {
        out[3][r] = a[3][r] + (b[3][r] - a[3][r]) * t;
    }
    out
}

pub fn mul_channels(a: &M4, b: &M4, split: bool) -> M4 {
    let ((la, ra, sa), (lb, rb, sb)) = (to_loc_rot_size(a), to_loc_rot_size(b));
    let loc = if split { add(la, lb) } else { crate::blend_mesh::apply(a, lb) };
    loc_rot_size(loc, &mul3(&ra, &rb), [sa[0] * sb[0], sa[1] * sb[1], sa[2] * sb[2]])
}

pub fn inv(m: &M4) -> M4 {
    crate::blend_mesh::invert(m).unwrap_or(ID4)
}

pub fn mul3x(a: &M4, b: &M4, c: &M4) -> M4 {
    mmul(&mmul(a, b), c)
}
