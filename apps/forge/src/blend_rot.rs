use crate::blend_m4::{M3, det3, m3, mul3, normalize3};
use crate::blend_mesh::M4;
use engine_core_mesh::v::*;
use std::f32::consts::PI;

fn order_info(order: i64) -> ([usize; 3], bool) {
    match order {
        2 => ([0, 2, 1], true),
        3 => ([1, 0, 2], true),
        4 => ([1, 2, 0], false),
        5 => ([2, 0, 1], false),
        6 => ([2, 1, 0], true),
        _ => ([0, 1, 2], false),
    }
}

pub fn eul_to_mat3(e: V3, order: i64) -> M3 {
    let ([i, j, k], parity) = order_info(order);
    let sg = if parity { -1.0 } else { 1.0 };
    let (ti, tj, th) = (sg * e[i] as f64, sg * e[j] as f64, sg * e[k] as f64);
    let (ci, cj, ch, si, sj, sh) = (ti.cos(), tj.cos(), th.cos(), ti.sin(), tj.sin(), th.sin());
    let (cc, cs, sc, ss) = (ci * ch, ci * sh, si * ch, si * sh);
    let mut m = [[0f32; 3]; 3];
    m[i][i] = (cj * ch) as f32;
    m[j][i] = (sj * sc - cs) as f32;
    m[k][i] = (sj * cc + ss) as f32;
    m[i][j] = (cj * sh) as f32;
    m[j][j] = (sj * ss + cc) as f32;
    m[k][j] = (sj * cs - sc) as f32;
    m[i][k] = (-sj) as f32;
    m[j][k] = (cj * si) as f32;
    m[k][k] = (cj * ci) as f32;
    m
}

fn eul2(m: &M3, order: i64) -> (V3, V3) {
    let ([i, j, k], parity) = order_info(order);
    let cy = m[i][i].hypot(m[i][j]);
    let (mut e1, mut e2) = ([0f32; 3], [0f32; 3]);
    if cy > 0.0000375 {
        e1[i] = m[j][k].atan2(m[k][k]);
        e1[j] = (-m[i][k]).atan2(cy);
        e1[k] = m[i][j].atan2(m[i][i]);
        e2[i] = (-m[j][k]).atan2(-m[k][k]);
        e2[j] = (-m[i][k]).atan2(-cy);
        e2[k] = (-m[i][j]).atan2(-m[i][i]);
    } else {
        e1[i] = (-m[k][j]).atan2(m[j][j]);
        e1[j] = (-m[i][k]).atan2(cy);
        e1[k] = 0.0;
        e2 = e1;
    }
    if parity {
        (e1, e2) = (e1.map(|x| -x), e2.map(|x| -x));
    }
    (e1, e2)
}

pub fn mat3n_to_eul(m: &M3, order: i64) -> V3 {
    let (e1, e2) = eul2(m, order);
    let d = |e: V3| e[0].abs() + e[1].abs() + e[2].abs();
    if d(e1) > d(e2) { e2 } else { e1 }
}

pub fn mat3_to_eul(m: &M3, order: i64) -> V3 {
    let mut n = *m;
    normalize3(&mut n);
    mat3n_to_eul(&n, order)
}

pub fn mat4_to_eul(m: &M4, order: i64) -> V3 {
    mat3_to_eul(&m3(m), order)
}

pub fn compatible_eul(eul: &mut V3, old: V3) {
    let pi2 = 2.0 * PI;
    let mut d = [0f32; 3];
    for i in 0..3 {
        d[i] = eul[i] - old[i];
        if d[i] > PI {
            eul[i] -= ((d[i] / pi2) + 0.5).floor() * pi2;
            d[i] = eul[i] - old[i];
        } else if d[i] < -PI {
            eul[i] += ((-d[i] / pi2) + 0.5).floor() * pi2;
            d[i] = eul[i] - old[i];
        }
    }
    for (i, j, k) in [(0, 1, 2), (1, 2, 0), (2, 0, 1)] {
        if d[i].abs() as f64 > std::f64::consts::PI && (d[j].abs() as f64) < std::f64::consts::FRAC_PI_2 && (d[k].abs() as f64) < std::f64::consts::FRAC_PI_2 {
            if d[i] > 0.0 { eul[i] -= pi2 } else { eul[i] += pi2 }
        }
    }
}

pub fn mat3n_to_compatible_eul(old: V3, order: i64, m: &M3) -> V3 {
    let (mut e1, mut e2) = eul2(m, order);
    compatible_eul(&mut e1, old);
    compatible_eul(&mut e2, old);
    let d = |e: V3| (e[0] - old[0]).abs() + (e[1] - old[1]).abs() + (e[2] - old[2]).abs();
    if d(e1) > d(e2) { e2 } else { e1 }
}

