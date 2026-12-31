use crate::blend::View;
use crate::blend_m4::{ID3, M3, col, interp, inv, inv3, m3, m4, mul3, mul3x, normalize_m4, normalize_v, size};
use crate::blend_mesh::{self as bm, ID4, M4};
use crate::blend_rig::{BBone, BONE_CONNECTED};
use crate::blend_rot::{axis_angle_to_mat3, mat3_to_quat};
use engine_api::ApiError;
use engine_core_mesh::v::*;

const MAX_SUBDIV: usize = 32;
const AUTO: i64 = 0;
const RELATIVE: i64 = 2;
const TANGENT: i64 = 3;
const ADD_PARENT_END_ROLL: i64 = 1;
const SCALE_EASING: i64 = 2;

pub type Shape = [f32; 14];
pub const SHAPE0: Shape = [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0];

#[derive(Clone)]
pub struct Bend {
    pub prev_type: i64,
    pub next_type: i64,
    pub prev: i32,
    pub next: i32,
    prev_ptr: u64,
    next_ptr: u64,
    pub flag: i64,
    pub prev_flag: i64,
    pub next_flag: i64,
    pub rest: Shape,
}

pub fn read_shape(v: &View) -> Result<Shape, ApiError> {
    let f = |names: &[&'static str]| -> Result<f32, ApiError> { v.pick(names).map_or(Ok(0.0), |n| v.f32(n)) };
    let mut s = SHAPE0;
    (s[0], s[1], s[2], s[3]) = (f(&["ease1"])?, f(&["ease2"])?, f(&["roll1"])?, f(&["roll2"])?);
    (s[4], s[5]) = (f(&["curve_in_x", "curveInX"])?, f(&["curve_in_z", "curve_in_y", "curveInY"])?);
    (s[6], s[7]) = (f(&["curve_out_x", "curveOutX"])?, f(&["curve_out_z", "curve_out_y", "curveOutY"])?);
    for (at, name, old) in [(8, "scale_in", ["scale_in_x", "scale_in_y"]), (11, "scale_out", ["scale_out_x", "scale_out_y"])] {
        if v.has(name) {
            s[at..at + 3].copy_from_slice(&v.f32n(name, 3)?[..3]);
        } else if v.has(old[0]) && v.has(old[1]) {
            (s[at], s[at + 2]) = (v.f32(old[0])?, v.f32(old[1])?);
        }
    }
    Ok(s)
}

pub fn read_bone(v: &View) -> Result<Bend, ApiError> {
    let int = |n: &str| if v.has(n) { v.int(n) } else { Ok(0) };
    let ptr = |n: &str| if v.has(n) { v.ptr(n) } else { Ok(0) };
    Ok(Bend { prev_type: int("bbone_prev_type")?, next_type: int("bbone_next_type")?, prev: -1, next: -1, prev_ptr: ptr("bbone_prev")?, next_ptr: ptr("bbone_next")?, flag: int("bbone_flag")?, prev_flag: int("bbone_prev_flag")?, next_flag: int("bbone_next_flag")?, rest: read_shape(v)? })
}

pub fn link(bones: &mut [BBone]) {
    let at: std::collections::HashMap<u64, i32> = bones.iter().enumerate().filter(|(_, x)| x.addr != 0).map(|(i, x)| (x.addr, i as i32)).collect();
    for x in bones.iter_mut() {
        x.bend.prev = at.get(&x.bend.prev_ptr).copied().unwrap_or(-1);
        x.bend.next = at.get(&x.bend.next_ptr).copied().unwrap_or(-1);
    }
}

pub fn handles(bones: &[BBone], i: usize) -> (Option<usize>, Option<usize>) {
    let x = &bones[i];
    let pick = |k: i32| (k >= 0).then_some(k as usize);
    let prev = if x.bend.prev_type == AUTO { x.connected().then_some(x.parent as usize) } else { pick(x.bend.prev) };
    let next = if x.bend.next_type == AUTO { bones.iter().rposition(|c| c.parent == i as i32 && c.flag & BONE_CONNECTED != 0) } else { pick(x.bend.next) };
    (prev, next)
}

pub struct Handle {
    pub pose: M4,
    pub head: V3,
    pub length: f32,
    pub segments: i64,
    pub local_scale: V3,
    pub roll2: f32,
}

fn vec_roll_to_mat3(vec: V3, roll: f32) -> M3 {
    let mut nor = vec;
    normalize_v(&mut nor);
    let (x, y, z) = (nor[0], nor[1], nor[2]);
    let mut theta = 1.0 + y;
    let theta_alt = x * x + z * z;
    let mut b = ID3;
    if theta > 6.1e-3 || theta_alt > 2.5e-4 * 2.5e-4 {
        (b[0][1], b[1][0], b[1][1], b[1][2], b[2][1]) = (-x, x, y, z, -z);
        if theta <= 6.1e-3 {
            theta = theta_alt * 0.5 + theta_alt * theta_alt * 0.125;
        }
        (b[0][0], b[2][2], b[2][0]) = (1.0 - x * x / theta, 1.0 - z * z / theta, -x * z / theta);
        b[0][2] = b[2][0];
    } else {
        (b[0][0], b[1][1]) = (-1.0, -1.0);
    }
    mul3(&axis_angle_to_mat3(nor, roll), &b)
}

fn vec_to_roll(mat: &M3, vec: V3) -> f32 {
    let Some(vi) = inv3(&vec_roll_to_mat3(vec, 0.0)) else { return 0.0 };
    let mut q = mat3_to_quat(&mul3(&vi, mat));
    if q[0] < 0.0 {
        q = q.map(|c| -c);
    }
    2.0 * q[2].atan2(q[0])
}

fn circle_factor(l: V3, r: V3) -> f32 {
    let d = dot(l, r);
    if d > 1.0 - 1e-5 {
        return (1.0 / 3.0) * 0.75;
    }
    if d < -1.0 + 1e-5 {
        return 0.5;
    }
    let half = d.acos() / 2.0;
    ((1.0 - half.cos()) / (half.sin() * 2.0)) / half.sin()
}

fn equalize(ctl: &[V3; 4], segments: usize, scales: &[f32]) -> Vec<f32> {
    const N: usize = MAX_SUBDIV;
    let mut coords = [[0f32; 3]; N + 1];
    for k in 0..3 {
        let (q0, q1, q2, q3) = (ctl[0][k], ctl[1][k], ctl[2][k], ctl[3][k]);
        let mut f = N as f32;
        let rt1 = 3.0 * (q1 - q0) / f;
        f *= f;
        let rt2 = 3.0 * (q0 - 2.0 * q1 + q2) / f;
        f *= N as f32;
        let rt3 = (q3 - q0 + 3.0 * (q1 - q2)) / f;
        let (mut a, mut b, mut c, d) = (q0, rt1 + rt2 + rt3, 2.0 * rt2 + 6.0 * rt3, 6.0 * rt3);
        for p in coords.iter_mut() {
            p[k] = a;
            a += b;
            b += c;
            c += d;
        }
    }
    let mut pdist = [0f32; N + 1];
    for i in 0..N {
        pdist[i + 1] = pdist[i] + dist(coords[i], coords[i + 1]);
    }
    let mut sum = 0f32;
    for s in &scales[..segments] {
        sum += *s;
    }
    let step = pdist[N] / sum;
    let mut out = vec![0f32; segments + 1];
    let (mut d, mut nr) = (0f32, 1usize);
    for i in 1..=segments {
        d += scales[i - 1] * step;
        while nr < N && d >= pdist[nr] {
            nr += 1;
        }
        let fac = (pdist[nr] - d) / (pdist[nr] - pdist[nr - 1]);
        out[i] = (nr as f32 - fac) / N as f32;
    }
    out[segments] = 1.0;
    out
}

fn bezier(c: &[V3; 4], t: f32) -> (V3, V3) {
    let ip = |a: V3, b: V3| [0, 1, 2].map(|k| (1.0 - t) * a[k] + t * b[k]);
    let l1 = [ip(c[0], c[1]), ip(c[1], c[2]), ip(c[2], c[3])];
    let l2 = [ip(l1[0], l1[1]), ip(l1[1], l1[2])];
    let tan = sub(l2[1], l2[0]);
    (madd(l2[0], tan, t), tan)
}

fn ease_axis(d1: V3, d2: V3) -> V3 {
    let len2 = dot(d2, d2);
    if len2 == 0.0 {
        return d1;
    }
    let ratio = dot(d1, d1) / len2;
    if ratio < 0.1 * 0.1 { madd(d1, d2, 0.1 - ratio.sqrt()) } else { d1 }
}

pub fn pose_mats(x: &BBone, pose: &M4, now: &Shape, prev: Option<&Handle>, next: Option<&Handle>) -> Vec<M4> {
    let b = &x.bend;
    let segments = (x.segments.max(2) as usize).min(MAX_SUBDIV);
    let sc = size(pose);
    let do_scale = (sc[0] - sc[1]).abs() > 1e-6 || (sc[1] - sc[2]).abs() > 1e-6;
    let imat = if do_scale {
        let mut p = *pose;
        normalize_m4(&mut p);
        inv(&p)
    } else {
        inv(pose)
    };
    let head = col(pose, 3);
    let tail = madd(head, col(pose, 1), x.length);
    let (mut prev_scale, mut next_scale) = ([1f32; 3], [1f32; 3]);
    let (mut prev_h, mut next_h, mut prev_mat, mut next_mat) = ([0f32; 3], [0f32; 3], ID4, ID4);
    let (mut prev_bbone, mut next_bbone) = (false, false);
    if let Some(p) = prev {
        let ph = col(&p.pose, 3);
        let h1 = match b.prev_type {
            RELATIVE => sub(head, sub(ph, p.head)),
            TANGENT => sub(head, sub(madd(ph, col(&p.pose, 1), p.length), ph)),
            _ => {
                prev_bbone = p.segments > 1;
                ph
            }
        };
        prev_h = bm::apply(&imat, h1);
        if !prev_bbone {
            prev_mat = bm::mul(&imat, &p.pose);
            prev_scale = p.local_scale;
        }
    }
    if let Some(n) = next {
        let nh = col(&n.pose, 3);
        let nt = madd(nh, col(&n.pose, 1), n.length);
        let h2 = match b.next_type {
            RELATIVE => add(tail, sub(nh, n.head)),
            TANGENT => add(tail, sub(nt, nh)),
            _ => {
                next_bbone = n.segments > 1;
                nt
            }
        };
        next_h = bm::apply(&imat, h2);
        next_mat = bm::mul(&imat, &n.pose);
        next_scale = n.local_scale;
    }
    let r = &b.rest;
    let (mut ease1, mut ease2, mut roll1, roll2) = (r[0] + now[0], r[1] + now[1], r[2] + now[2], r[3] + now[3]);
    if let (true, Some(p)) = (b.flag & ADD_PARENT_END_ROLL != 0, prev) {
        roll1 += p.roll2;
    }
    let mut scale_in = [r[8] * now[8], r[9] * now[9], r[10] * now[10]];
    let mut scale_out = [r[11] * now[11], r[12] * now[12], r[13] * now[13]];
    let (mut cin, mut cout) = ([r[4] + now[4], r[5] + now[5]], [r[6] + now[6], r[7] + now[7]]);
    if b.flag & SCALE_EASING != 0 {
        (ease1, cin) = (ease1 * scale_in[1], cin.map(|c| c * scale_in[1]));
        (ease2, cout) = (ease2 * scale_out[1], cout.map(|c| c * scale_out[1]));
    }
    for k in 0..3 {
        if b.prev_flag & (1 << k) != 0 {
            scale_in[k] *= prev_scale[k];
        }
        if b.next_flag & (1 << k) != 0 {
            scale_out[k] *= next_scale[k];
        }
    }
    if b.prev_flag & 8 != 0 {
        (ease1, cin) = (ease1 * prev_scale[1], cin.map(|c| c * prev_scale[1]));
    }
    if b.next_flag & 8 != 0 {
        (ease2, cout) = (ease2 * next_scale[1], cout.map(|c| c * next_scale[1]));
    }
    let epsilon = 1e-5 * x.length;
    let length = if do_scale { x.length * sc[1] } else { x.length };
    let (mut h1, mut h2, mut r1, mut r2) = ([0.0, 1.0, 0.0], [0.0, 1.0, 0.0], 0f32, 0f32);
    if prev.is_some() {
        h1 = prev_h;
        if prev_bbone {
            h1[1] -= length;
        }
        if normalize_v(&mut h1) < epsilon {
            h1 = [0.0, -1.0, 0.0];
        }
        h1 = h1.map(|c| -c);
        if !prev_bbone {
            r1 = vec_to_roll(&m3(&prev_mat), h1);
        }
    }
    if next.is_some() {
        h2 = next_h;
        if !next_bbone {
            h2[1] -= length;
        }
        if normalize_v(&mut h2) < epsilon {
            h2 = [0.0, 1.0, 0.0];
        }
        r2 = vec_to_roll(&m3(&next_mat), h2);
    }
    let circle = length * (circle_factor(h1, h2) / 0.75);
    (h1, h2) = (mul(h1, ease1 * circle), mul(h2, -(ease2 * circle)));
    (r1, r2) = (r1 + roll1, r2 + roll2);
    let (xs, zs) = if do_scale { (sc[0], sc[2]) } else { (1.0, 1.0) };
    (h1[0], h1[2], h2[0], h2[2]) = (h1[0] + cin[0] * xs, h1[2] + cin[1] * zs, h2[0] + cout[0] * xs, h2[2] + cout[1] * zs);
    let end = [0.0, length, 0.0];
    let ctl: [V3; 4] = [[0.0; 3], h1, add(end, h2), end];
    (scale_in[1], scale_out[1]) = (scale_in[1].max(0.0001), scale_out[1].max(0.0001));
    let (li, lo) = (scale_in[1].ln(), scale_out[1].ln());
    let scales: Vec<f32> = (0..segments).map(|i| i as f32 / (segments - 1) as f32).map(|fac| (fac * lo + (1.0 - fac) * li).exp()).collect();
    let pts = equalize(&ctl, segments, &scales);
    let d1 = [sub(ctl[1], ctl[0]), sub(ctl[2], ctl[1]), sub(ctl[3], ctl[2])];
    let d2 = [sub(d1[1], d1[0]), sub(d1[2], d1[1])];
    let smat = do_scale.then(|| {
        let mut s = ID4;
        (s[0][0], s[1][1], s[2][2]) = (sc[0], sc[1], sc[2]);
        (inv(&s), s)
    });
    let make = |pos: V3, axis: V3, roll: f32, sx: f32, sz: f32| -> M4 {
        let mut m = m4(&vec_roll_to_mat3(axis, roll));
        m[3] = [pos[0], pos[1], pos[2], 1.0];
        if let Some((si, s)) = &smat {
            m = mul3x(si, &m, s);
        }
        for row in 0..3 {
            m[0][row] *= sx;
            m[2][row] *= sz;
        }
        m
    };
    let mut out = Vec::with_capacity(segments + 1);
    out.push(make(ctl[0], ease_axis(d1[0], d2[0]), r1, scale_in[0], scale_in[2]));
    for a in 1..segments {
        let (cur, axis) = bezier(&ctl, pts[a]);
        let fac = a as f32 / segments as f32;
        let mix = |o: f32, i: f32| fac * o + (1.0 - fac) * i;
        out.push(make(cur, axis, mix(r2, r1), mix(scale_out[0], scale_in[0]), mix(scale_out[2], scale_in[2])));
    }
    out.push(make(ctl[3], ease_axis(d1[2], mul(d2[1], -1.0)), r2, scale_out[0], scale_out[2]));
    out
}

pub fn target(pose: &M4, mats: &[M4], headtail: f32, full: bool) -> M4 {
    let segments = mats.len() - 1;
    let pre = headtail.clamp(0.0, 1.0) * segments as f32;
    let index = (pre.floor() as i64).clamp(0, segments as i64 - 1) as usize;
    let blend = (pre - index as f32).clamp(0.0, 1.0);
    if full {
        return bm::mul(pose, &interp(&mats[index], &mats[index + 1], blend));
    }
    let (a, b) = (col(&mats[index], 3), col(&mats[index + 1], 3));
    let p = bm::apply(pose, [0, 1, 2].map(|k| (1.0 - blend) * a[k] + blend * b[k]));
    let mut m = *pose;
    (m[3][0], m[3][1], m[3][2]) = (p[0], p[1], p[2]);
    m
}
