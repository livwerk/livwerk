use crate::vox::FastMap;
use engine_core_mesh::chan::Attr;
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, normals, topo};

pub const MASK: &str = "_MASK";

#[derive(Clone, Default)]
pub struct Sm {
    pub pos: Vec<V3>,
    pub tris: Vec<[u32; 3]>,
    pub mat: Vec<u16>,
    pub mask: Vec<f32>,
    pub col: Vec<[u8; 4]>,
    pub mats: Vec<String>,
}

pub fn key(a: u32, b: u32) -> u64 {
    (a.min(b) as u64) << 32 | a.max(b) as u64
}

impl Sm {
    pub fn new(m: &Mesh, xf: Xf) -> Sm {
        let w = topo::weld(&m.pos, 0.0);
        let mask = m.attr(MASK).map(|i| &m.attrs[i].vals);
        let mut s = Sm { mats: m.mats.clone(), ..Sm::default() };
        for r in &w.rep {
            let v = *r as usize;
            s.pos.push(xf.point(m.pos[v]));
            s.col.push(m.col[v]);
            s.mask.push(mask.map_or(0.0, |x| x[v][0]));
        }
        let mirror = xf.det() < 0.0;
        for t in 0..m.nt() {
            let [a, b, c] = m.tri(t).map(|v| w.class[v]);
            if a != b && b != c && a != c {
                s.tris.push(if mirror { [a, c, b] } else { [a, b, c] });
                s.mat.push(m.tri_mat[t]);
            }
        }
        s
    }

    pub fn mesh(&self, crease: f32) -> Mesh {
        let n = self.pos.len();
        let mut m = Mesh { pos: self.pos.clone(), nrm: self.normals(), uv: vec![[0.0; 2]; n], col: self.col.clone(), idx: self.tris.iter().flatten().copied().collect(), tri_mat: self.mat.clone(), mats: self.mats.clone(), ..Mesh::default() };
        if self.mask.iter().any(|x| *x > 0.0) {
            m.attrs.push(Attr { name: MASK.into(), dim: 1, dir: false, vals: self.mask.iter().map(|x| [*x, 0.0, 0.0, 0.0]).collect() });
        }
        if crease < 179.0 {
            normals::auto(&mut m, crease);
        }
        m.compact();
        m
    }

    pub fn face(&self, t: usize) -> V3 {
        let [a, b, c] = self.tris[t].map(|v| self.pos[v as usize]);
        cross(sub(b, a), sub(c, a))
    }

    pub fn normals(&self) -> Vec<V3> {
        let mut n = vec![[0f32; 3]; self.pos.len()];
        for (t, tri) in self.tris.iter().enumerate() {
            let f = self.face(t);
            for v in tri {
                n[*v as usize] = add(n[*v as usize], f);
            }
        }
        n.into_iter().map(|x| norm_or(x, Y)).collect()
    }

    fn push_mid(&mut self, a: u32, b: u32) -> u32 {
        let (a, b) = (a as usize, b as usize);
        self.pos.push(mul(add(self.pos[a], self.pos[b]), 0.5));
        self.mask.push((self.mask[a] + self.mask[b]) * 0.5);
        self.col.push(core::array::from_fn(|k| ((self.col[a][k] as u16 + self.col[b][k] as u16 + 1) / 2) as u8));
        self.pos.len() as u32 - 1
    }

    pub fn split(&mut self, long: &(dyn Fn(&Sm, usize, u32, u32) -> bool + Sync), near: &(dyn Fn(&Sm, usize) -> bool + Sync), limit: usize) -> usize {
        let chunk = 16384usize;
        let this = &*self;
        let found: Vec<u64> = crate::par::rows(this.tris.len().div_ceil(chunk) as u32, &|r| {
            let mut out = Vec::new();
            for t in r as usize * chunk..((r as usize + 1) * chunk).min(this.tris.len()) {
                if !near(this, t) {
                    continue;
                }
                let tri = this.tris[t];
                let l = [0, 1, 2].map(|k| { let d = sub(this.pos[tri[k] as usize], this.pos[tri[(k + 1) % 3] as usize]); dot(d, d) });
                let most = l[0].max(l[1]).max(l[2]) * 0.55;
                for k in 0..3 {
                    let (a, b) = (tri[k], tri[(k + 1) % 3]);
                    if l[k] >= most && long(this, t, a, b) {
                        out.push(key(a, b));
                    }
                }
            }
            out
        }).into_iter().flatten().collect();
        let mut mids: FastMap<u64, u32> = FastMap::default();
        for k in found {
            if self.pos.len() >= limit {
                break;
            }
            if !mids.contains_key(&k) {
                let id = self.push_mid((k >> 32) as u32, k as u32);
                mids.insert(k, id);
            }
        }
        if mids.is_empty() {
            return 0;
        }
        let mut hot = vec![false; self.pos.len()];
        for k in mids.keys() {
            hot[(k >> 32) as usize] = true;
            hot[*k as u32 as usize] = true;
        }
        for t in 0..self.tris.len() {
            let tri = self.tris[t];
            if tri.iter().filter(|v| hot[**v as usize]).count() < 2 {
                continue;
            }
            let m = [0, 1, 2].map(|k| mids.get(&key(tri[k], tri[(k + 1) % 3])).copied());
            let n = m.iter().flatten().count();
            if n == 0 {
                continue;
            }
            let mut put = |s: &mut Sm, first: bool, x: [u32; 3]| {
                if first { s.tris[t] = x } else {
                    s.tris.push(x);
                    let mt = s.mat[t];
                    s.mat.push(mt);
                }
            };
            match n {
                3 => {
                    let [ab, bc, ca] = m.map(|x| x.unwrap_or(0));
                    put(self, true, [ab, bc, ca]);
                    put(self, false, [tri[0], ab, ca]);
                    put(self, false, [ab, tri[1], bc]);
                    put(self, false, [ca, bc, tri[2]]);
                }
                1 => {
                    let k = m.iter().position(Option::is_some).unwrap_or(0);
                    let (a, b, c, x) = (tri[k], tri[(k + 1) % 3], tri[(k + 2) % 3], m[k].unwrap_or(0));
                    put(self, true, [a, x, c]);
                    put(self, false, [x, b, c]);
                }
                _ => {
                    let k = m.iter().position(Option::is_none).unwrap_or(0);
                    let (a, b, c) = (tri[k], tri[(k + 1) % 3], tri[(k + 2) % 3]);
                    let (bc, ca) = (m[(k + 1) % 3].unwrap_or(0), m[(k + 2) % 3].unwrap_or(0));
                    put(self, true, [c, ca, bc]);
                    let d = |x: u32, y: u32| dist(self.pos[x as usize], self.pos[y as usize]);
                    if d(a, bc) <= d(b, ca) {
                        put(self, false, [a, b, bc]);
                        put(self, false, [a, bc, ca]);
                    } else {
                        put(self, false, [a, b, ca]);
                        put(self, false, [b, bc, ca]);
                    }
                }
            }
        }
        mids.len()
    }