pub fn mat4_to_compatible_eul(old: V3, order: i64, m: &M4) -> V3 {
    let mut n = m3(m);
    normalize3(&mut n);
    mat3n_to_compatible_eul(old, order, &n)
}

pub fn rotate_eul(beul: &mut V3, order: i64, axis: usize, angle: f32) {
    let mut e = [0f32; 3];
    e[axis] = angle;
    let tot = mul3(&eul_to_mat3(*beul, order), &eul_to_mat3(e, order));
    *beul = mat3_to_eul(&tot, order);
}

pub fn mat3n_to_quat(m: &M3) -> [f32; 4] {
    let det = det3(m);
    let m: M3 = if !det.is_finite() { crate::blend_m4::ID3 } else if det < 0.0 { m.map(|c| c.map(|x| -x)) } else { *m };
    let mut q = [0f32; 4];
    if m[2][2] < 0.0 {
        if m[0][0] > m[1][1] {
            let trace = 1.0 + m[0][0] - m[1][1] - m[2][2];
            let mut s = 2.0 * trace.sqrt();
            if m[1][2] < m[2][1] {
                s = -s;
            }
            q[1] = 0.25 * s;
            s = 1.0 / s;
            (q[0], q[2], q[3]) = ((m[1][2] - m[2][1]) * s, (m[0][1] + m[1][0]) * s, (m[2][0] + m[0][2]) * s);
            if trace == 1.0 && q[0] == 0.0 && q[2] == 0.0 && q[3] == 0.0 {
                q[1] = 1.0;
            }
        } else {
            let trace = 1.0 - m[0][0] + m[1][1] - m[2][2];
            let mut s = 2.0 * trace.sqrt();
            if m[2][0] < m[0][2] {
                s = -s;
            }
            q[2] = 0.25 * s;
            s = 1.0 / s;
            (q[0], q[1], q[3]) = ((m[2][0] - m[0][2]) * s, (m[0][1] + m[1][0]) * s, (m[1][2] + m[2][1]) * s);
            if trace == 1.0 && q[0] == 0.0 && q[1] == 0.0 && q[3] == 0.0 {
                q[2] = 1.0;
            }
        }
    } else if m[0][0] < -m[1][1] {
        let trace = 1.0 - m[0][0] - m[1][1] + m[2][2];
        let mut s = 2.0 * trace.sqrt();
        if m[0][1] < m[1][0] {
            s = -s;
        }
        q[3] = 0.25 * s;
        s = 1.0 / s;
        (q[0], q[1], q[2]) = ((m[0][1] - m[1][0]) * s, (m[2][0] + m[0][2]) * s, (m[1][2] + m[2][1]) * s);
        if trace == 1.0 && q[0] == 0.0 && q[1] == 0.0 && q[2] == 0.0 {
            q[3] = 1.0;
        }
    } else {
        let trace = 1.0 + m[0][0] + m[1][1] + m[2][2];
        let mut s = 2.0 * trace.sqrt();
        q[0] = 0.25 * s;
        s = 1.0 / s;
        (q[1], q[2], q[3]) = ((m[1][2] - m[2][1]) * s, (m[2][0] - m[0][2]) * s, (m[0][1] - m[1][0]) * s);
        if trace == 1.0 && q[1] == 0.0 && q[2] == 0.0 && q[3] == 0.0 {
            q[0] = 1.0;
        }
    }
    let l2: f32 = q.iter().map(|x| x * x).sum();
    if (l2 - 1.0).abs() >= 0.0002 * 3.0 {
        q = normalize_quat(q);
    }
    q
}

pub fn mat3_to_quat(m: &M3) -> [f32; 4] {
    let mut n = *m;
    normalize3(&mut n);
    mat3n_to_quat(&n)
}

pub fn mat4_to_quat(m: &M4) -> [f32; 4] {
    mat3_to_quat(&m3(m))
}

pub fn normalize_quat(q: [f32; 4]) -> [f32; 4] {
    let l = q.iter().map(|x| x * x).sum::<f32>().sqrt();
    if l != 0.0 { q.map(|x| x * (1.0 / l)) } else { [0.0, 1.0, 0.0, 0.0] }
}

pub fn quat_to_mat3(q: [f32; 4]) -> M3 {
    let k = std::f64::consts::SQRT_2;
    let (q0, q1, q2, q3) = (k * q[0] as f64, k * q[1] as f64, k * q[2] as f64, k * q[3] as f64);
    let (qda, qdb, qdc, qaa, qab, qac, qbb, qbc, qcc) = (q0 * q1, q0 * q2, q0 * q3, q1 * q1, q1 * q2, q1 * q3, q2 * q2, q2 * q3, q3 * q3);
    [
        [(1.0 - qbb - qcc) as f32, (qdc + qab) as f32, (-qdb + qac) as f32],
        [(-qdc + qab) as f32, (1.0 - qaa - qcc) as f32, (qda + qbc) as f32],
        [(qdb + qac) as f32, (-qda + qbc) as f32, (1.0 - qaa - qbb) as f32],
    ]
}

