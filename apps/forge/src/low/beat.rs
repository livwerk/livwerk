use super::kinds;
use super::spin::Axis;
use crate::ray::Bvh;
use crate::stage::Stage;
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;
use std::f32::consts::TAU;

const SPOTS: usize = 420;
const FREE: [f32; 4] = [0.381_966, 0.123_7, 0.271_3, 0.047_9];

pub fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 { a } else { gcd(b, a % b) }
}

struct Spot {
    p: V3,
    n: V3,
    mat: u16,
    tone: f32,
}

pub const ANY: u128 = u128::MAX;

pub fn most(mask: u128) -> u32 {
    if mask == ANY { 0 } else { (2..=72).rev().find(|n| mask >> n & 1 == 1).unwrap_or(1) }
}

pub fn beats(st: &Stage, m: &Mesh, x: &Axis, lines: &[&[V2]], tol: f32, step: f32) -> Vec<Vec<u128>> {
    let tones = kinds::Tones::of(st, m);
    let face: Vec<V3> = (0..m.nt()).map(|t| m.face_normal(t)).collect();
    let mean = face.iter().map(|f| len(*f)).sum::<f32>() / m.nt().max(1) as f32;
    let long = |l: &[V2]| (0..l.len()).map(|i| { let (a, b) = (l[i], l[(i + 1) % l.len()]); (a[0] - b[0]).hypot(a[1] - b[1]) }).sum::<f32>();
    let zone = |l: &[V2]| ((step * 5.0 / (long(l) / l.len() as f32)).ceil() as usize).clamp(1, l.len());
    let marks: Vec<(V2, u32)> = lines.iter().scan(0u32, |from, l| { let (z, a) = (zone(l), *from); *from += l.len().div_ceil(z) as u32; Some(l.iter().enumerate().step_by(2).map(move |(i, p)| (*p, a + (i / z) as u32)).collect::<Vec<_>>()) }).flatten().collect();
    let zones = lines.iter().map(|l| l.len().div_ceil(zone(l))).sum::<usize>();
    let all = (0..m.nt()).map(|t| 1.0 + len(face[t]) / mean.max(1e-20)).sum::<f32>();
    let rate = (zones * SPOTS) as f32 * 1.6 / all.max(1.0);
    let picked: Vec<Vec<(u32, Spot)>> = crate::par::rows(m.nt() as u32, &|t| {
        let t = t as usize;
        let want = (1.0 + len(face[t]) / mean.max(1e-20)) * rate + super::cast::rnd(t as u32, 7);
        let (p, v) = (m.tri_pos(t), m.tri(t));
        (0..(want as usize).min(4000)).map(|k| {
            let (a, b) = (super::cast::rnd(t as u32, k as u32 * 2 + 11), super::cast::rnd(t as u32, k as u32 * 2 + 12));
            let (a, b) = if a + b > 1.0 { (1.0 - a, 1.0 - b) } else { (a, b) };
            let (a, b) = (a * 0.94 + 0.02, b * 0.94 + 0.02);
            let at = add(add(mul(p[0], 1.0 - a - b), mul(p[1], a)), mul(p[2], b));
            let (r, y, _) = x.round(at);
            let z = marks.iter().min_by(|q, w| { let d = |q: &V2| (q[0] - r).powi(2) + (q[1] - y).powi(2); d(&q.0).total_cmp(&d(&w.0)) }).map_or(0, |q| q.1);
            (z, Spot { p: at, n: norm(face[t]), mat: m.tri_mat[t], tone: tones.at(m.tri_mat[t], v.map(|i| m.uv[i]), [1.0 - a - b, a, b]) })
        }).collect()
    });
    let mut own: Vec<Vec<Spot>> = (0..zones).map(|_| Vec::new()).collect();
    picked.into_iter().flatten().for_each(|(z, s)| own[z as usize].push(s));
    let tree = Bvh::build(&(0..m.nt()).map(|t| m.tri_pos(t)).collect::<Vec<_>>());
    let holds = |l: &[Spot], turn: f32| {
        let (q, most, every) = (x.turn(turn), l.len().min(SPOTS) / 70, (l.len() / SPOTS).max(1));
        let mut miss = 0;
        for s in l.iter().step_by(every) {
            let same = tree.nearest(q.point(s.p), tol).is_some_and(|(t, at, _)| {
                let t = t as usize;
                m.tri_mat[t] == s.mat && dot(q.dir(s.n), norm(face[t])) > 0.8 && (tones.at(s.mat, m.tri(t).map(|i| m.uv[i]), crate::simplify_uv::weigh(at, m.tri_pos(t))) - s.tone).abs() < 0.07
            });
            miss += !same as usize;
            if miss > most {
                return false;
            }
        }
        true
    };
    let found: Vec<u128> = crate::par::rows(zones as u32, &|z| {
        let l = &own[z as usize];
        if l.len() < 8 || FREE.iter().all(|f| holds(l, f * TAU)) {
            return ANY;
        }
        (2..=72u32).filter(|n| holds(l, TAU / *n as f32)).fold(0, |m, n| m | 1u128 << n)
    });
    lines.iter().scan(0usize, |from, l| { let (z, a) = (zone(l), *from); *from += l.len().div_ceil(z); Some((0..l.len()).map(|i| found[a + i / z]).collect()) }).collect()
}
