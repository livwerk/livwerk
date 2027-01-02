use crate::v::*;
use std::cmp::Ordering;
use std::collections::BinaryHeap;

pub type Quad = [f64; 10];

pub fn plane(n: [f64; 3], d: f64, w: f64) -> Quad {
    [n[0] * n[0] * w, n[0] * n[1] * w, n[0] * n[2] * w, n[0] * d * w, n[1] * n[1] * w, n[1] * n[2] * w, n[1] * d * w, n[2] * n[2] * w, n[2] * d * w, d * d * w]
}

pub fn qadd(a: &Quad, b: &Quad) -> Quad {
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

pub fn d3(p: V3) -> [f64; 3] {
    [p[0] as f64, p[1] as f64, p[2] as f64]
}

pub struct Cand {
    cost: f64,
    pub a: u32,
    pub b: u32,
    stamp: (u32, u32),
    pub to: V3,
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

pub trait Cost {
    type Plan;
    fn plan(&self, net: &Net, a: u32, b: u32) -> Option<(Quad, Self::Plan)>;
    fn fits(&self, _net: &Net, _c: &Cand, _plan: &Self::Plan) -> bool {
        true
    }
    fn join(&mut self, net: &Net, c: &Cand, plan: Self::Plan, keep: u32);
}

pub struct Net {
    pub pos: Vec<V3>,
    pub tris: Vec<[u32; 3]>,
    pub alive: Vec<bool>,
    pub locked: Vec<bool>,
    pub weight: Vec<f64>,
    pub orig: Vec<V3>,
    pub edges: Vec<(u32, u32, u32)>,
    pub endpoints: bool,
    vtris: Vec<Vec<u32>>,
    stamp: Vec<u32>,
}

pub struct Done {
    pub live: usize,
    pub error: f32,
    pub collapses: usize,
}

impl Net {
    pub fn new(pos: Vec<V3>, tris: Vec<[u32; 3]>, locked: Vec<bool>) -> Net {
        let orig = tris.iter().map(|t| norm(cross(sub(pos[t[1] as usize], pos[t[0] as usize]), sub(pos[t[2] as usize], pos[t[0] as usize])))).collect();
        let mut vtris = vec![Vec::new(); pos.len()];
        let mut edges = Vec::with_capacity(tris.len() * 3);
        for (t, tri) in tris.iter().enumerate() {
            for k in 0..3 {
                let (a, b) = (tri[k], tri[(k + 1) % 3]);
                edges.push((a.min(b), a.max(b), t as u32));
                vtris[a as usize].push(t as u32);
            }
        }
        edges.sort_unstable();
        Net { weight: vec![0.0; pos.len()], stamp: vec![0; pos.len()], alive: vec![true; tris.len()], pos, tris, locked, orig, edges, endpoints: false, vtris }
    }

    pub fn live(&self, v: u32) -> impl Iterator<Item = u32> + '_ {
        self.vtris[v as usize].iter().copied().filter(|t| self.alive[*t as usize])
    }

    pub fn rim(&mut self, a: u32, b: u32, t: u32, k: f64) -> Option<Quad> {
        let (pa, pb, f) = (d3(self.pos[a as usize]), d3(self.pos[b as usize]), d3(self.orig[t as usize]));
        let e = [pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2]];
        let n = [e[1] * f[2] - e[2] * f[1], e[2] * f[0] - e[0] * f[2], e[0] * f[1] - e[1] * f[0]];
        let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if l <= 0.0 {
            return None;
        }
        let n = [n[0] / l, n[1] / l, n[2] / l];
        [a, b].iter().for_each(|v| self.weight[*v as usize] += l * l * k);
        Some(plane(n, -(n[0] * pa[0] + n[1] * pa[1] + n[2] * pa[2]), l * l * k))
    }

    fn neighbors(&self, v: u32) -> Vec<u32> {
        let mut out: Vec<u32> = self.live(v).flat_map(|t| self.tris[t as usize]).filter(|x| *x != v).collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    fn candidate<C: Cost>(&self, cost: &C, a: u32, b: u32) -> Option<Cand> {
        let (la, lb) = (self.locked[a as usize], self.locked[b as usize]);
        if la && lb {
            return None;
        }
        let q = cost.plan(self, a, b)?.0;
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
        } else {
            consider(pa);
            consider(pb);
            if !self.endpoints {
                let mid = mul(add(pa, pb), 0.5);
                consider(mid);
                if let Some(o) = qmin(&q) {
                    let o = [o[0] as f32, o[1] as f32, o[2] as f32];
                    if dist(o, mid) <= 2.0 * dist(pa, pb) {
                        consider(o);
                    }
                }
            }
        }
        let (cost, to) = best?;
        Some(Cand { cost, a, b, stamp: (self.stamp[a as usize], self.stamp[b as usize]), to })
    }

    fn safe(&self, a: u32, b: u32, to: V3) -> bool {
        let shared = self.live(a).filter(|t| self.tris[*t as usize].contains(&b)).count();
        if shared == 0 || shared > 2 {
            return false;
        }
        let (na, nb) = (self.neighbors(a), self.neighbors(b));
        if na.iter().filter(|x| nb.binary_search(x).is_ok()).count() != shared {
            return false;
        }
        let opp = |v: u32, other: u32| -> Vec<(u32, u32)> {
            let mut e: Vec<(u32, u32)> = self.live(v).map(|t| self.tris[t as usize]).filter(|t| !t.contains(&other)).map(|t| {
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
        self.around(a, b).all(|(v, t)| {
            let tri = self.tris[t as usize];
            let p: [V3; 3] = tri.map(|x| self.pos[x as usize]);
            let q: [V3; 3] = tri.map(|x| if x == v { to } else { self.pos[x as usize] });
            let (n0, n1) = (cross(sub(p[1], p[0]), sub(p[2], p[0])), cross(sub(q[1], q[0]), sub(q[2], q[0])));
            let (l0, l1) = (len(n0), len(n1));
            !(l1 < 1e-12 * (1.0 + l0) || dot(n0, n1) < 0.2 * l0 * l1 || dot(n1, self.orig[t as usize]) < 0.0)
        })
    }

    pub fn around(&self, a: u32, b: u32) -> impl Iterator<Item = (u32, u32)> + '_ {
        [a, b].into_iter().flat_map(|v| self.live(v).map(move |t| (v, t))).filter(move |(_, t)| { let tri = self.tris[*t as usize]; !(tri.contains(&a) && tri.contains(&b)) })
    }

    pub fn collapse<C: Cost>(&mut self, cost: &mut C, mut live: usize, target: usize, max_error: f32) -> Done {
        let mut heap = BinaryHeap::new();
        let edges = core::mem::take(&mut self.edges);
        for (k, (a, b, _)) in edges.iter().enumerate() {
            if k == 0 || (edges[k - 1].0, edges[k - 1].1) != (*a, *b) {
                heap.extend(self.candidate(cost, *a, *b));
            }
        }
        drop(edges);
        let mut done = Done { live, error: 0.0, collapses: 0 };
        while live > target {
            let Some(c) = heap.pop() else { break };
            let (a, b) = (c.a, c.b);
            if c.stamp != (self.stamp[a as usize], self.stamp[b as usize]) {
                continue;
            }
            let err = (c.cost / (self.weight[a as usize] + self.weight[b as usize]).max(1e-30)).sqrt() as f32;
            if max_error > 0.0 && err > max_error {
                break;
            }
            let Some((_, plan)) = cost.plan(self, a, b) else { continue };
            if !self.safe(a, b, c.to) || !cost.fits(self, &c, &plan) {
                continue;
            }
            let keep = if self.endpoints { if c.to == self.pos[a as usize] { a } else { b } } else if self.locked[b as usize] { b } else { a };
            let gone = if keep == a { b } else { a };
            cost.join(self, &c, plan, keep);
            self.pos[keep as usize] = c.to;
            self.weight[keep as usize] = self.weight[a as usize] + self.weight[b as usize];
            for t in core::mem::take(&mut self.vtris[gone as usize]) {
                if !self.alive[t as usize] {
                    continue;
                }
                let tri = &mut self.tris[t as usize];
                if tri.contains(&keep) {
                    self.alive[t as usize] = false;
                    live -= 1;
                } else {
                    tri.iter_mut().filter(|x| **x == gone).for_each(|x| *x = keep);
                    self.vtris[keep as usize].push(t);
                }
            }
            self.stamp[keep as usize] += 1;
            self.stamp[gone as usize] += 1;
            done.collapses += 1;
            done.error = done.error.max(err);
            let near = self.neighbors(keep);
            for v in [keep].into_iter().chain(near.iter().copied()) {
                let alive = &self.alive;
                self.vtris[v as usize].retain(|t| alive[*t as usize]);
            }
            for n in near {
                heap.extend(self.candidate(cost, keep.min(n), keep.max(n)));
            }
        }
        done.live = live;
        done
    }
}
