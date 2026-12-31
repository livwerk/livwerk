use crate::ray::Bvh;
use crate::sim::DT;
use crate::sim_soft::{gusts, held};
use engine_api::Value;
use engine_core_base::fm;
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, topo};
use std::collections::{BinaryHeap, HashMap};

const SUB: usize = 6;

pub struct Wall {
    pub bvh: Bvh,
    pub tris: Vec<[V3; 3]>,
    pub lo: V3,
    pub hi: V3,
    pub grip: f32,
}

impl Wall {
    pub fn new(tris: Vec<[V3; 3]>, grip: f32) -> Wall {
        let (lo, hi) = tris.iter().flatten().fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), p| (vmin(l, *p), vmax(h, *p)));
        Wall { bvh: Bvh::build(&tris), tris, lo, hi, grip }
    }
}

struct Touch {
    who: u32,
    wall: u32,
    at: V3,
    n: V3,
}

pub struct Sheet {
    pub id: String,
    class: Vec<u32>,
    pos: Vec<V3>,
    tris: Vec<[u32; 3]>,
    pins: Vec<(usize, V3)>,
    pull: Vec<(u32, u32, f32)>,
    fold: Vec<(u32, u32, f32)>,
    leash: Vec<(u32, u32, f32)>,
    stiff: f32,
    weight: f32,
    thick: f32,
    grip: f32,
    edge: f32,
}

pub fn far(n: usize, edges: &[(u32, u32, f32)], from: &[(usize, V3)]) -> Vec<(u32, u32, f32)> {
    let mut next: Vec<Vec<(u32, f32)>> = vec![Vec::new(); n];
    edges.iter().for_each(|(a, b, l)| { next[*a as usize].push((*b, *l)); next[*b as usize].push((*a, *l)); });
    let mut best = vec![(f32::INFINITY, 0u32); n];
    let mut heap: BinaryHeap<(std::cmp::Reverse<u64>, u32)> = BinaryHeap::new();
    for (i, _) in from {
        best[*i] = (0.0, *i as u32);
        heap.push((std::cmp::Reverse(0), *i as u32));
    }
    while let Some((std::cmp::Reverse(d), i)) = heap.pop() {
        let d = d as f32 * 1e-6;
        if d > best[i as usize].0 + 2e-6 {
            continue;
        }
        for (j, l) in &next[i as usize] {
            if best[i as usize].0 + l < best[*j as usize].0 - 1e-6 {
                best[*j as usize] = (best[i as usize].0 + l, best[i as usize].1);
                heap.push((std::cmp::Reverse((best[*j as usize].0 * 1e6) as u64), *j));
            }
        }
    }
    best.iter().enumerate().filter(|(_, b)| b.0.is_finite() && b.0 > 0.0).map(|(i, b)| (i as u32, b.1, b.0 * 1.01)).collect()
}

impl Sheet {
    pub fn new(id: &str, m: &Mesh, c: &Value) -> Sheet {
        let w = topo::weld(&m.pos, 1e-6);
        let pos: Vec<V3> = w.rep.iter().map(|r| m.pos[*r as usize]).collect();
        let tris: Vec<[u32; 3]> = m.idx.chunks_exact(3).map(|t| [0, 1, 2].map(|k| w.class[t[k] as usize])).filter(|t| t[0] != t[1] && t[1] != t[2] && t[0] != t[2]).collect();
        let mut sides: HashMap<(u32, u32), Vec<u32>> = HashMap::new();
        for t in &tris {
            (0..3).for_each(|k| sides.entry((t[k].min(t[(k + 1) % 3]), t[k].max(t[(k + 1) % 3]))).or_default().push(t[(k + 2) % 3]));
        }
        let mut keys: Vec<(u32, u32)> = sides.keys().copied().collect();
        keys.sort_unstable();
        let gap = |a: u32, b: u32| dist(pos[a as usize], pos[b as usize]);
        let mut pull: Vec<(u32, u32, f32)> = keys.iter().map(|(a, b)| (*a, *b, gap(*a, *b))).collect();
        let fold: Vec<(u32, u32, f32)> = keys.iter().filter_map(|k| match sides[k][..] { [c, d] if c != d => Some((c, d, gap(c, d))), _ => None }).collect();
        pull.sort_by_key(|e| crate::tnoise::h01(e.0 as i32, e.1 as i32, 3, 9).to_bits());
        let edge = pull.iter().map(|e| e.2).sum::<f32>() / pull.len().max(1) as f32;
        let pins = held(&pos, &c["hold"]);
        let leash = far(pos.len(), &pull, &pins);
        let heavy = crate::args::f(c, "heavy", 1.0).max(0.01);
        Sheet { id: id.into(), class: w.class, pull, fold, leash, pins, stiff: crate::args::f(c, "stiff", 0.3).clamp(0.0, 1.0), weight: 0.22 * heavy, thick: crate::args::f(c, "thick", 0.0).max(edge * 0.12).max(0.0015), grip: crate::args::f(c, "grip", 0.5), edge, pos, tris }
    }

