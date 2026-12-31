use crate::mesh::Mesh;
use crate::v::*;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Morph {
    pub name: String,
    pub dpos: Vec<V3>,
    pub dnrm: Vec<V3>,
    pub weight: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Attr {
    pub name: String,
    pub dim: u8,
    pub dir: bool,
    pub vals: Vec<[f32; 4]>,
}

impl Morph {
    pub fn new(name: &str, nv: usize) -> Morph {
        Morph { name: name.to_string(), dpos: vec![[0.0; 3]; nv], dnrm: Vec::new(), weight: 0.0 }
    }
    pub fn moved(&self, tol: f32) -> usize {
        self.dpos.iter().filter(|d| dot(**d, **d) > tol * tol).count()
    }
}

impl Mesh {
    pub fn has_extra(&self) -> bool {
        !self.uv2.is_empty() || !self.morphs.is_empty() || !self.attrs.is_empty()
    }
    pub fn morph(&self, name: &str) -> Option<usize> {
        self.morphs.iter().position(|m| m.name == name)
    }
    pub fn attr(&self, name: &str) -> Option<usize> {
        self.attrs.iter().position(|a| a.name == name)
    }
    pub(crate) fn extra_push(&mut self) {
        if !self.uv2.is_empty() {
            self.uv2.push([0.0; 2]);
        }
        for m in &mut self.morphs {
            m.dpos.push([0.0; 3]);
            if !m.dnrm.is_empty() {
                m.dnrm.push([0.0; 3]);
            }
        }
        for a in &mut self.attrs {
            a.vals.push([0.0; 4]);
        }
    }
    pub(crate) fn extra_mix(&mut self, id: usize, parts: &[(u32, f32)]) {
        if !self.uv2.is_empty() {
            let mut u = [0f32; 2];
            for &(i, w) in parts {
                u = [u[0] + self.uv2[i as usize][0] * w, u[1] + self.uv2[i as usize][1] * w];
            }
            self.uv2[id] = u;
        }
        for m in &mut self.morphs {
            m.dpos[id] = parts.iter().fold([0.0; 3], |s, &(i, w)| madd(s, m.dpos[i as usize], w));
            if !m.dnrm.is_empty() {
                m.dnrm[id] = parts.iter().fold([0.0; 3], |s, &(i, w)| madd(s, m.dnrm[i as usize], w));
            }
        }
        for a in &mut self.attrs {
            let mut v = [0f32; 4];
            for &(i, w) in parts {
                for k in 0..4 {
                    v[k] += a.vals[i as usize][k] * w;
                }
            }
            if a.dir {
                let n = norm_or([v[0], v[1], v[2]], [0.0; 3]);
                v = [n[0], n[1], n[2], v[3]];
            }
            a.vals[id] = v;
        }
    }
    pub(crate) fn extra_pick(&mut self, used: &[bool]) {
        fn pick<T: Copy>(v: &mut Vec<T>, used: &[bool]) {
            if !v.is_empty() {
                let mut k = 0;
                v.retain(|_| {
                    k += 1;
                    used[k - 1]
                });
            }
        }
        pick(&mut self.uv2, used);
        for m in &mut self.morphs {
            pick(&mut m.dpos, used);
            pick(&mut m.dnrm, used);
        }
        for a in &mut self.attrs {
            pick(&mut a.vals, used);
        }
    }
    pub(crate) fn extra_append(&mut self, o: &Mesh, xf: Xf, base: usize) {
        if !self.uv2.is_empty() || !o.uv2.is_empty() {
            self.uv2.resize(base, [0.0; 2]);
            if o.uv2.is_empty() { self.uv2.resize(base + o.nv(), [0.0; 2]) } else { self.uv2.extend_from_slice(&o.uv2) }
        }
        for om in &o.morphs {
            if self.morph(&om.name).is_none() {
                self.morphs.push(Morph { weight: om.weight, ..Morph::new(&om.name, base) });
            }
        }
        for m in &mut self.morphs {
            let om = o.morphs.iter().find(|x| x.name == m.name);
            m.dpos.resize(base, [0.0; 3]);
            match om {
                Some(om) => m.dpos.extend(om.dpos.iter().map(|d| xf.dir(*d))),
                None => m.dpos.resize(base + o.nv(), [0.0; 3]),
            }
            let with_n = !m.dnrm.is_empty() || om.is_some_and(|x| !x.dnrm.is_empty());
            if with_n {
                m.dnrm.resize(base, [0.0; 3]);
                match om.filter(|x| !x.dnrm.is_empty()) {
                    Some(om) => m.dnrm.extend(om.dnrm.iter().zip(&o.nrm).map(|(d, n)| xf_dnrm(xf, *n, *d))),
                    None => m.dnrm.resize(base + o.nv(), [0.0; 3]),
                }
            }
        }
        for oa in &o.attrs {
            if self.attr(&oa.name).is_none() {
                self.attrs.push(Attr { name: oa.name.clone(), dim: oa.dim, dir: oa.dir, vals: vec![[0.0; 4]; base] });
            }
        }
        for a in &mut self.attrs {
            a.vals.resize(base, [0.0; 4]);
            match o.attrs.iter().find(|x| x.name == a.name) {
                Some(oa) if a.dir => a.vals.extend(oa.vals.iter().map(|v| {
                    let d = norm_or(xf.dir([v[0], v[1], v[2]]), [0.0; 3]);
                    [d[0], d[1], d[2], v[3]]
                })),
                Some(oa) => a.vals.extend_from_slice(&oa.vals),
                None => a.vals.resize(base + o.nv(), [0.0; 4]),
            }
        }
    }
    pub(crate) fn extra_xf(&mut self, xf: Xf, nrm: &[V3]) {
        for m in &mut self.morphs {
            for d in &mut m.dpos {
                *d = xf.dir(*d);
            }
            for (d, n) in m.dnrm.iter_mut().zip(nrm) {
                *d = xf_dnrm(xf, *n, *d);
            }
        }
        for a in self.attrs.iter_mut().filter(|a| a.dir) {
            for v in &mut a.vals {
                let d = norm_or(xf.dir([v[0], v[1], v[2]]), [0.0; 3]);
                *v = [d[0], d[1], d[2], v[3]];
            }
        }
    }
    pub fn extra_gather(&mut self, from: &Mesh, src: &[u32]) {
        let g = |v: &Vec<V3>| -> Vec<V3> { if v.is_empty() { Vec::new() } else { src.iter().map(|i| v[*i as usize]).collect() } };
        self.uv2 = if from.uv2.is_empty() { Vec::new() } else { src.iter().map(|i| from.uv2[*i as usize]).collect() };
        self.morphs = from.morphs.iter().map(|m| Morph { name: m.name.clone(), dpos: g(&m.dpos), dnrm: g(&m.dnrm), weight: m.weight }).collect();
        self.attrs = from.attrs.iter().map(|a| Attr { name: a.name.clone(), dim: a.dim, dir: a.dir, vals: src.iter().map(|i| a.vals[*i as usize]).collect() }).collect();
    }
    pub fn extra_key(&self, i: usize) -> u64 {
        if !self.has_extra() {
            return 0;
        }
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        let mut eat = |x: f32| {
            for b in (x + 0.0).to_bits().to_le_bytes() {
                h = (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3);
            }
        };
        if let Some(u) = self.uv2.get(i) {
            u.iter().for_each(|x| eat(*x));
        }
        for m in &self.morphs {
            m.dpos[i].iter().chain(m.dnrm.get(i).into_iter().flatten()).for_each(|x| eat(*x));
        }
        for a in &self.attrs {
            a.vals[i].iter().for_each(|x| eat(*x));
        }
        h
    }
    pub(crate) fn extra_digest(&self, eat: &mut dyn FnMut(&[u8])) {
        for x in self.uv2.iter().flatten() {
            eat(&x.to_bits().to_le_bytes());
        }
        for m in &self.morphs {
            eat(m.name.as_bytes());
            for x in m.dpos.iter().chain(&m.dnrm).flatten().chain(core::iter::once(&m.weight)) {
                eat(&x.to_bits().to_le_bytes());
            }
        }
        for a in &self.attrs {
            eat(a.name.as_bytes());
            for x in a.vals.iter().flatten() {
                eat(&x.to_bits().to_le_bytes());
            }
        }
    }
    pub fn apply_morphs(&mut self, weights: &[f32]) {
        let mut any = false;
        for (m, &w) in self.morphs.iter().zip(weights) {
            if w == 0.0 {
                continue;
            }
            any = true;
            for (p, d) in self.pos.iter_mut().zip(&m.dpos) {
                *p = madd(*p, *d, w);
            }
            for (n, d) in self.nrm.iter_mut().zip(&m.dnrm) {
                *n = madd(*n, *d, w);
            }
        }
        if any {
            for n in &mut self.nrm {
                *n = norm_or(*n, [0.0, 1.0, 0.0]);
            }
        }
    }
}

pub fn xf_dnrm(xf: Xf, n: V3, d: V3) -> V3 {
    let s = add(n, d);
    let l = len(s);
    if l < 1e-12 {
        return mul(xf.normal(n), -1.0);
    }
    sub(mul(xf.normal(s), l), xf.normal(n))
}
