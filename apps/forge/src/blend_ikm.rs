pub type V = [f64; 3];
pub type M = [[f64; 3]; 3];
pub const ID: M = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
pub const EPS: f64 = 1e-20;
use std::f64::consts::PI;

pub fn mm(a: &M, b: &M) -> M {
    let mut r = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            r[i][j] = a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j];
        }
    }
    r
}

pub fn mv(m: &M, v: V) -> V {
    [0, 1, 2].map(|i| m[i][0] * v[0] + m[i][1] * v[1] + m[i][2] * v[2])
}

pub fn tr(m: &M) -> M {
    [[m[0][0], m[1][0], m[2][0]], [m[0][1], m[1][1], m[2][1]], [m[0][2], m[1][2], m[2][2]]]
}

pub fn col(m: &M, c: usize) -> V {
    [m[0][c], m[1][c], m[2][c]]
}

pub fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn scale(a: V, s: f64) -> V {
    [a[0] * s, a[1] * s, a[2] * s]
}

pub fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub fn norm(a: V) -> f64 {
    dot(a, a).sqrt()
}

pub fn unit(a: V) -> V {
    let l = norm(a);
    if l.abs() < EPS { [0.0; 3] } else { scale(a, 1.0 / l) }
}

pub fn inverse(m: &M) -> M {
    let det = m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0]) + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
    let mut r = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            let (a, b, c, d) = ((j + 1) % 3, (j + 2) % 3, (i + 1) % 3, (i + 2) % 3);
            r[i][j] = (m[a][c] * m[b][d] - m[a][d] * m[b][c]) / det;
        }
    }
    r
}

pub fn rot_sc(s: f64, c: f64, axis: usize) -> M {
    match axis {
        0 => [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]],
        1 => [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]],
        _ => [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]],
    }
}

pub fn rot(angle: f64, axis: usize) -> M {
    rot_sc(angle.sin(), angle.cos(), axis)
}

pub fn euler_angle(r: &M, axis: usize) -> f64 {
    let t = (r[0][0] * r[0][0] + r[0][1] * r[0][1]).sqrt();
    if t > 16.0 * EPS {
        return match axis {
            0 => -r[1][2].atan2(r[2][2]),
            1 => (-r[0][2]).atan2(t),
            _ => -r[0][1].atan2(r[0][0]),
        };
    }
    match axis {
        0 => -(-r[2][1]).atan2(r[1][1]),
        1 => (-r[0][2]).atan2(t),
        _ => 0.0,
    }
}

pub fn twist_of(r: &M) -> f64 {
    2.0 * (r[0][2] - r[2][0]).atan2(r[0][0] + r[1][1] + r[2][2] + 1.0)
}

pub fn remove_twist(r: &M) -> M {
    mm(r, &tr(&rot(twist_of(r), 1)))
}

pub fn sph_params(r: &M) -> V {
    let tau = twist_of(r);
    let num = 2.0 * (1.0 + r[1][1]);
    if num.abs() < EPS {
        return [0.0, tau, 1.0];
    }
    let k = 1.0 / num.sqrt();
    [-r[2][1] * k, tau, r[0][1] * k]
}

pub fn swing_matrix(ax: f64, az: f64) -> M {
    let s2 = ax * ax + az * az;
    let (w, x, y, z) = (-(if s2 >= 1.0 { 0.0 } else { 1.0 - s2 }).sqrt(), ax, 0.0, az);
    let (tx, ty, tz) = (2.0 * x, 2.0 * y, 2.0 * z);
    let (twx, twy, twz, txx, txy, txz, tyy, tyz, tzz) = (tx * w, ty * w, tz * w, tx * x, ty * x, tz * x, ty * y, tz * y, tz * z);
    [[1.0 - (tyy + tzz), txy - twz, txz + twy], [txy + twz, 1.0 - (txx + tzz), tyz - twx], [txz - twy, tyz + twx, 1.0 - (txx + tyy)]]
}

fn safe_acos(f: f64) -> f64 {
    if f <= -1.0 { PI } else if f >= 1.0 { 0.0 } else { f.acos() }
}

pub fn angle_between(a: V, b: V) -> f64 {
    safe_acos(dot(a, b))
}

pub fn axis_angle_of(r: &M) -> V {
    let d = [r[2][1] - r[1][2], r[0][2] - r[2][0], r[1][0] - r[0][1]];
    let c = safe_acos((r[0][0] + r[1][1] + r[2][2] - 1.0) / 2.0);
    let l = norm(d);
    if l.abs() < EPS { d } else { scale(d, c / l) }
}

pub fn ellipse_clamp(ax: &mut f64, az: &mut f64, amin: &[f64; 2], amax: &[f64; 2]) -> bool {
    let (mut x, xlim) = if *ax < 0.0 { (-*ax, -amin[0]) } else { (*ax, amax[0]) };
    let (mut z, zlim) = if *az < 0.0 { (-*az, -amin[1]) } else { (*az, amax[1]) };
    if xlim.abs() < EPS || zlim.abs() < EPS {
        if x <= xlim && z <= zlim {
            return false;
        }
        x = x.min(xlim);
        z = z.min(zlim);
    } else {
        let (invx, invz) = (1.0 / (xlim * xlim), 1.0 / (zlim * zlim));
        if x * x * invx + z * z * invz <= 1.0 {
            return false;
        }
        if x.abs() < EPS {
            x = 0.0;
            z = zlim;
        } else {
            let rico = z / x;
            x = (1.0 / (invx + invz * rico * rico)).sqrt();
            z = rico * x;
        }
    }
    *ax = if *ax < 0.0 { -x } else { x };
    *az = if *az < 0.0 { -z } else { z };
    true
}

pub fn rodrigues(dq: V) -> Option<M> {
    let theta = norm(dq);
    if theta.abs() < EPS {
        return None;
    }
    let w = scale(dq, 1.0 / theta);
    let (s, c) = (theta.sin(), theta.cos());
    let ci = 1.0 - c;
    Some([
        [c + w[0] * w[0] * ci, -w[2] * s + w[0] * w[1] * ci, w[1] * s + w[0] * w[2] * ci],
        [w[2] * s + w[0] * w[1] * ci, c + w[1] * w[1] * ci, -w[0] * s + w[1] * w[2] * ci],
        [-w[1] * s + w[0] * w[2] * ci, w[0] * s + w[1] * w[2] * ci, c + w[2] * w[2] * ci],
    ])
}