    fn touches(&self, x: &[V3], walls: &[Wall], at: &[Xf]) -> Vec<Touch> {
        let reach = self.thick + self.edge * 0.6 + 0.01;
        let mut out = Vec::new();
        for (k, w) in walls.iter().enumerate() {
            let Some(back) = at[k].inverse() else { continue };
            let feel = |p: V3| {
                let q = back.point(p);
                if (0..3).any(|a| q[a] < w.lo[a] - reach || q[a] > w.hi[a] + reach) {
                    return None;
                }
                let (t, c, _) = w.bvh.nearest(q, reach * 3.0)?;
                let tri = w.tris[t as usize];
                let n = norm_or(cross(sub(tri[1], tri[0]), sub(tri[2], tri[0])), Y);
                let away = sub(q, c);
                let (l, s) = (len(away), dot(away, n));
                (s <= reach).then(|| (c, if s > 0.0 && l > self.thick * 0.3 { mul(away, 1.0 / l) } else { n }))
            };
            let own: Vec<Option<(V3, V3)>> = x.iter().map(|p| feel(*p)).collect();
            out.extend(own.iter().enumerate().filter_map(|(i, t)| t.map(|(at, n)| Touch { who: i as u32, wall: k as u32, at, n })));
            for (e, (a, b, _)) in self.pull.iter().enumerate() {
                let (a, b) = (*a as usize, *b as usize);
                if let (Some(p), Some(q)) = (own[a], own[b])
                    && dot(p.1, q.1) < 0.96
                    && let Some((at, n)) = feel(mul(add(x[a], x[b]), 0.5))
                {
                    out.push(Touch { who: (x.len() + e) as u32, wall: k as u32, at, n });
                }
            }
        }
        out
    }

    fn crowd(&self, x: &mut [V3], fixed: &[bool]) {
        let gap = self.edge * 0.72;
        let key = |p: V3| p.map(|c| (c / gap).floor() as i32);
        let mut grid: HashMap<[i32; 3], Vec<u32>> = HashMap::with_capacity(x.len());
        x.iter().enumerate().for_each(|(i, p)| grid.entry(key(*p)).or_default().push(i as u32));
        for i in 0..x.len() {
            let c = key(x[i]);
            for d in 0..27 {
                let cell = [c[0] + d % 3 - 1, c[1] + d / 3 % 3 - 1, c[2] + d / 9 - 1];
                for j in grid.get(&cell).into_iter().flatten().map(|j| *j as usize).filter(|j| *j > i) {
                    let v = sub(x[j], x[i]);
                    let l = len(v);
                    if l < 1e-9 || l >= gap || dist(self.pos[i], self.pos[j]) < gap * 1.5 {
                        continue;
                    }
                    let k = mul(v, (gap - l) / l * 0.4);
                    if !fixed[i] {
                        x[i] = sub(x[i], k);
                    }
                    if !fixed[j] {
                        x[j] = add(x[j], k);
                    }
                }
            }
        }
    }

