use engine_core_mesh::v::*;
use engine_core_mesh::Mesh;
use meshopt::{SimplifyOptions, SimplifyVertex, VertexDataAdapter};
use std::collections::HashMap;

pub const CREASE: f32 = 42.0;

#[derive(Clone, Default)]
pub struct Core {
    pub pos: Vec<V3>,
    pub nrm: Vec<V3>,
    pub same: Vec<u32>,
    pub tris: Vec<[u32; 3]>,
    pub lock: Vec<bool>,
}

#[derive(Default)]
pub struct Weaver {
    pub core: Core,
    spots: HashMap<[i64; 3], u32>,
    verts: HashMap<u32, u32>,
    unit: f64,
    pub count: u32,
}

impl Weaver {
    pub fn new(unit: f32) -> Weaver {
        Weaver { unit: 1.0 / unit.max(1e-9) as f64, ..Default::default() }
    }

    pub fn spot(&mut self, p: V3) -> u32 {
        let n = self.spots.len() as u32;
        let at = *self.spots.entry(p.map(|x| (x as f64 * self.unit).round() as i64)).or_insert(n);
        self.count = self.count.max(at + 1);
        at
    }

    pub fn vert(&mut self, p: V3, n: V3) -> u32 {
        let s = self.spot(p);
        self.on(s, p, n)
    }

    pub fn on(&mut self, s: u32, p: V3, n: V3) -> u32 {
        let c = &mut self.core;
        *self.verts.entry(s).or_insert_with(|| {
            c.pos.push(p);
            c.nrm.push(n);
            c.same.push(s);
            c.lock.push(false);
            c.pos.len() as u32 - 1
        })
    }

    pub fn face(&mut self, t: [u32; 3]) {
        let s = t.map(|v| self.core.same[v as usize]);
        if s[0] != s[1] && s[1] != s[2] && s[0] != s[2] {
            self.core.tris.push(t);
        }
    }
}

pub fn size(m: &Mesh) -> f32 {
    let (lo, hi) = m.bounds();
    dist(lo, hi).max(1e-6)
}

pub fn core(m: &Mesh) -> Core {
    let mut w = Weaver::new(size(m) * 2e-7);
    for t in 0..m.nt() {
        let q = m.tri(t).map(|i| w.vert(m.pos[i], m.nrm[i]));
        w.face(q);
    }
    w.core
}

impl Core {
    pub fn melt(&self, e: f32) -> Vec<[u32; 3]> {
        let flat: Vec<u32> = self.tris.iter().flatten().copied().collect();
        let points: Vec<f32> = self.pos.iter().flatten().copied().collect();
        let (lo, hi) = self.pos.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), p| (vmin(l, *p), vmax(h, *p)));
        let wide = (0..3).map(|k| hi[k] - lo[k]).fold(1e-9, f32::max);
        let attrs: Vec<f32> = self.nrm.iter().flatten().copied().collect();
        let guard: Vec<SimplifyVertex> = self.lock.iter().map(|l| if *l { SimplifyVertex::Lock } else { SimplifyVertex::None }).collect();
        let Ok(adapter) = VertexDataAdapter::new(meshopt::typed_to_bytes(&points), 12, 0) else { return self.tris.clone() };
        let k = (e / wide * 0.08).min(0.01);
        let got = meshopt::simplify_with_attributes_and_locks(&flat, &adapter, &attrs, &[k; 3], 12, &guard, 0, e / wide, SimplifyOptions::Prune, None);
        let mut out: Vec<[u32; 3]> = got.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).filter(|t| { let s = t.map(|v| self.same[v as usize]); s[0] != s[1] && s[1] != s[2] && s[0] != s[2] }).collect();
        self.untwist(&mut out);
        out
    }

    fn untwist(&self, tris: &mut [[u32; 3]]) {
        let p = |v: u32| self.pos[v as usize];
        let face = |t: [u32; 3]| cross(sub(p(t[1]), p(t[0])), sub(p(t[2]), p(t[0])));
        let up = |t: [u32; 3]| dot(norm_or(face(t), [0.0; 3]), norm_or(t.iter().fold([0.0; 3], |s, v| add(s, self.nrm[*v as usize])), Y));
        for _ in 0..3 {
            let bad: Vec<usize> = (0..tris.len()).filter(|t| up(tris[*t]) < 0.5).collect();
            if bad.is_empty() {
                return;
            }
            let mut edges: HashMap<(u32, u32), usize> = HashMap::new();
            for (t, q) in tris.iter().enumerate() {
                let s = q.map(|v| self.same[v as usize]);
                (0..3).for_each(|k| { edges.insert((s[k], s[(k + 1) % 3]), t); });
            }
            let mut moved = vec![false; tris.len()];
            for t in bad {
                let q = tris[t];
                let long = |k: usize| dist(p(q[k]), p(q[(k + 1) % 3]));
                let k = (0..3).max_by(|a, b| long(*a).total_cmp(&long(*b))).unwrap_or(0);
                let (a, b, c) = (q[k], q[(k + 1) % 3], q[(k + 2) % 3]);
                if len(face(q)) > long(k) * long(k) * 0.25 {
                    continue;
                }
                let Some(o) = edges.get(&(self.same[b as usize], self.same[a as usize])).copied().filter(|o| !moved[*o] && !moved[t] && *o != t) else { continue };
                let Some(d) = tris[o].into_iter().find(|v| ![self.same[a as usize], self.same[b as usize]].contains(&self.same[*v as usize])) else { continue };
                if edges.contains_key(&(self.same[c as usize], self.same[d as usize])) || edges.contains_key(&(self.same[d as usize], self.same[c as usize])) {
                    continue;
                }
                let (x, y) = ([a, d, c], [d, b, c]);
                if up(x).min(up(y)) > up(q).min(up(tris[o])) {
                    (tris[t], tris[o], moved[t], moved[o]) = (x, y, true, true);
                }
            }
        }
    }

    pub fn mesh(&self, tris: &[[u32; 3]]) -> Mesh {
        let mut m = Mesh::new();
        let k = m.mat("");
        let mut at: HashMap<u32, u32> = HashMap::new();
        for t in tris {
            let q = t.map(|v| *at.entry(self.same[v as usize]).or_insert_with(|| m.push(self.pos[v as usize], self.nrm[v as usize], [0.0; 2], [255; 4])));
            m.push_tri(q[0], q[1], q[2], k);
        }
        m
    }
}
