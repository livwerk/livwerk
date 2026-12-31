use crate::v::*;
use std::cmp::Ordering;
use std::collections::BinaryHeap;

#[derive(Clone, Debug, Default)]
pub struct Opts {
    pub target: usize,
    pub max_error: f32,
    pub endpoints: bool,
    pub locked: Vec<bool>,
    pub keep_vertices: bool,
}

pub struct Stats {
    pub tris: usize,
    pub error: f32,
    pub collapses: usize,
    pub stopped_early: bool,
}

type Quad = [f64; 10];

fn plane_quadric(n: [f64; 3], d: f64, w: f64) -> Quad {
    [n[0] * n[0] * w, n[0] * n[1] * w, n[0] * n[2] * w, n[0] * d * w, n[1] * n[1] * w, n[1] * n[2] * w, n[1] * d * w, n[2] * n[2] * w, n[2] * d * w, d * d * w]
}

fn qadd(a: &Quad, b: &Quad) -> Quad {
    core::array::from_fn(|i| a[i] + b[i])
}

fn qerr(q: &Quad, p: [f64; 3]) -> f64 {
    let (x, y, z) = (p[0], p[1], p[2]);
    (q[0] * x * x + 2.0 * q[1] * x * y + 2.0 * q[2] * x * z + 2.0 * q[3] * x + q[4] * y * y + 2.0 * q[5] * y * z + 2.0 * q[6] * y + q[7] * z * z + 2.0 * q[8] * z + q[9]).max(0.0)
}

fn qmin(q: &Quad) -> Option<[f64; 3]> {
    let (a, b, c, d, e, f) = (q[0], q[1], q[2], q[4], q[5], q[7]);
    let det = a * (d * f - e * e) - b * (b * f - e * c) + c * (b * e - d * c);
    let scale = (a + d + f).abs();
    if det.abs() < 1e-9 * scale * scale * scale || scale == 0.0 {
        return None;
    }
    let (r0, r1, r2) = (-q[3], -q[6], -q[8]);
    let x = (r0 * (d * f - e * e) - b * (r1 * f - e * r2) + c * (r1 * e - d * r2)) / det;
    let y = (a * (r1 * f - e * r2) - r0 * (b * f - e * c) + c * (b * r2 - r1 * c)) / det;
    let z = (a * (d * r2 - r1 * e) - b * (b * r2 - r1 * c) + r0 * (b * e - d * c)) / det;
    Some([x, y, z])
}

fn d3(p: V3) -> [f64; 3] {
    [p[0] as f64, p[1] as f64, p[2] as f64]
}

struct Cand {
    cost: f64,
    a: u32,
    b: u32,
    stamp: (u32, u32),
    to: V3,
}

