use crate::ray::Bvh;
use crate::sm::{Sm, key};
use crate::vox::FastMap;
use engine_core_base::fm;
use engine_core_mesh::v::*;

pub struct Opts {
    pub min: f32,
    pub max: f32,
    pub err: f32,
    pub iters: u32,
    pub crease: f32,
    pub limit: usize,
}

pub struct Ring {
    pub start: Vec<u32>,
    pub tri: Vec<u32>,
}

impl Ring {
    pub fn new(m: &Sm) -> Ring {
        let mut start = vec![0u32; m.pos.len() + 1];
        m.tris.iter().flatten().for_each(|v| start[*v as usize + 1] += 1);
        for v in 0..m.pos.len() {
            start[v + 1] += start[v];
        }
        let (mut fill, mut tri) = (start.clone(), vec![0u32; m.tris.len() * 3]);
        for (t, x) in m.tris.iter().enumerate() {
            for v in x {
                tri[fill[*v as usize] as usize] = t as u32;
                fill[*v as usize] += 1;
            }
        }
        Ring { start, tri }
    }
    pub fn of(&self, v: u32) -> &[u32] {
        &self.tri[self.start[v as usize] as usize..self.start[v as usize + 1] as usize]
    }
}

struct Feat {
    kind: Vec<u8>,
    edges: std::collections::HashSet<u64>,
}

fn features(m: &Sm, crease: f32) -> Feat {
    let mut e: Vec<(u64, u32)> = Vec::with_capacity(m.tris.len() * 3);
    for (t, x) in m.tris.iter().enumerate() {
        (0..3).for_each(|k| e.push((key(x[k], x[(k + 1) % 3]), t as u32)));
    }
    e.sort_unstable();
    let lim = fm::cosf(rad(crease));
    let mut f = Feat { kind: vec![0; m.pos.len()], edges: Default::default() };
    let mut i = 0;
    while i < e.len() {
        let mut j = i + 1;
        while j < e.len() && e[j].0 == e[i].0 {
            j += 1;
        }
        let (a, b) = ((e[i].0 >> 32) as usize, e[i].0 as u32 as usize);
        let sharp = j - i != 2 || {
            let (t0, t1) = (e[i].1 as usize, e[i + 1].1 as usize);
            m.mat[t0] != m.mat[t1] || dot(norm(m.face(t0)), norm(m.face(t1))) < lim
        };
        if sharp {
            f.edges.insert(e[i].0);
            f.kind[a] = f.kind[a].saturating_add(1);
            f.kind[b] = f.kind[b].saturating_add(1);
        }
        i = j;
    }
    f
}

fn sizes(m: &Sm, o: &Opts) -> Vec<f32> {
    if o.err <= 0.0 || o.min >= o.max {
        return vec![o.max; m.pos.len()];
    }
    let n = m.normals();
    let mut l = vec![o.max; m.pos.len()];
    for x in &m.tris {
        for k in 0..3 {
            let (a, b) = (x[k] as usize, x[(k + 1) % 3] as usize);
            let d = dist(m.pos[a], m.pos[b]).max(1e-12);
            let c = (len(sub(n[a], n[b])) / d).max(1e-9);
            let s = fm::sqrtf(8.0 * o.err / c).clamp(o.min, o.max);
            l[a] = l[a].min(s);
            l[b] = l[b].min(s);
        }
    }
    for _ in 0..6 {
        for x in &m.tris {
            for k in 0..3 {
                let (a, b) = (x[k] as usize, x[(k + 1) % 3] as usize);
                let d = dist(m.pos[a], m.pos[b]) * 0.5;
                l[a] = l[a].min(l[b] + d);
                l[b] = l[b].min(l[a] + d);
            }
        }
    }
    l
}

