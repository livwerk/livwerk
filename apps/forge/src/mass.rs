use crate::solid::{Memo, Put, Solid, joined, mark};
use crate::stage::Obj;
use engine_core_mesh::topo;
use engine_core_mesh::v::*;
use engine_core_trace::bvh::Bvh as Tree;
use std::sync::{Arc, OnceLock};

pub struct Body {
    pub puts: Vec<Put>,
    pub name: Vec<u32>,
    pub names: Vec<String>,
    tree: Tree,
    open: Vec<(u32, usize)>,
    single: bool,
    pub lo: V3,
    pub hi: V3,
    pub key: u128,
    size: OnceLock<f64>,
}

pub static BODIES: Memo<Arc<Body>> = Memo::new();
static WHOLE: Memo<(Arc<Solid>, usize, bool)> = Memo::new();

pub fn trim() {
    BODIES.trim(3);
    WHOLE.trim(3);
}

fn whole(o: &Obj, from: usize, to: usize) -> (Arc<Solid>, usize, bool) {
    let key = mark(&o.mesh) ^ ((from as u128) << 40 | to as u128).wrapping_mul(0x9E37_79B9_7F4A_7C15_A076_1D64_78BD_642F);
    WHOLE.of(key, || {
        let w = joined(&o.mesh.pos);
        let s = topo::edge_stats(&topo::halves(&o.mesh.idx[from * 3..to * 3], &w.class));
        let one = topo::components(&o.mesh.idx[from * 3..to * 3], &w.class, w.n).1 == 1;
        (Arc::new(Solid::new(key, (from..to).map(|t| o.mesh.tri_pos(t)).collect(), (from as u32..to as u32).collect(), s.boundary == 0)), s.boundary, one)
    })
}

