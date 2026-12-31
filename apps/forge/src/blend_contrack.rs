use crate::blend_m4::{col, det3, inv3, m3, mul3, mul3v, mul_m3_m4, normalize3, normalize_m4, normalize_v, ortho_stable, rescale, set_col, size, M3, ID3};
use crate::blend_mesh::M4;
use crate::blend_rot::axis_angle_to_mat3;
use engine_core_mesh::v::*;
use std::f32::consts::PI;

const DIRS: [V3; 6] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [-1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, -1.0]];

fn loc(m: &M4) -> V3 {
    [m[3][0], m[3][1], m[3][2]]
}

fn project(p: V3, onto: V3) -> V3 {
    let d = dot(onto, onto);
    if d == 0.0 { [0.0; 3] } else { mul(onto, dot(p, onto) / d) }
}

pub fn track_to(m: &mut M4, tar: &M4, axis: i64, up: i64, z_up: bool) {
    let s = size(m);
    for c in 0..3 {
        for r in 0..3 {
            m[c][r] = if c == r { s[c] } else { 0.0 };
        }
    }
    let vec = sub(loc(m), loc(tar));
    let mut n = vec;
    if normalize_v(&mut n) == 0.0 {
        n = [0.0, 0.0, 1.0];
    }
    let mut axis = axis as usize;
    if axis > 2 {
        axis -= 3;
    } else {
        n = mul(n, -1.0);
    }
    let u = if z_up { col(tar, 2) } else { [0.0, 0.0, 1.0] };
    let mut proj = sub(u, project(u, n));
    if normalize_v(&mut proj) == 0.0 {
        proj = [0.0, 1.0, 0.0];
    }
    let mut right = cross(proj, n);
    normalize_v(&mut right);
    let up = up as usize;
    let mut tot: M3 = ID3;
    if axis != up {
        let neg = match axis as i64 - up as i64 {
            1 | -2 => 1.0,
            -1 | 2 => -1.0,
            _ => 0.0,
        };
        tot[3 - axis - up] = mul(right, neg);
        tot[up] = proj;
        tot[axis] = n;
    }
    *m = mul_m3_m4(&tot, m);
}

pub fn damp(m: &mut M4, tarvec: V3, track: i64) {
    let mut t = tarvec;
    if normalize_v(&mut t) == 0.0 {
        return;
    }
    let track = track.clamp(0, 5) as usize;
    let r3 = m3(m);
    let mut obvec = mul3v(&r3, DIRS[track]);
    if normalize_v(&mut obvec) == 0.0 {
        obvec = DIRS[track];
    }
    let obloc = loc(m);
    let (a, b) = (obvec.map(|x| x as f64), t.map(|x| x as f64));
    let mut raxis = [(a[1] * b[2] - a[2] * b[1]) as f32, (a[2] * b[0] - a[0] * b[2]) as f32, (a[0] * b[1] - a[1] * b[0]) as f32];
    let mut rangle = dot(obvec, t).clamp(-1.0, 1.0).acos();
    let norm = normalize_v(&mut raxis);
    if norm < f32::EPSILON {
        if rangle.abs() < PI - 0.01 {
            return;
        }
        rangle = PI;
        let tmp = mul3v(&r3, DIRS[(track + 1) % 6]);
        raxis = cross(obvec, tmp);
        if normalize_v(&mut raxis) == 0.0 {
            return;
        }
    } else if norm < 0.1 {
        rangle = if rangle > PI / 2.0 { PI - norm.asin() } else { norm.asin() };
    }
    let rmat = axis_angle_to_mat3(raxis, rangle);
    *m = mul_m3_m4(&rmat, m);
    m[3] = [obloc[0], obloc[1], obloc[2], 1.0];
}

