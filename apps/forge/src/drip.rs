use crate::grid::Grid;
use crate::solid::Solid;
use engine_core_mesh::noise::{Rng, perlin};
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, topo};
use std::collections::HashMap;

const STEPS: usize = 4000;

struct Seg {
    a: V3,
    b: V3,
    r: [f32; 2],
    t: [f32; 2],
    force: f32,
    id: u32,
}

pub struct Trails {
    segs: Vec<Seg>,
    grid: Grid,
}

#[derive(Clone, Copy, Default)]
pub struct Wet {
    pub k: f32,
    pub tone: f32,
}

struct Met {
    at: Vec<(V3, u32)>,
    cells: HashMap<[i32; 3], Vec<u32>>,
    near: f32,
}

impl Met {
    fn new(m: &Mesh, others: &[[V3; 3]], near: f32) -> Met {
        let own = Solid::new(0, (0..m.nt()).map(|t| m.tri_pos(t)).collect(), (0..m.nt() as u32).collect(), false);
        let area: f32 = others.iter().map(|p| len(cross(sub(p[1], p[0]), sub(p[2], p[0]))) * 0.5).sum();
        let step = (near * 0.6).max(engine_core_base::fm::sqrtf(area / 600_000.0));
        let slot = |p: V3| p.map(|x| (x / (near * 0.45)).floor() as i32);
        let some = crate::par::rows(others.len().div_ceil(256) as u32, &|j| others[j as usize * 256..(j as usize * 256 + 256).min(others.len())].iter().flat_map(|p| {
            let n = [0, 1, 2].iter().map(|k| dist(p[*k], p[(k + 1) % 3])).fold(0.0, f32::max);
            let n = ((n / step).ceil() as i32).clamp(1, 400);
            (0..=n).flat_map(move |i| (0..=n - i).map(move |k| { let (u, v) = (i as f32 / n as f32, k as f32 / n as f32); let q = add(mul(p[0], 1.0 - u - v), add(mul(p[1], u), mul(p[2], v))); let k = slot(q); (k, k.map(|x| (x as f32 + 0.5) * near * 0.45)) }))
        }).collect::<HashMap<_, _>>());
        let mut few: HashMap<[i32; 3], V3> = HashMap::new();
        some.into_iter().for_each(|m| few.extend(m));
        let mut few: Vec<([i32; 3], V3)> = few.into_iter().collect();
        few.sort_unstable_by_key(|x| x.0);
        let got = crate::par::rows(few.len().div_ceil(256) as u32, &|j| few[j as usize * 256..(j as usize * 256 + 256).min(few.len())].iter().filter_map(|x| own.bvh().nearest(x.1, near).map(|h| (h.1, h.0))).collect::<Vec<_>>());
        let mut out = Met { at: got.into_iter().flatten().collect(), cells: HashMap::new(), near };
        for i in 0..out.at.len() {
            out.cells.entry(out.key(out.at[i].0)).or_default().push(i as u32);
        }
        out
    }

    fn key(&self, p: V3) -> [i32; 3] {
        p.map(|x| (x / self.near).floor() as i32)
    }

    fn touch(&self, p: V3) -> bool {
        let k = self.key(p);
        (0..27).any(|d| self.cells.get(&[k[0] + d % 3 - 1, k[1] + d / 3 % 3 - 1, k[2] + d / 9 - 1]).is_some_and(|l| l.iter().any(|q| dist(self.at[*q as usize].0, p) < self.near)))
    }
}

struct Land<'a> {
    m: &'a Mesh,
    class: Vec<u32>,
    across: HashMap<(u32, u32), [u32; 2]>,
    face: Vec<V3>,
}

pub struct Ask {
    pub wide: f32,
    pub long: f32,
    pub amount: f32,
    pub seed: u32,
}