impl PartialEq for Cand {
    fn eq(&self, o: &Self) -> bool {
        self.cmp(o) == Ordering::Equal
    }
}
impl Eq for Cand {}
impl PartialOrd for Cand {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Cand {
    fn cmp(&self, o: &Self) -> Ordering {
        o.cost.total_cmp(&self.cost).then(o.a.cmp(&self.a)).then(o.b.cmp(&self.b))
    }
}

struct Work {
    pos: Vec<V3>,
    tris: Vec<[u32; 3]>,
    alive: Vec<bool>,
    vtris: Vec<Vec<u32>>,
    quad: Vec<Quad>,
    weight: Vec<f64>,
    locked: Vec<bool>,
    stamp: Vec<u32>,
    endpoints: bool,
    orig: Vec<V3>,
}

impl Work {
    fn neighbors(&self, v: u32) -> Vec<u32> {
        let mut out: Vec<u32> = self.vtris[v as usize].iter().flat_map(|t| self.tris[*t as usize]).filter(|x| *x != v).collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    fn candidate(&self, a: u32, b: u32) -> Option<Cand> {
        let (la, lb) = (self.locked[a as usize], self.locked[b as usize]);
        if la && lb {
            return None;
        }
        let q = qadd(&self.quad[a as usize], &self.quad[b as usize]);
        let (pa, pb) = (self.pos[a as usize], self.pos[b as usize]);
        let mut best: Option<(f64, V3)> = None;
        let mut consider = |p: V3| {
            let e = qerr(&q, d3(p));
            if best.is_none_or(|b| e < b.0) {
                best = Some((e, p));
            }
        };
        if la {
            consider(pa);
        } else if lb {
            consider(pb);
        } else if self.endpoints {
            consider(pa);
            consider(pb);
        } else {
            consider(pa);
            consider(pb);
            let mid = mul(add(pa, pb), 0.5);
            consider(mid);
            if let Some(o) = qmin(&q) {
                let o = [o[0] as f32, o[1] as f32, o[2] as f32];
                if dist(o, mid) <= 2.0 * dist(pa, pb) {
                    consider(o);
                }
            }
        }
        let (cost, to) = best?;
        Some(Cand { cost, a, b, stamp: (self.stamp[a as usize], self.stamp[b as usize]), to })
    }

    fn safe(&self, a: u32, b: u32, to: V3) -> bool {
        let shared = self.vtris[a as usize].iter().filter(|t| self.tris[**t as usize].contains(&b)).count();
        if shared == 0 || shared > 2 {
            return false;
        }
        let (na, nb) = (self.neighbors(a), self.neighbors(b));
        let common = na.iter().filter(|x| nb.binary_search(x).is_ok()).count();
        if common != shared {
            return false;
        }
        let opp = |v: u32, other: u32| -> Vec<(u32, u32)> {
            let mut e: Vec<(u32, u32)> = self.vtris[v as usize].iter().map(|t| self.tris[*t as usize]).filter(|t| !t.contains(&other)).map(|t| {
                let r: Vec<u32> = t.iter().copied().filter(|x| *x != v).collect();
                (r[0].min(r[1]), r[0].max(r[1]))
            }).collect();
            e.sort_unstable();
            e
        };
        let eb = opp(b, a);
        if opp(a, b).iter().any(|e| eb.binary_search(e).is_ok()) {
            return false;
        }
        for &v in &[a, b] {
            for &t in &self.vtris[v as usize] {
                let tri = self.tris[t as usize];
                if tri.contains(&a) && tri.contains(&b) {
                    continue;
                }
                let p: [V3; 3] = tri.map(|x| self.pos[x as usize]);
                let q: [V3; 3] = tri.map(|x| if x == v { to } else { self.pos[x as usize] });
                let (n0, n1) = (cross(sub(p[1], p[0]), sub(p[2], p[0])), cross(sub(q[1], q[0]), sub(q[2], q[0])));
                let (l0, l1) = (len(n0), len(n1));
                if l1 < 1e-12 * (1.0 + l0) || dot(n0, n1) < 0.2 * l0 * l1 || dot(n1, self.orig[t as usize]) < 0.0 {
                    return false;
                }
            }
        }
        true
    }
}

pub fn simplify(pos: &mut Vec<V3>, tris: &mut Vec<[u32; 3]>, o: &Opts) -> Stats {
    let nv = pos.len();
    let mut w = Work { pos: core::mem::take(pos), tris: core::mem::take(tris), alive: Vec::new(), vtris: vec![Vec::new(); nv], quad: vec![[0.0; 10]; nv], weight: vec![0.0; nv], locked: if o.locked.len() == nv { o.locked.clone() } else { vec![false; nv] }, stamp: vec![0; nv], endpoints: o.endpoints, orig: Vec::new() };
    w.tris.retain(|t| t[0] != t[1] && t[1] != t[2] && t[0] != t[2]);
    w.alive = vec![true; w.tris.len()];
    w.orig = w.tris.iter().map(|t| norm(cross(sub(w.pos[t[1] as usize], w.pos[t[0] as usize]), sub(w.pos[t[2] as usize], w.pos[t[0] as usize])))).collect();
    let mut edges: Vec<(u32, u32, u32)> = Vec::with_capacity(w.tris.len() * 3);
    for (t, tri) in w.tris.iter().enumerate() {
        let p = tri.map(|v| d3(w.pos[v as usize]));
        let (e1, e2) = ([p[1][0] - p[0][0], p[1][1] - p[0][1], p[1][2] - p[0][2]], [p[2][0] - p[0][0], p[2][1] - p[0][1], p[2][2] - p[0][2]]);
        let n = [e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]];
        let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if l > 0.0 {
            let n = [n[0] / l, n[1] / l, n[2] / l];
            let k = plane_quadric(n, -(n[0] * p[0][0] + n[1] * p[0][1] + n[2] * p[0][2]), l * 0.5);
            for v in tri {
                w.quad[*v as usize] = qadd(&w.quad[*v as usize], &k);
                w.weight[*v as usize] += l * 0.5;
            }
        }
        for k in 0..3 {
            let (a, b) = (tri[k], tri[(k + 1) % 3]);
            edges.push((a.min(b), a.max(b), t as u32));
            w.vtris[tri[k] as usize].push(t as u32);
        }
    }
    edges.sort_unstable();
    let mut heap = BinaryHeap::new();
    let mut i = 0;
    while i < edges.len() {
        let mut j = i + 1;
        while j < edges.len() && edges[j].0 == edges[i].0 && edges[j].1 == edges[i].1 {
            j += 1;
        }
        let (a, b, t) = edges[i];
        if j - i == 1 {
            let tri = w.tris[t as usize];
            let (pa, pb) = (d3(w.pos[a as usize]), d3(w.pos[b as usize]));
            let p = tri.map(|v| w.pos[v as usize]);
            let fnrm = d3(norm(cross(sub(p[1], p[0]), sub(p[2], p[0]))));
            let e = [pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2]];
            let n = [e[1] * fnrm[2] - e[2] * fnrm[1], e[2] * fnrm[0] - e[0] * fnrm[2], e[0] * fnrm[1] - e[1] * fnrm[0]];
            let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            if l > 0.0 {
                let n = [n[0] / l, n[1] / l, n[2] / l];
                let k = plane_quadric(n, -(n[0] * pa[0] + n[1] * pa[1] + n[2] * pa[2]), l * l * 10.0);
                for v in [a, b] {
                    w.quad[v as usize] = qadd(&w.quad[v as usize], &k);
                    w.weight[v as usize] += l * l * 10.0;
                }
            }
        } else if j - i > 2 {
            w.locked[a as usize] = true;
            w.locked[b as usize] = true;
        }
        i = j;
    }
    i = 0;
    while i < edges.len() {
        let (a, b, _) = edges[i];
        if let Some(c) = w.candidate(a, b) {
            heap.push(c);
        }
        while i < edges.len() && edges[i].0 == a && edges[i].1 == b {
            i += 1;
        }
    }
    let mut live = w.tris.len();
    let mut stats = Stats { tris: live, error: 0.0, collapses: 0, stopped_early: false };
    while live > o.target {
        let Some(c) = heap.pop() else { break };
        let (a, b) = (c.a, c.b);
        if c.stamp != (w.stamp[a as usize], w.stamp[b as usize]) {
            continue;
        }
        let err = (c.cost / (w.weight[a as usize] + w.weight[b as usize]).max(1e-30)).sqrt() as f32;
        if o.max_error > 0.0 && err > o.max_error {
            break;
        }
        if !w.safe(a, b, c.to) {
            continue;
        }
        let keep = if w.endpoints { if c.to == w.pos[a as usize] { a } else { b } } else if w.locked[b as usize] { b } else { a };
        let gone = if keep == a { b } else { a };
        w.pos[keep as usize] = c.to;
        w.quad[keep as usize] = qadd(&w.quad[a as usize], &w.quad[b as usize]);
        w.weight[keep as usize] = w.weight[a as usize] + w.weight[b as usize];
        let moved = core::mem::take(&mut w.vtris[gone as usize]);
        for t in moved {
            if !w.alive[t as usize] {
                continue;
            }
            if w.tris[t as usize].contains(&keep) {
                w.alive[t as usize] = false;
                live -= 1;
            } else {
                for x in &mut w.tris[t as usize] {
                    if *x == gone {
                        *x = keep;
                    }
                }
                w.vtris[keep as usize].push(t);
            }
        }
        let alive = &w.alive;
        w.vtris[keep as usize].retain(|t| alive[*t as usize]);
        w.stamp[keep as usize] += 1;
        w.stamp[gone as usize] += 1;
        stats.collapses += 1;
        stats.error = stats.error.max(err);
        for n in w.neighbors(keep) {
            w.vtris[n as usize].retain(|t| alive_at(&w.alive, *t));
            if let Some(c) = w.candidate(keep.min(n), keep.max(n)) {
                heap.push(c);
            }
        }
    }
    if o.keep_vertices {
        *tris = w.tris.iter().zip(&w.alive).filter(|(_, a)| **a).map(|(t, _)| *t).collect();
        stats.tris = tris.len();
        stats.stopped_early = tris.len() > o.target;
        *pos = w.pos;
        return stats;
    }
    let mut map = vec![u32::MAX; nv];
    let (mut out_pos, mut out_tris) = (Vec::new(), Vec::new());
    for (t, tri) in w.tris.iter().enumerate() {
        if !w.alive[t] {
            continue;
        }
        out_tris.push(tri.map(|v| {
            if map[v as usize] == u32::MAX {
                map[v as usize] = out_pos.len() as u32;
                out_pos.push(w.pos[v as usize]);
            }
            map[v as usize]
        }));
    }
    stats.tris = out_tris.len();
    stats.stopped_early = out_tris.len() > o.target;
    *pos = out_pos;
    *tris = out_tris;
    stats
}

fn alive_at(alive: &[bool], t: u32) -> bool {
    alive[t as usize]
}