    pub fn flips(&mut self, region: &[u32], keep_deg: f32) -> usize {
        let mut edges: Vec<(u64, u32)> = Vec::with_capacity(region.len() * 3);
        for &t in region {
            let tri = self.tris[t as usize];
            for k in 0..3 {
                edges.push((key(tri[k], tri[(k + 1) % 3]), t));
            }
        }
        edges.sort_unstable();
        let all: std::collections::HashSet<u64, std::hash::BuildHasherDefault<crate::vox::Fast>> = edges.iter().map(|e| e.0).collect();
        let mut made = std::collections::HashSet::<u64>::new();
        let mut busy = std::collections::HashSet::<u32>::new();
        let lim = engine_core_base::fm::cosf(rad(keep_deg));
        let mut n = 0;
        let mut i = 0;
        while i < edges.len() {
            let mut j = i + 1;
            while j < edges.len() && edges[j].0 == edges[i].0 {
                j += 1;
            }
            if j - i == 2 {
                let (t0, t1) = (edges[i].1, edges[i + 1].1);
                let (a, b) = ((edges[i].0 >> 32) as u32, edges[i].0 as u32);
                if !busy.contains(&t0) && !busy.contains(&t1) && self.flip(t0, t1, a, b, lim, &|k| all.contains(&k), &mut made) {
                    n += 1;
                    busy.insert(t0);
                    busy.insert(t1);
                }
            }
            i = j;
        }
        n
    }

    #[allow(clippy::too_many_arguments)]
    fn flip(&mut self, t0: u32, t1: u32, a: u32, b: u32, lim: f32, has: &dyn Fn(u64) -> bool, made: &mut std::collections::HashSet<u64>) -> bool {
        let (x, y) = (self.tris[t0 as usize], self.tris[t1 as usize]);
        if self.mat[t0 as usize] != self.mat[t1 as usize] {
            return false;
        }
        let Some(k) = (0..3).find(|k| (x[*k] == a && x[(k + 1) % 3] == b) || (x[*k] == b && x[(k + 1) % 3] == a)) else { return false };
        let (p, q, c) = (x[k], x[(k + 1) % 3], x[(k + 2) % 3]);
        let Some(d) = y.iter().copied().find(|v| *v != a && *v != b) else { return false };
        if c == d || has(key(c, d)) || made.contains(&key(c, d)) {
            return false;
        }
        let [pp, pq, pc, pd] = [p, q, c, d].map(|v| self.pos[v as usize]);
        let cot = |o: V3, u: V3, v: V3| { let (e, f) = (sub(u, o), sub(v, o)); dot(e, f) / len(cross(e, f)).max(1e-20) };
        if cot(pc, pp, pq) + cot(pd, pp, pq) >= -1e-3 {
            return false;
        }
        let (n0, n1) = (norm(cross(sub(pq, pp), sub(pc, pp))), norm(cross(sub(pp, pq), sub(pd, pq))));
        if dot(n0, n1) < lim {
            return false;
        }
        let (m0, m1) = (cross(sub(pd, pp), sub(pc, pp)), cross(sub(pq, pd), sub(pc, pd)));
        let avg = add(n0, n1);
        if dot(m0, avg) <= 0.0 || dot(m1, avg) <= 0.0 {
            return false;
        }
        self.tris[t0 as usize] = [p, d, c];
        self.tris[t1 as usize] = [d, q, c];
        made.insert(key(c, d));
        true
    }

    pub fn finish(&mut self) {
        let mut used = vec![u32::MAX; self.pos.len()];
        let mut n = 0;
        for v in self.tris.iter().flatten() {
            if used[*v as usize] == u32::MAX {
                used[*v as usize] = 0;
            }
        }
        for u in used.iter_mut().filter(|u| **u == 0) {
            *u = n;
            n += 1;
        }
        fn pick<T: Copy>(v: &mut Vec<T>, used: &[u32]) {
            *v = v.iter().zip(used).filter(|(_, u)| **u != u32::MAX).map(|(x, _)| *x).collect();
        }
        pick(&mut self.pos, &used);
        pick(&mut self.mask, &used);
        pick(&mut self.col, &used);
        for v in self.tris.iter_mut().flatten() {
            *v = used[*v as usize];
        }
    }
}