impl<'a> Land<'a> {
    fn new(m: &'a Mesh) -> Land<'a> {
        let w = topo::weld(&m.pos, 0.0);
        let mut across: HashMap<(u32, u32), [u32; 2]> = HashMap::new();
        for t in 0..m.nt() {
            let v = m.tri(t).map(|v| w.class[v]);
            for k in 0..3 {
                let (a, b) = (v[k], v[(k + 1) % 3]);
                let e = across.entry((a.min(b), a.max(b))).or_insert([u32::MAX; 2]);
                if e[0] == u32::MAX { e[0] = t as u32 } else { e[1] = t as u32 }
            }
        }
        let face = (0..m.nt()).map(|t| { let p = m.tri_pos(t); norm_or(cross(sub(p[1], p[0]), sub(p[2], p[0])), Y) }).collect();
        Land { m, class: w.class, across, face }
    }

    fn walk(&self, mut t: usize, mut p: V3, long: f32, wide: f32, seed: u32, met: &Met) -> Vec<V3> {
        let mut out = vec![p];
        let (mut gone, mut from) = (0f32, usize::MAX);
        for _ in 0..STEPS {
            let n = self.face[t];
            let sway = perlin([p[0] / wide / 3.0, p[1] / wide / 5.0, p[2] / wide / 3.0], seed) * 0.35;
            let g = add([0.0, -1.0, 0.0], mul(norm_or(cross(n, Y), X), sway));
            let d = madd(g, n, -dot(g, n));
            if len(d) < 0.3 || n[1] < -0.55 {
                break;
            }
            let slow = (0.7 / len(d)).max(1.0);
            let d = norm(d);
            let v = self.m.tri_pos(t);
            let mut best = (f32::MAX, 0);
            for k in 0..3 {
                let (a, b) = (v[k], v[(k + 1) % 3]);
                let side = cross(sub(b, a), n);
                let (up, away) = (dot(side, d), dot(side, sub(a, p)));
                if up > 1e-9 {
                    let s = (away / up).max(0.0);
                    if s < best.0 && !(k == from && s < 1e-9) {
                        best = (s, k);
                    }
                }
            }
            if best.0 == f32::MAX {
                break;
            }
            let s = best.0.min((long - gone) / slow);
            p = madd(p, d, s);
            gone += s * slow;
            if dist(p, out[out.len() - 1]) > wide * 0.25 {
                out.push(p);
                if gone > met.near * 2.5 && met.touch(p) {
                    break;
                }
            }
            if gone >= long - 1e-6 {
                break;
            }
            let (a, b) = (self.class[self.m.tri(t)[best.1]], self.class[self.m.tri(t)[(best.1 + 1) % 3]]);
            let e = self.across[&(a.min(b), a.max(b))];
            let next = if e[0] as usize == t { e[1] } else { e[0] };
            if next == u32::MAX {
                break;
            }
            t = next as usize;
            from = (0..3).find(|k| { let (x, y) = (self.class[self.m.tri(t)[*k]], self.class[self.m.tri(t)[(k + 1) % 3]]); (x.min(y), x.max(y)) == (a.min(b), a.max(b)) }).unwrap_or(usize::MAX);
            let c = self.m.tri_pos(t);
            p = lerp(p, mul(add(add(c[0], c[1]), c[2]), 1.0 / 3.0), 1e-4);
        }
        out.push(p);
        out
    }

    fn starts(&self, met: &Met) -> Vec<(usize, V3, f32)> {
        let mut out: Vec<(usize, V3, f32)> = met.at.iter().filter_map(|(p, t)| {
            let n = self.face[*t as usize];
            let down = norm_or(sub([0.0, -1.0, 0.0], mul(n, -n[1])), [0.0, -1.0, 0.0]);
            if n[1] < -0.35 || n[1] > 0.93 || met.touch(madd(*p, down, met.near * 2.2)) {
                return None;
            }
            let side = cross(n, down);
            let end = [-3.0f32, 3.0].iter().any(|k| !met.touch(madd(*p, side, met.near * k)));
            Some((*t as usize, *p, met.near * if end { 1.2 } else { 0.3 }))
        }).collect();
        for t in 0..self.m.nt() {
            let (n, v) = (self.face[t], self.m.tri_pos(t));
            if n[1] < -0.35 || n[1] > 0.93 {
                continue;
            }
            for k in 0..3 {
                let (a, b) = (v[k], v[(k + 1) % 3]);
                let (x, y) = (self.class[self.m.tri(t)[k]], self.class[self.m.tri(t)[(k + 1) % 3]]);
                let e = self.across[&(x.min(y), x.max(y))];
                let other = if e[0] as usize == t { e[1] } else { e[0] };
                let mid = mul(add(a, b), 0.5);
                let third = v[(k + 2) % 3];
                let long = dist(a, b);
                if long < 1e-7 || mid[1] < third[1] {
                    continue;
                }
                let bend = if other == u32::MAX { 1.0 } else { let o = self.face[other as usize]; if dot(n, o) < 0.82 && o[1] > n[1] - 0.05 { 1.0 } else { 0.0 } };
                if bend > 0.0 && !met.at.is_empty() && !met.touch(mid) {
                    out.push((t, mid, long * 0.35));
                } else if bend > 0.0 {
                    out.push((t, mid, long));
                }
            }
        }
        out
    }
}

impl Trails {
    pub fn new(m: &Mesh, others: &[[V3; 3]], o: &Ask) -> Trails {
        let (land, met) = (Land::new(m), Met::new(m, others, (o.wide * 0.5).max(0.004)));
        let mut r = Rng::new(o.seed as u64 * 7919 + 13);
        let mut from = land.starts(&met);
        if from.is_empty() {
            from = (0..m.nt()).filter(|t| (0.05..0.9).contains(&land.face[*t][1])).map(|t| { let p = m.tri_pos(t); (t, mul(add(add(p[0], p[1]), p[2]), 1.0 / 3.0), fm_sqrt(len(cross(sub(p[1], p[0]), sub(p[2], p[0]))))) }).collect();
        }
        let whole: f32 = from.iter().map(|x| x.2).sum();
        let mut out = Trails { segs: Vec::new(), grid: Grid::new(o.wide * 1.25) };
        let many = (whole / o.wide * 0.8 * o.amount).ceil().clamp(1.0, 3000.0) as usize;
        let mut sums = Vec::with_capacity(from.len());
        let mut s = 0.0;
        from.iter().for_each(|x| { s += x.2; sums.push(s) });
        for k in 0..if from.is_empty() { 0 } else { many } {
            let pick = r.f32() * s;
            let i = sums.partition_point(|x| *x < pick).min(from.len() - 1);
            let (t, p, _) = from[i];
            let v = m.tri_pos(t);
            let c = mul(add(add(v[0], v[1]), v[2]), 1.0 / 3.0);
            let q = lerp(p, c, 0.02 + 0.1 * r.f32());
            let much = r.f32();
            let (long, wide) = (o.long * (0.2 + 1.1 * much * much), o.wide * (0.18 + 0.9 * much * much * much));
            let l = land.walk(t, q, long, o.wide, o.seed + k as u32, &met);
            let all: f32 = l.windows(2).map(|w| dist(w[0], w[1])).sum();
            if all < o.wide * 2.0 {
                continue;
            }
            let mut at = 0.0;
            for w in l.windows(2) {
                let d = dist(w[0], w[1]);
                let (t0, t1) = (at / all, (at + d) / all);
                at += d;
                let girth = |t: f32| wide * 0.5 * (1.0 - 0.45 * t);
                out.add(Seg { a: w[0], b: w[1], r: [girth(t0), girth(t1)], t: [t0, t1], force: 0.45 + 0.55 * much, id: k as u32 });
            }
        }
        out
    }

