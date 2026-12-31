use crate::mesh::{Mb, Mesh};
use crate::poly;
use crate::v::*;
use engine_core_base::fm;

const HARD: f32 = 0.6;

struct Ring {
    p: Vec<V2>,
    out: Vec<V2>,
    long: Vec<f32>,
    turn: Vec<f32>,
}

fn dot2(a: V2, b: V2) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}

fn turned(v: V2, a: f32) -> V2 {
    let (s, c) = (fm::sinf(a), fm::cosf(a));
    [v[0] * c - v[1] * s, v[0] * s + v[1] * c]
}

impl Ring {
    fn new(raw: &[V2]) -> Ring {
        let gap = |a: V2, b: V2| fm::sqrtf((b[0] - a[0]) * (b[0] - a[0]) + (b[1] - a[1]) * (b[1] - a[1]));
        let mut p: Vec<V2> = Vec::with_capacity(raw.len());
        raw.iter().for_each(|q| if p.last().is_none_or(|l| gap(*l, *q) > 1e-7) { p.push(*q) });
        while p.len() > 1 && gap(p[0], p[p.len() - 1]) <= 1e-7 {
            p.pop();
        }
        let n = p.len();
        let long: Vec<f32> = (0..n).map(|i| gap(p[i], p[(i + 1) % n])).collect();
        let out: Vec<V2> = (0..n).map(|i| { let (a, b) = (p[i], p[(i + 1) % n]); [(b[1] - a[1]) / long[i], (a[0] - b[0]) / long[i]] }).collect();
        let turn = (0..n).map(|i| { let (a, b) = (out[(i + n - 1) % n], out[i]); fm::atan2f(a[0] * b[1] - a[1] * b[0], dot2(a, b)) }).collect();
        Ring { p, out, long, turn }
    }

    fn rounded(&self, r: f32, segs: u32) -> Ring {
        let n = self.p.len();
        let mut out = Vec::new();
        for i in 0..n {
            let (p, a) = (self.p[i], self.turn[i]);
            if a < HARD || a > 3.0 {
                out.push(p);
                continue;
            }
            let (before, after) = ((i + n - 1) % n, i);
            let half = fm::tanf(a * 0.5);
            let run = (r * half).min(self.long[before].min(self.long[after]) * 0.45);
            let (r, from) = (run / half, self.out[before]);
            let start = [p[0] + from[1] * run, p[1] - from[0] * run];
            let mid = [start[0] - from[0] * r, start[1] - from[1] * r];
            let steps = (a / std::f32::consts::FRAC_PI_2 * segs as f32 * 2.0).ceil().max(1.0) as u32;
            out.extend((0..=steps).map(|k| { let d = turned(from, a * k as f32 / steps as f32); [mid[0] + d[0] * r, mid[1] + d[1] * r] }));
        }
        Ring::new(&out)
    }

    fn room(&self) -> f32 {
        let n = self.p.len();
        (0..n).map(|i| { let s = fm::tanf(self.turn[i] * 0.5) + fm::tanf(self.turn[(i + 1) % n] * 0.5); if s > 1e-6 { self.long[i] / s } else { f32::MAX } }).fold(f32::MAX, f32::min)
    }

    fn inset(&self, d: f32) -> Vec<V2> {
        let n = self.p.len();
        (0..n).map(|i| {
            let (a, b) = (self.out[(i + n - 1) % n], self.out[i]);
            let k = d / (1.0 + dot2(a, b)).max(0.2);
            [self.p[i][0] - (a[0] + b[0]) * k, self.p[i][1] - (a[1] + b[1]) * k]
        }).collect()
    }

    fn faces(&self, i: usize) -> [V2; 2] {
        let n = self.p.len();
        let (j, i) = ((i + n - 1) % n, i % n);
        let (a, b, la, lb) = (self.out[j], self.out[i], self.long[j], self.long[i]);
        if self.turn[i].abs() > HARD {
            return [a, b];
        }
        if la > lb * 4.0 {
            return [a, a];
        }
        if lb > la * 4.0 {
            return [b, b];
        }
        let s = [a[0] + b[0], a[1] + b[1]];
        let l = fm::sqrtf(dot2(s, s));
        [[s[0] / l, s[1] / l]; 2]
    }
}