impl Body {
    pub fn new(key: u128, list: Vec<(Obj, (Vec<(String, u32)>, Vec<String>))>) -> Body {
        let (mut plan, mut names, mut open, mut single) = (Vec::new(), Vec::<String>::new(), Vec::new(), true);
        for (o, (spans, called)) in &list {
            let all = [(String::new(), o.mesh.nt() as u32)];
            let cuts: &[(String, u32)] = if spans.last().is_some_and(|x| x.1 as usize == o.mesh.nt()) { spans } else { &all };
            let solids: Vec<_> = (0..cuts.len()).map(|i| whole(o, if i == 0 { 0 } else { cuts[i - 1].1 as usize }, cuts[i].1 as usize)).collect();
            for (n, x) in o.places().iter().enumerate() {
                for (i, (s, bad, one)) in solids.iter().enumerate() {
                    let label = called.get(n * cuts.len() + i).cloned().unwrap_or_default();
                    let at = names.iter().position(|x| *x == label).unwrap_or_else(|| { names.push(label); names.len() - 1 }) as u32;
                    if *bad > 0 && !open.iter().any(|o: &(u32, usize)| o.0 == at) {
                        open.push((at, *bad));
                    }
                    single &= one;
                    if !s.tris.is_empty() {
                        plan.push((s.clone(), *x, at));
                    }
                }
            }
        }
        let puts = crate::par::rows(plan.len() as u32, &|i| Put::new(&plan[i as usize].0, plan[i as usize].1));
        let (lo, hi) = puts.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(a, b), p| (vmin(a, p.lo), vmax(b, p.hi)));
        let tree = Tree::build(&puts.iter().map(|p| (p.lo, p.hi)).collect::<Vec<_>>());
        Body { puts, name: plan.iter().map(|p| p.2).collect(), names, tree, open, single, lo, hi, key, size: OnceLock::new() }
    }

    pub fn cast(&self, o: V3, d: V3, tmax: f32) -> Option<(f32, V3, u32)> {
        let mut best = None;
        self.tree.walk_from(o, engine_core_trace::bvh::recip(d), 0.0, tmax, |i, far| {
            let h = self.puts[i as usize].hit(o, d, 0.0, far)?;
            best = Some((h.0, h.1, i));
            Some(h.0)
        });
        best
    }

    pub fn nearest(&self, p: V3, most: f32) -> Option<(f32, V3, V3, u32)> {
        self.near(p, most).map(|h| (h.0, h.1, h.2, h.3))
    }

    pub fn near(&self, p: V3, most: f32) -> Option<(f32, V3, V3, u32, u32)> {
        let mut best: Option<(f32, V3, V3, u32, u32)> = None;
        let gap = |i: u32| { let n = &self.tree.nodes[i as usize]; len([0, 1, 2].map(|k| (n.lo[k] - p[k]).max(p[k] - n.hi[k]).max(0.0))) };
        let mut todo = vec![(0u32, gap(0))];
        while let Some((i, far)) = todo.pop() {
            let most = best.map_or(most, |b| b.0);
            if far > most || self.tree.items.is_empty() {
                continue;
            }
            let n = &self.tree.nodes[i as usize];
            if n.n == 0 {
                let (a, b) = ((n.a, gap(n.a)), (n.a + 1, gap(n.a + 1)));
                todo.extend(if a.1 < b.1 { [b, a] } else { [a, b] });
                continue;
            }
            for k in n.a..n.a + n.n {
                let j = self.tree.items[k as usize];
                let q = &self.puts[j as usize];
                let most = best.map_or(most, |b| b.0);
                if let Some((t, at, _)) = q.s.bvh().nearest(q.inv.point(p), most / q.k * 1.000_01) {
                    let at = q.x.point(at);
                    let d = dist(at, p);
                    if best.is_none_or(|b| d < b.0) {
                        let [a, b, c] = q.s.tris[t as usize];
                        best = Some((d, at, norm_or(q.x.dir(cross(sub(b, a), sub(c, a))), Y), j, t));
                    }
                }
            }
        }
        best
    }

    pub fn deep(&self, p: V3, skip: Option<u32>) -> i32 {
        let mut n = 0;
        let mut stack = vec![0u32];
        while let Some(i) = stack.pop().filter(|_| !self.tree.items.is_empty()) {
            let q = &self.tree.nodes[i as usize];
            if (0..3).any(|k| p[k] < q.lo[k] || p[k] > q.hi[k]) {
                continue;
            }
            if q.n == 0 {
                stack.extend([q.a, q.a + 1]);
                continue;
            }
            for k in q.a..q.a + q.n {
                let j = self.tree.items[k as usize];
                let o = &self.puts[j as usize];
                if o.s.closed && Some(j) != skip && (0..3).all(|k| p[k] >= o.lo[k] && p[k] <= o.hi[k]) {
                    n += wraps(&o.s, o.inv.point(p));
                }
            }
        }
        n
    }

    pub fn bare(&self) -> Option<String> {
        let (n, many) = self.open.first()?;
        let name = Some(self.names[*n as usize].as_str()).filter(|n| !n.is_empty()).unwrap_or("the part");
        Some(format!("{name} is not closed ({many} edges with a single face{})", if self.open.len() > 1 { format!(", {} such parts", self.open.len()) } else { String::new() }))
    }

    pub fn volume(&self) -> f64 {
        *self.size.get_or_init(|| {
            let apart = (0..self.puts.len()).all(|i| (0..i).all(|j| self.puts[i].apart(&self.puts[j], 0.0)));
            if apart && self.single {
                return self.puts.iter().map(|p| p.s.vol.abs() as f64 * (p.k as f64).powi(3)).sum();
            }
            const N: usize = 160;
            let e = sub(self.hi, self.lo);
            let u = (0..3).max_by(|a, b| e[*a].total_cmp(&e[*b])).unwrap_or(1);
            let (v, w) = ((u + 1) % 3, (u + 2) % 3);
            let rows = crate::par::rows(N as u32, &|a| (0..N).map(|b| {
                let mut o = self.lo;
                o[u] -= 1.0;
                o[v] += e[v] * (a as f32 + 0.5) / N as f32;
                o[w] += e[w] * (b as f32 + 0.5) / N as f32;
                let mut d = [0.0; 3];
                d[u] = 1.0;
                let mut hits: Vec<(f32, i32)> = Vec::new();
                for p in &self.puts {
                    if o[v] < p.lo[v] || o[v] > p.hi[v] || o[w] < p.lo[w] || o[w] > p.hi[w] {
                        continue;
                    }
                    let (q, r, s) = (p.inv.point(o), p.inv.dir(d), p.s.vol.signum());
                    p.s.bvh().closest(q, r, 0.0, f32::INFINITY, &mut |t, _, _, far| {
                        let [a, b, c] = p.s.tris[t as usize];
                        hits.push((far, if dot(cross(sub(b, a), sub(c, a)), r) * s < 0.0 { 1 } else { -1 }));
                        false
                    });
                }
                hits.sort_by(|a, b| a.0.total_cmp(&b.0));
                let (mut inside, mut from, mut sum) = (0, 0.0, 0f64);
                for (t, s) in hits {
                    if inside == 0 && s > 0 {
                        from = t;
                    }
                    inside += s;
                    if inside == 0 && s < 0 {
                        sum += (t - from) as f64;
                    }
                }
                sum
            }).sum::<f64>());
            rows.into_iter().sum::<f64>() * (e[v] as f64 / N as f64) * (e[w] as f64 / N as f64)
        })
    }
}

fn wraps(s: &Solid, p: V3) -> i32 {
    let d = [0.577_35, 0.577_36, 0.577_34];
    let (mut n, sign) = (0, s.vol.signum());
    s.bvh().closest(p, d, 0.0, f32::INFINITY, &mut |t, _, _, _| {
        let [a, b, c] = s.tris[t as usize];
        n += if dot(cross(sub(b, a), sub(c, a)), d) * sign > 0.0 { 1 } else { -1 };
        false
    });
    n
}