pub fn interp_quat(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    let mut cosom: f32 = a.iter().zip(&b).map(|(x, y)| x * y).sum();
    let a = if cosom < 0.0 {
        cosom = -cosom;
        a.map(|x| -x)
    } else {
        a
    };
    let (w0, w1) = if cosom.abs() < 1.0 - 1e-4 {
        let omega = cosom.acos();
        let sinom = omega.sin();
        (((1.0 - t) * omega).sin() / sinom, (t * omega).sin() / sinom)
    } else {
        (1.0 - t, t)
    };
    [w0 * a[0] + w1 * b[0], w0 * a[1] + w1 * b[1], w0 * a[2] + w1 * b[2], w0 * a[3] + w1 * b[3]]
}

pub fn mul_quat(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    let t0 = a[0] * b[0] - a[1] * b[1] - a[2] * b[2] - a[3] * b[3];
    let t1 = a[0] * b[1] + a[1] * b[0] + a[2] * b[3] - a[3] * b[2];
    let t2 = a[0] * b[2] + a[2] * b[0] + a[3] * b[1] - a[1] * b[3];
    [t0, t1, t2, a[0] * b[3] + a[3] * b[0] + a[1] * b[2] - a[2] * b[1]]
}

pub fn axis_angle_to_mat3(axis: V3, angle: f32) -> M3 {
    let (s, c) = (angle.sin(), angle.cos());
    let ico = 1.0 - c;
    let nsi = [axis[0] * s, axis[1] * s, axis[2] * s];
    let (n00, n01, n11, n02, n12, n22) = ((axis[0] * axis[0]) * ico, (axis[0] * axis[1]) * ico, (axis[1] * axis[1]) * ico, (axis[0] * axis[2]) * ico, (axis[1] * axis[2]) * ico, (axis[2] * axis[2]) * ico);
    [[n00 + c, n01 + nsi[2], n02 - nsi[1]], [n01 - nsi[2], n11 + c, n12 + nsi[0]], [n02 + nsi[1], n12 - nsi[0], n22 + c]]
}

pub fn mat3n_to_axis_angle(m: &M3) -> (V3, f32) {
    let q = mat3n_to_quat(m);
    let ha = q[0].acos();
    let mut si = ha.sin();
    if si.abs() < 0.0005 {
        si = 1.0;
    }
    let mut axis = [q[1] / si, q[2] / si, q[3] / si];
    if axis == [0.0; 3] {
        axis[1] = 1.0;
    }
    (axis, 2.0 * ha)
}

fn safe_acos(x: f32) -> f32 {
    if x <= -1.0 { PI } else if x >= 1.0 { 0.0 } else { x.acos() }
}

fn safe_asin(x: f32) -> f32 {
    if x <= -1.0 { -PI / 2.0 } else if x >= 1.0 { PI / 2.0 } else { x.asin() }
}

pub fn rot_channels(m: &M4, auto_order: i64, mode: i64, angles: bool) -> [f32; 4] {
    let mut out = [0f32; 4];
    let put = |out: &mut [f32; 4], e: V3| (out[1], out[2], out[3]) = (e[0], e[1], e[2]);
    match mode {
        0 => put(&mut out, mat4_to_eul(m, auto_order)),
        1..=6 => put(&mut out, mat4_to_eul(m, mode)),
        7 => {
            let q = mat4_to_quat(m);
            out = if angles { [2.0 * safe_acos(q[0]), 2.0 * safe_asin(q[1]), 2.0 * safe_asin(q[2]), 2.0 * safe_asin(q[3])] } else { q };
        }
        8..=10 => {
            let axis = (mode - 8) as usize;
            let raw = mat4_to_quat(m);
            let q = if raw[0] < 0.0 { raw.map(|x| -x) } else { raw };
            let t = q[axis + 1].atan2(q[0]);
            let mut twist_inv = [t.cos(), 0.0, 0.0, 0.0];
            twist_inv[axis + 1] = -t.sin();
            let swing = mul_quat(q, twist_inv);
            out = [2.0 * safe_acos(swing[0]), 2.0 * safe_asin(swing[1]), 2.0 * safe_asin(swing[2]), 2.0 * safe_asin(swing[3])];
            out[axis + 1] = 2.0 * t;
        }
        _ => {}
    }
    out
}