fn crossed(rings: &[Vec<V2>]) -> bool {
    let segs: Vec<(usize, usize, usize, V2, V2)> = rings.iter().enumerate().flat_map(|(r, l)| (0..l.len()).map(move |i| (r, i, l.len(), l[i], l[(i + 1) % l.len()]))).collect();
    let side = |a: V2, b: V2, c: V2| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    segs.iter().enumerate().any(|(k, (r, i, n, a, b))| {
        segs[k + 1..].iter().any(|(q, j, _, c, d)| {
            let beside = r == q && ((i + 1) % n == *j || (j + 1) % n == *i);
            !beside && a[0].min(b[0]) <= c[0].max(d[0]) && c[0].min(d[0]) <= a[0].max(b[0]) && a[1].min(b[1]) <= c[1].max(d[1]) && c[1].min(d[1]) <= a[1].max(b[1]) && side(*a, *b, *c) * side(*a, *b, *d) < 0.0 && side(*c, *d, *a) * side(*c, *d, *b) < 0.0
        })
    })
}

pub fn slab(mat: &str, outline: &[V2], holes: &[Vec<V2>], depth: f32, bevel: f32, segs: u32) -> Mesh {
    let segs = segs.clamp(1, 8);
    let mut rings: Vec<Ring> = std::iter::once((outline, true)).chain(holes.iter().map(|h| (h.as_slice(), false))).filter(|(r, _)| r.len() >= 3).map(|(r, ccw)| {
        let mut p = r.to_vec();
        if (poly::area2(&p) > 0.0) != ccw {
            p.reverse();
        }
        Ring::new(&p).rounded(bevel * 1.25, segs)
    }).collect();
    rings.retain(|r| r.p.len() >= 3);
    let mut m = Mesh::new();
    if rings.is_empty() {
        return m;
    }
    let mut e = rings.iter().map(Ring::room).fold(bevel, |a, r| a.min(r * 0.9)).min(depth * 0.45);
    for _ in 0..8 {
        if e < bevel * 0.02 || !crossed(&rings.iter().map(|r| r.inset(e)).collect::<Vec<_>>()) {
            break;
        }
        e *= 0.6;
    }
    let round = e >= bevel * 0.02;
    let arc: Vec<[f32; 2]> = if round { (0..=segs).map(|k| { let a = std::f32::consts::FRAC_PI_2 * k as f32 / segs as f32; [fm::cosf(a), fm::sinf(a)] }).collect() } else { vec![[1.0, 0.0]] };
    let e = if round { e } else { 0.0 };
    let last = arc.len() - 1;
    let level = |k: usize, up: bool| {
        let ([c, s], end) = (arc[k], k == last);
        let (d, low) = if end { (e, 0.0) } else { (e * (1.0 - c), e * (1.0 - s)) };
        if up { (depth - low, d, c, s) } else { (low, d, c, -s) }
    };
    let levels: Vec<(f32, f32, f32, f32)> = (0..=last).rev().map(|k| level(k, false)).chain((0..=last).map(|k| level(k, true))).collect();
    let mut mb = Mb::new(&mut m, mat);
    for ring in &rings {
        let n = ring.p.len();
        let mut below: Vec<[u32; 2]> = Vec::new();
        for (y, d, c, s) in &levels {
            let at = ring.inset(*d);
            let mut u = 0.0;
            let row: Vec<[u32; 2]> = (0..=n).map(|i| {
                let p = at[i % n];
                let [a, b] = ring.faces(i);
                let mut put = |o: V2| mb.v([p[0], *y, p[1]], norm([o[0] * c, *s, o[1] * c]), [u, depth - y]);
                let first = put(a);
                let second = if a == b { first } else { put(b) };
                u += if i < n { ring.long[i] } else { 0.0 };
                [first, second]
            }).collect();
            if !below.is_empty() {
                for i in 0..n {
                    let o = ring.out[i];
                    mb.quad_o(below[i][1], below[i + 1][0], row[i + 1][0], row[i][1], [o[0], *s, o[1]]);
                }
            }
            below = row;
        }
    }
    let caps: Vec<Vec<V2>> = rings.iter().map(|r| r.inset(e)).collect();
    let (pts, tris) = poly::triangulate(&caps[0], &caps[1..]);
    let lo = pts.iter().map(|p| p[0]).fold(f32::MAX, f32::min);
    let hi = pts.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
    for (y, up) in [(depth, Y), (0.0, [0.0, -1.0, 0.0])] {
        let base = mb.m.nv() as u32;
        pts.iter().for_each(|q| { mb.v([q[0], y, q[1]], up, [q[0] - lo, hi - q[1]]); });
        tris.iter().for_each(|t| mb.tri_o(base + t[0], base + t[1], base + t[2], up));
    }
    m
}