    fn add(&mut self, s: Seg) {
        self.grid.line(s.a, s.b, self.segs.len() as u32);
        self.segs.push(s);
    }

    pub fn at(&self, p: V3, wide: f32) -> Wet {
        let wob = std::cell::LazyCell::new(|| (1.0 + 0.3 * perlin([p[0] / wide * 0.9, p[1] / wide * 0.3, p[2] / wide * 0.9], 5)).max(0.4));
        let vein = std::cell::LazyCell::new(|| 0.72 + 0.42 * perlin([p[0] / wide * 4.5, p[1] / wide * 0.22, p[2] / wide * 4.5], 6));
        let mut near: Vec<(u32, f32, f32, f32)> = Vec::new();
        for i in self.grid.near(p) {
            let s = &self.segs[i as usize];
            let ab = sub(s.b, s.a);
            let u = (dot(sub(p, s.a), ab) / dot(ab, ab).max(1e-18)).clamp(0.0, 1.0);
            let (r, far) = (s.r[0] + (s.r[1] - s.r[0]) * u, dist(p, madd(s.a, ab, u)));
            if far >= r * 2.0 {
                continue;
            }
            let x = far / (r * *wob).max(1e-7);
            if x >= 1.15 {
                continue;
            }
            let t = s.t[0] + (s.t[1] - s.t[0]) * u;
            match near.iter_mut().find(|n| n.0 == s.id) {
                Some(n) if x < n.1 => *n = (s.id, x, t, s.force),
                Some(_) => {}
                None => near.push((s.id, x, t, s.force)),
            }
        }
        near.into_iter().fold(Wet::default(), |out, (_, x, t, force)| {
            let (body, ring) = (crate::tnoise::sm(1.1, 0.35, x), crate::tnoise::sm(0.5, 0.8, x) * crate::tnoise::sm(1.1, 0.9, x));
            let k = (body + 0.25 * ring).min(1.0) * (1.0 - t).powf(0.8) * force * *vein;
            if k > out.k { Wet { k: k.min(1.0), tone: 1.0 - 0.15 * ring } } else { out }
        })
    }
}

fn fm_sqrt(x: f32) -> f32 {
    engine_core_base::fm::sqrtf(x)
}
