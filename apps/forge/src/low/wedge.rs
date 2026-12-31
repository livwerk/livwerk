use super::Low;
use super::melt::{self, Core, Weaver};
use super::grid::slices;
use super::ring::thinned;
use super::seam::{self, Truth};
use super::spin::{Axis, flip};
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;
use std::collections::{HashMap, HashSet};
use std::f32::consts::TAU;

pub struct Wedge {
    core: Core,
    chains: [Vec<Vec<u32>>; 2],
    turn: Xf,
    pub copies: Vec<Xf>,
    mirror: bool,
    pub tol: f32,
}

type Corner = (V3, V3, u8);

fn side(p: &[Corner], at: V3, n: V3, bit: u8, eps: f32) -> Vec<Corner> {
    let d: Vec<f32> = p.iter().map(|c| { let x = dot(sub(c.0, at), n); if x.abs() < eps { 0.0 } else { x } }).collect();
    let mut out: Vec<Corner> = Vec::with_capacity(p.len() + 1);
    for i in 0..p.len() {
        let j = (i + 1) % p.len();
        if d[i] >= 0.0 {
            out.push(if d[i] == 0.0 { (p[i].0, p[i].1, p[i].2 | bit) } else { p[i] });
        }
        if d[i] * d[j] < 0.0 {
            let (a, b, x, y) = if key(p[i].0) < key(p[j].0) { (p[i], p[j], d[i], d[j]) } else { (p[j], p[i], d[j], d[i]) };
            let t = x / (x - y);
            out.push((lerp(a.0, b.0, t), norm_or(lerp(a.1, b.1, t), a.1), a.2 & b.2 | bit));
        }
    }
    if out.iter().all(|c| c.2 & bit != 0) { Vec::new() } else { out }
}

fn key(p: V3) -> [u32; 3] {
    p.map(|x| (x + 0.0).to_bits())
}

fn clipped(m: &Mesh, planes: &[(V3, V3)]) -> (Weaver, HashMap<u32, u8>) {
    let size = melt::size(m);
    let mut w = Weaver::new(size * 2e-7);
    let mut flags: HashMap<u32, u8> = HashMap::new();
    for t in 0..m.nt() {
        let mut p: Vec<Corner> = m.tri(t).iter().map(|i| (m.pos[*i], m.nrm[*i], 0)).collect();
        for (k, (at, n)) in planes.iter().enumerate() {
            if !p.is_empty() {
                p = side(&p, *at, *n, 1 << k, size * 1e-7);
            }
        }
        if p.len() < 3 {
            continue;
        }
        let ids: Vec<u32> = p.iter().map(|c| { let v = w.vert(c.0, c.1); *flags.entry(w.core.same[v as usize]).or_default() |= c.2; v }).collect();
        (1..ids.len() - 1).for_each(|k| w.face([ids[0], ids[k], ids[k + 1]]));
    }
    (w, flags)
}

fn chains(c: &Core, flags: &HashMap<u32, u8>, bit: u8) -> Vec<Vec<u32>> {
    let mut edges: HashMap<(u32, u32), i32> = HashMap::new();
    let on = |v: u32| flags.get(&v).is_some_and(|f| f & bit != 0);
    for t in &c.tris {
        let s = t.map(|v| c.same[v as usize]);
        for k in 0..3 {
            let (a, b) = (s[k], s[(k + 1) % 3]);
            if on(a) && on(b) {
                *edges.entry((a, b)).or_default() += 1;
            }
        }
    }
    let mut next: HashMap<u32, Vec<u32>> = HashMap::new();
    let mut open: Vec<(u32, u32)> = edges.iter().filter(|(e, n)| **n > edges.get(&(e.1, e.0)).copied().unwrap_or(0)).map(|x| *x.0).collect();
    open.sort_unstable();
    open.iter().for_each(|(a, b)| next.entry(*a).or_default().push(*b));
    let ends: HashSet<u32> = open.iter().map(|e| e.1).collect();
    open.sort_by_key(|e| ends.contains(&e.0));
    let mut out = Vec::new();
    for (a, _) in &open {
        let mut l = vec![*a];
        let mut now = *a;
        while let Some(b) = next.get_mut(&now).and_then(|l| l.pop()) {
            if b == *a {
                break;
            }
            l.push(b);
            now = b;
        }
        if l.len() > 2 {
            out.push(l);
        }
    }
    out
}