pub fn lock_track(m: &mut M4, tar: &M4, track: i64, lock: i64) {
    let vec = sub(loc(tar), loc(m));
    let mut tot: M3 = ID3;
    let (l, t) = (lock, track);
    if (0..3).contains(&l) && (0..6).contains(&t) && t % 3 != l {
        let (l, ta, neg) = (l as usize, (t % 3) as usize, t >= 3);
        let mut v = sub(vec, project(vec, col(m, l)));
        normalize_v(&mut v);
        tot[ta] = if neg { mul(v, -1.0) } else { v };
        let mut lv = col(m, l);
        normalize_v(&mut lv);
        tot[l] = lv;
        let k = 3 - l - ta;
        tot[k] = cross(tot[(k + 1) % 3], tot[(k + 2) % 3]);
    }
    let mut tmp = m3(m);
    normalize3(&mut tmp);
    let mut tot = inv3(&tmp).map_or([[0.0; 3]; 3], |i| mul3(&tot, &i));
    if det3(&tot) == 0.0 {
        tot = ID3;
    }
    *m = mul_m3_m4(&tot, m);
}

pub struct Stretch {
    pub flag: i64,
    pub volmode: i64,
    pub plane: i64,
    pub orglength: f32,
    pub bulge: f32,
    pub bmin: f32,
    pub bmax: f32,
    pub bsmooth: f32,
}

pub fn stretch_to(m: &mut M4, tar: &M4, d: &Stretch) {
    if d.plane == 1 {
        ortho_stable(m, false);
    }
    let mut sz = normalize_m4(m);
    let (xx, zz) = (col(m, 0), col(m, 2));
    let mut vec = sub(loc(tar), loc(m));
    let mut dist = normalize_v(&mut vec);
    dist = if sz[1] != 0.0 { dist / sz[1] } else { 0.0 };
    let org = if d.orglength == 0.0 { dist } else { d.orglength };
    let mut scale = [1.0f32; 3];
    scale[1] = dist / org;
    let mut bulge = (org / dist).powf(d.bulge);
    if bulge > 1.0 && d.flag & 2 != 0 {
        let bmax = d.bmax.max(1.0);
        let (hard, range) = (bulge.min(bmax), bmax - 1.0);
        let fac = if range > 0.0 { 1.0 / range } else { 0.0 };
        let soft = 1.0 + range * ((bulge - 1.0) * fac).atan() / (PI / 2.0);
        bulge = soft * d.bsmooth + hard * (1.0 - d.bsmooth);
    }
    if bulge < 1.0 && d.flag & 1 != 0 {
        let bmin = d.bmin.clamp(0.0, 1.0);
        let (hard, range) = (bulge.max(bmin), 1.0 - bmin);
        let fac = if range > 0.0 { 1.0 / range } else { 0.0 };
        let soft = 1.0 - range * ((1.0 - bulge) * fac).atan() / (PI / 2.0);
        bulge = soft * d.bsmooth + hard * (1.0 - d.bsmooth);
    }
    match d.volmode {
        0 => (scale[0], scale[2]) = (bulge.sqrt(), bulge.sqrt()),
        1 => scale[0] = bulge,
        2 => scale[2] = bulge,
        3 => {}
        _ => return,
    }
    sz = [sz[0] * scale[0], sz[1] * scale[1], sz[2] * scale[2]];
    match d.plane {
        1 => damp(m, vec, 1),
        0 => {
            set_col(m, 1, vec);
            let mut orth = cross(xx, vec);
            normalize_v(&mut orth);
            set_col(m, 2, orth);
            let mut x = cross(vec, orth);
            normalize_v(&mut x);
            set_col(m, 0, x);
        }
        2 => {
            set_col(m, 1, vec);
            let mut orth = cross(zz, vec);
            normalize_v(&mut orth);
            set_col(m, 0, mul(orth, -1.0));
            let mut z = cross(vec, orth);
            normalize_v(&mut z);
            set_col(m, 2, z);
        }
        _ => {}
    }
    rescale(m, sz);
}