pub fn collapse(m: &mut Sm, l: &[f32], crease: f32) -> usize {
    let f = features(m, crease);
    let ring = Ring::new(m);
    let mut e: Vec<(f32, u32, u32)> = Vec::new();
    for x in &m.tris {
        for k in 0..3 {
            let (a, b) = (x[k], x[(k + 1) % 3]);
            if a < b || f.edges.contains(&key(a, b)) {
                let d = dist(m.pos[a as usize], m.pos[b as usize]);
                if d < 0.8 * l[a as usize].min(l[b as usize]) {
                    e.push((d, a.min(b), a.max(b)));
                }
            }
        }
    }
    e.sort_unstable_by(|x, y| x.0.total_cmp(&y.0).then((x.1, x.2).cmp(&(y.1, y.2))));
    let mut dirty = vec![false; m.pos.len()];
    let mut to: FastMap<u32, u32> = FastMap::default();
    let nbs = |m: &Sm, v: u32| -> Vec<u32> {
        let mut n: Vec<u32> = ring.of(v).iter().flat_map(|t| m.tris[*t as usize]).filter(|x| *x != v).collect();
        n.sort_unstable();
        n.dedup();
        n
    };
    for (_, a, b) in e {
        if dirty[a as usize] || dirty[b as usize] {
            continue;
        }
        let (ka, kb) = (f.kind[a as usize], f.kind[b as usize]);
        let along = f.edges.contains(&key(a, b));
        let (keep, gone, at) = match (ka, kb) {
            (0, 0) => (a, b, mul(add(m.pos[a as usize], m.pos[b as usize]), 0.5)),
            (_, 0) => (a, b, m.pos[a as usize]),
            (0, _) => (b, a, m.pos[b as usize]),
            (2, 2) if along => (a, b, mul(add(m.pos[a as usize], m.pos[b as usize]), 0.5)),
            (_, 2) if along => (a, b, m.pos[a as usize]),
            (2, _) if along => (b, a, m.pos[b as usize]),
            _ => continue,
        };
        let shared = ring.of(a).iter().filter(|t| m.tris[**t as usize].contains(&b)).count();
        let (na, nb) = (nbs(m, a), nbs(m, b));
        let common = na.iter().filter(|x| nb.binary_search(x).is_ok()).count();
        if common != shared || shared == 0 || shared > 2 || na.len() + nb.len() > 24 || na.len() + nb.len() < 7 + shared {
            continue;
        }
        let lim = 1.33 * l[a as usize].min(l[b as usize]);
        if na.iter().chain(&nb).any(|x| *x != a && *x != b && dist(m.pos[*x as usize], at) > lim) {
            continue;
        }
        let ok = [a, b].iter().all(|v| ring.of(*v).iter().all(|t| {
            let x = m.tris[*t as usize];
            if x.contains(&a) && x.contains(&b) {
                return true;
            }
            let p = x.map(|q| m.pos[q as usize]);
            let q = x.map(|q| if q == *v { at } else { m.pos[q as usize] });
            let (n0, n1) = (cross(sub(p[1], p[0]), sub(p[2], p[0])), cross(sub(q[1], q[0]), sub(q[2], q[0])));
            dot(n0, n1) > 0.5 * len(n0) * len(n1) && len(n1) > 0.0
        }));
        if !ok {
            continue;
        }
        na.iter().chain(&nb).for_each(|x| dirty[*x as usize] = true);
        (dirty[a as usize], dirty[b as usize]) = (true, true);
        m.pos[keep as usize] = at;
        m.mask[keep as usize] = (m.mask[a as usize] + m.mask[b as usize]) * 0.5;
        to.insert(gone, keep);
    }
    if to.is_empty() {
        return 0;
    }
    let mut mat = Vec::with_capacity(m.mat.len());
    let mut tris = Vec::with_capacity(m.tris.len());
    for (x, k) in m.tris.iter().zip(&m.mat) {
        let y = x.map(|v| to.get(&v).copied().unwrap_or(v));
        if y[0] != y[1] && y[1] != y[2] && y[0] != y[2] {
            tris.push(y);
            mat.push(*k);
        }
    }
    (m.tris, m.mat) = (tris, mat);
    to.len()
}

pub fn relax(m: &mut Sm, crease: f32, amount: f32, onto: Option<&Bvh>, reach: f32) {
    let f = features(m, crease);
    let ring = Ring::new(m);
    let chunk = 4096usize;
    let this = &*m;
    let pos = crate::par::rows(m.pos.len().div_ceil(chunk) as u32, &|r| {
        (r as usize * chunk..((r as usize + 1) * chunk).min(this.pos.len())).map(|v| {
            let p = this.pos[v];
            let l = ring.of(v as u32);
            if f.kind[v] > 0 || l.is_empty() {
                return p;
            }
            let (mut c, mut w, mut n) = ([0f32; 3], 0f32, [0f32; 3]);
            for t in l {
                let q = this.tris[*t as usize].map(|x| this.pos[x as usize]);
                let g = cross(sub(q[1], q[0]), sub(q[2], q[0]));
                let a = len(g);
                c = madd(c, add(add(q[0], q[1]), q[2]), a / 3.0);
                w += a;
                n = add(n, g);
            }
            if w <= 0.0 {
                return p;
            }
            let (n, e) = (norm_or(n, Y), sub(mul(c, 1.0 / w), p));
            let q = madd(p, sub(e, mul(n, dot(e, n))), amount);
            onto.and_then(|b| b.nearest(q, reach)).map_or(q, |x| x.1)
        }).collect::<Vec<_>>()
    });
    m.pos = pos.into_iter().flatten().collect();
}

pub fn remesh(m: &mut Sm, o: &Opts, only: Option<&(dyn Fn(V3) -> bool + Sync)>) {
    let soup: Vec<[V3; 3]> = m.tris.iter().map(|t| t.map(|v| m.pos[v as usize])).collect();
    let onto = Bvh::build(&soup);
    let on = |p: V3| only.is_none_or(|f| f(p));
    for it in 0..o.iters {
        for _ in 0..if it == 0 { 24 } else { 3 } {
            let l = sizes(m, o);
            let n = m.split(&|m, _, a, b| dist(m.pos[a as usize], m.pos[b as usize]) > 1.34 * l[a as usize].min(l[b as usize]), &|m, t| only.is_none() || on(m.pos[m.tris[t][0] as usize]), o.limit);
            if n == 0 {
                break;
            }
            let all: Vec<u32> = (0..m.tris.len() as u32).collect();
            m.flips(&all, o.crease.min(30.0));
        }
        for _ in 0..3 {
            let mut l = sizes(m, o);
            if only.is_some() {
                l.iter_mut().zip(&m.pos).filter(|(_, p)| !on(**p)).for_each(|(l, _)| *l = 0.0);
            }
            if collapse(m, &l, o.crease) == 0 {
                break;
            }
            m.finish();
        }
        let all: Vec<u32> = (0..m.tris.len() as u32).collect();
        m.flips(&all, o.crease.min(30.0));
        relax(m, o.crease, 0.7, Some(&onto), o.max * 4.0);
    }
    m.finish();
}