impl Wedge {
    pub fn fold(m: &Mesh, x: &Axis, n: usize, tol: f32) -> Wedge {
        let step = TAU / n as f32;
        let cuts = slices(m, x);
        let k = cuts.len();
        let heavy: Vec<f32> = cuts.iter().map(|c| c.iter().map(|(s, _, _)| (s[0][0] - s[1][0]).hypot(s[0][1] - s[1][1])).sum()).collect();
        let span = (k / n).max(1);
        let cost = |i: usize| (0..n).map(|j| heavy[(i + j * k / n) % k]).sum::<f32>();
        let best = (0..span).min_by(|a, b| cost(*a).total_cmp(&cost(*b))).unwrap_or(0);
        let from = (0..n).map(|j| (best as f32 + 0.5) / k as f32 * TAU + j as f32 * step).min_by(|a, b| {
            let off = |f: f32| (heavy[((f / TAU).rem_euclid(1.0) * k as f32) as usize % k] - cost(best) / n as f32).abs();
            off(*a).total_cmp(&off(*b))
        }).unwrap_or(0.0);
        let normal = |a: f32| cross(x.dir, x.out(a));
        let planes = [(x.at, normal(from)), (x.at, mul(normal(from + step), -1.0))];
        let (w, flags) = clipped(m, &planes);
        let chains = [chains(&w.core, &flags, 1), chains(&w.core, &flags, 2)];
        Wedge { core: w.core, chains, turn: x.turn(step), copies: (0..n).map(|j| x.turn(j as f32 * step)).collect(), mirror: false, tol }
    }

    pub fn halves(m: &Mesh, at: V3, n: V3, tol: f32) -> Wedge {
        let (w, flags) = clipped(m, &[(at, n)]);
        let one = chains(&w.core, &flags, 1);
        let x = flip(at, n);
        Wedge { core: w.core, chains: [one, Vec::new()], turn: x, copies: vec![Xf::ID, x], mirror: true, tol }
    }

    fn first(&self, spot: &HashMap<u32, V3>, e: f32) -> Vec<Vec<V3>> {
        self.chains[0].iter().map(|l| {
            let p: Vec<V3> = l.iter().map(|v| spot[v]).collect();
            let (u, v) = plane(&p);
            let flat: Vec<V2> = p.iter().map(|q| [dot(*q, u), dot(*q, v)]).collect();
            thinned(&flat, e).into_iter().map(|i| p[i]).collect()
        }).collect()
    }

    pub fn build(&self, e: f32, truth: Option<&Truth>) -> Low {
        let spot: HashMap<u32, V3> = self.core.same.iter().zip(&self.core.pos).map(|(s, p)| (*s, *p)).collect();
        let kept = self.first(&spot, e * 0.6);
        let mut c = self.core.clone();
        let mut to: HashMap<u32, V3> = HashMap::new();
        for (l, k) in self.chains[0].iter().zip(&kept) {
            snap(&mut c, l, k, &spot, &mut to);
        }
        if !self.mirror {
            for k in &kept {
                let k: Vec<V3> = k.iter().map(|p| self.turn.point(*p)).collect();
                let near = |l: &Vec<u32>| k.iter().map(|p| l.iter().map(|v| dist(spot[v], *p)).fold(f32::MAX, f32::min)).sum::<f32>();
                if let Some(l) = self.chains[1].iter().min_by(|a, b| near(a).total_cmp(&near(b))) {
                    snap(&mut c, l, &k, &spot, &mut to);
                }
            }
        }
        let tight = tied(&c, &to);
        let low = tight.mesh(&tight.melt(e));
        let near: Vec<Xf> = if self.mirror { self.copies.clone() } else { [Some(Xf::ID), Some(self.turn), self.turn.inverse()].into_iter().flatten().collect() };
        let mut out = Low::default();
        seam::sheet(&seam::finish(&low, &near, truth), &mut out, truth.is_none());
        out
    }
}

fn tied(c: &Core, to: &HashMap<u32, V3>) -> Core {
    let mut w = Weaver::new(melt::size(&c.mesh(&c.tris)) * 2e-7);
    let mut fixed: Vec<u32> = Vec::new();
    for t in &c.tris {
        let q = t.map(|v| {
            let (v, s) = (v as usize, c.same[v as usize]);
            match to.get(&s) {
                Some(p) => { let i = w.vert(*p, c.nrm[v]); fixed.push(i); i }
                None => w.vert(c.pos[v], c.nrm[v]),
            }
        });
        w.face(q);
    }
    fixed.iter().for_each(|i| w.core.lock[*i as usize] = true);
    w.core
}

pub fn rims(c: &Core) -> Vec<Vec<u32>> {
    let flags: HashMap<u32, u8> = c.same.iter().map(|s| (*s, 1)).collect();
    chains(c, &flags, 1)
}