    pub fn run(&self, frames: usize, every: usize, walls: &[Wall], where_: &dyn Fn(f32) -> Vec<Xf>, own: &dyn Fn(f32) -> Xf, ground: Option<f32>, wind: V3, gust: f32) -> Vec<Vec<V3>> {
        let n = self.pos.len();
        let mut x = self.pos.clone();
        let mut v = vec![[0f32; 3]; n];
        let mut fixed = vec![false; n];
        self.pins.iter().for_each(|(i, _)| fixed[*i] = true);
        let h = DT / SUB as f32;
        let area: f32 = self.tris.iter().map(|t| len(cross(sub(self.pos[t[1] as usize], self.pos[t[0] as usize]), sub(self.pos[t[2] as usize], self.pos[t[0] as usize]))) * 0.5).sum();
        let mass = self.weight * area / n.max(1) as f32;
        let bend = 0.002 + 0.25 * self.stiff * self.stiff;
        let mut out = Vec::with_capacity(frames);
        let solve = |x: &mut [V3], l: &[(u32, u32, f32)], k: f32| {
            for (a, b, rest) in l {
                let (a, b) = (*a as usize, *b as usize);
                let (wa, wb) = match (fixed[a], fixed[b]) { (true, true) => continue, (true, false) => (0.0, 1.0), (false, true) => (1.0, 0.0), _ => (0.5, 0.5) };
                let d = sub(x[b], x[a]);
                let len = fm::sqrtf(dot(d, d));
                if len > 1e-12 {
                    let c = (len - rest) / len * k;
                    x[a] = madd(x[a], d, c * wa);
                    x[b] = madd(x[b], d, -c * wb);
                }
            }
        };
        let mut t = 0f32;
        for f in 0..frames {
            out.push(self.class.iter().map(|k| x[*k as usize]).collect());
            if f + 1 == frames {
                break;
            }
            for _ in 0..every {
                let (at, next, me) = (where_(t), where_(t + DT), own(t + DT));
                let hits = self.touches(&x, walls, &next);
                let push = gusts(&x, &v, &self.tris, wind, gust, t, h / mass);
                for s in 0..SUB {
                    let u = (s + 1) as f32 / SUB as f32;
                    let prev = x.clone();
                    for i in 0..n {
                        if !fixed[i] {
                            v[i] = add(v[i], push[i]);
                            v[i][1] -= 9.81 * h;
                            let l = len(v[i]);
                            if l > 25.0 {
                                v[i] = mul(v[i], 25.0 / l);
                            }
                            x[i] = madd(x[i], v[i], h);
                        }
                    }
                    self.pins.iter().for_each(|(i, p)| x[*i] = lerp(x[*i], me.point(*p), 1.0 / (SUB - s) as f32));
                    solve(&mut x, &self.pull, 1.0);
                    solve(&mut x, &self.fold, bend);
                    for (i, p, most) in &self.leash {
                        let d = sub(x[*i as usize], x[*p as usize]);
                        let l = len(d);
                        if l > *most {
                            x[*i as usize] = madd(x[*p as usize], d, most / l);
                        }
                    }
                    for c in &hits {
                        let i = c.who as usize;
                        let (a, b) = (&at[c.wall as usize], &next[c.wall as usize]);
                        let q = lerp(a.point(c.at), b.point(c.at), u);
                        let nn = norm_or(b.dir(c.n), Y);
                        if i >= n {
                            let ends = [self.pull[i - n].0 as usize, self.pull[i - n].1 as usize];
                            let deep = self.thick * 0.6 - dot(sub(mul(add(x[ends[0]], x[ends[1]]), 0.5), q), nn);
                            ends.iter().filter(|k| deep > 0.0 && !fixed[**k]).for_each(|k| x[*k] = madd(x[*k], nn, deep));
                            continue;
                        }
                        if fixed[i] {
                            continue;
                        }
                        let deep = self.thick - dot(sub(x[i], q), nn);
                        if deep > 0.0 {
                            x[i] = madd(x[i], nn, deep);
                            let ride = mul(sub(b.point(c.at), a.point(c.at)), 1.0 / SUB as f32);
                            let slip = sub(sub(x[i], prev[i]), ride);
                            let side = sub(slip, mul(nn, dot(slip, nn)));
                            let l = len(side);
                            let most = (self.grip * walls[c.wall as usize].grip * 1.4).min(1.0) * deep.max(1e-5) * 3.0;
                            if l > 1e-9 {
                                x[i] = madd(x[i], side, -(most / l).min(1.0));
                            }
                        }
                    }
                    if let Some(g) = ground {
                        for i in 0..n {
                            if !fixed[i] && x[i][1] < g + self.thick {
                                x[i] = [lerp(x[i], prev[i], 0.6)[0], g + self.thick, lerp(x[i], prev[i], 0.6)[2]];
                            }
                        }
                    }
                    if s == SUB - 1 {
                        self.crowd(&mut x, &fixed);
                    }
                    for i in 0..n {
                        v[i] = mul(sub(x[i], prev[i]), (1.0 - 0.6 * h) / h);
                    }
                }
                t += DT;
            }
        }
        out
    }
}