pub fn fasten(c: &Core, rims: &[Vec<u32>], e: f32) -> Core {
    let spot: HashMap<u32, V3> = c.same.iter().zip(&c.pos).map(|(s, p)| (*s, *p)).collect();
    let (mut c, mut to) = (c.clone(), HashMap::new());
    for l in rims {
        let p: Vec<V3> = l.iter().map(|v| spot[v]).collect();
        let far = |i: usize| (0..p.len()).max_by(|a, b| dist(p[*a], p[i]).total_cmp(&dist(p[*b], p[i]))).unwrap_or(0);
        let (a, b) = { let a = far(0); (a, far(a)) };
        let mut on = vec![false; p.len()];
        (on[a], on[b]) = (true, true);
        let (a, b) = (a.min(b), a.max(b));
        thin(&p, a, b, e, &mut on);
        thin(&p, b, a + p.len(), e, &mut on);
        let kept: Vec<V3> = p.iter().zip(&on).filter(|x| *x.1).map(|x| *x.0).collect();
        snap(&mut c, l, &kept, &spot, &mut to);
    }
    tied(&c, &to)
}

fn thin(p: &[V3], a: usize, b: usize, e: f32, on: &mut [bool]) {
    let n = p.len();
    let (s, d) = (p[a % n], sub(p[b % n], p[a % n]));
    let far = (a + 1..b).map(|i| {
        let q = sub(p[i % n], s);
        (len(madd(q, d, -(dot(q, d) / dot(d, d).max(1e-20)).clamp(0.0, 1.0))), i)
    }).max_by(|x, y| x.0.total_cmp(&y.0));
    if let Some((_, i)) = far.filter(|f| f.0 > e) {
        on[i % n] = true;
        thin(p, a, i, e, on);
        thin(p, i, b, e, on);
    }
}

fn plane(p: &[V3]) -> (V3, V3) {
    let far = p.iter().copied().max_by(|a, b| dist(*a, p[0]).total_cmp(&dist(*b, p[0]))).unwrap_or(p[0]);
    let u = norm_or(sub(far, p[0]), X);
    let off = p.iter().map(|q| { let d = sub(*q, p[0]); madd(d, u, -dot(d, u)) }).max_by(|a, b| len(*a).total_cmp(&len(*b))).unwrap_or(Y);
    (u, norm_or(off, perp(u)))
}

fn snap(c: &mut Core, chain: &[u32], targets: &[V3], spot: &HashMap<u32, V3>, to: &mut HashMap<u32, V3>) {
    let n = chain.len();
    let p: Vec<V3> = chain.iter().map(|v| spot[v]).collect();
    let mut along = vec![0f32];
    (0..n).for_each(|i| along.push(along[i] + dist(p[i], p[(i + 1) % n])));
    let all = along[n].max(1e-12);
    let place = |q: V3| (0..n).map(|i| {
        let (a, b) = (p[i], p[(i + 1) % n]);
        let d = sub(b, a);
        let t = (dot(sub(q, a), d) / dot(d, d).max(1e-20)).clamp(0.0, 1.0);
        (dist(q, madd(a, d, t)), along[i] + t * len(d), i)
    }).min_by(|x, y| x.0.total_cmp(&y.0)).unwrap_or((0.0, 0.0, 0));
    let mut at: Vec<(f32, usize, V3)> = targets.iter().map(|q| { let (_, s, i) = place(*q); (s, i, *q) }).collect();
    at.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut splits: HashMap<(u32, u32), Vec<(f32, V3)>> = HashMap::new();
    for (s, i, q) in &at {
        if (s - along[*i]).min(along[*i + 1] - s) > all * 1e-6 {
            splits.entry((chain[*i], chain[(*i + 1) % n])).or_default().push((*s, *q));
        }
    }
    let mut more = c.same.iter().copied().max().unwrap_or(0) + 1;
    if !splits.is_empty() {
        let mut made = Vec::new();
        c.tris.retain(|t| {
            let s = t.map(|v| c.same[v as usize]);
            let Some(k) = (0..3).find(|k| splits.contains_key(&(s[*k], s[(k + 1) % 3]))) else { return true };
            made.push((*t, k, (s[k], s[(k + 1) % 3])));
            false
        });
        for (t, k, e) in made {
            let (a, b, z) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
            let mut last = a;
            for (_, q) in &splits[&e] {
                let n = norm_or(add(c.nrm[a as usize], c.nrm[b as usize]), Y);
                (c.pos.push(*q), c.nrm.push(n), c.same.push(more), c.lock.push(true));
                to.insert(more, *q);
                more += 1;
                let new = c.pos.len() as u32 - 1;
                c.tris.push([last, new, z]);
                last = new;
            }
            c.tris.push([last, b, z]);
        }
    }
    for (i, v) in chain.iter().enumerate() {
        let s = along[i];
        let round = |x: f32| { let d = (x - s).abs(); d.min(all - d) };
        if let Some(x) = at.iter().min_by(|a, b| round(a.0).total_cmp(&round(b.0))) {
            to.insert(*v, x.2);
        }
    }
}
