use crate::v::*;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    pub pos: Vec<V3>,
    pub nrm: Vec<V3>,
    pub uv: Vec<V2>,
    pub col: Vec<[u8; 4]>,
    pub idx: Vec<u32>,
    pub tri_mat: Vec<u16>,
    pub mats: Vec<String>,
    pub joints: Vec<[u16; 4]>,
    pub weights: Vec<[f32; 4]>,
    pub uv2: Vec<V2>,
    pub morphs: Vec<crate::chan::Morph>,
    pub attrs: Vec<crate::chan::Attr>,
}

impl Mesh {
    pub fn new() -> Mesh {
        Mesh::default()
    }
    pub fn nv(&self) -> usize {
        self.pos.len()
    }
    pub fn nt(&self) -> usize {
        self.idx.len() / 3
    }
    pub fn skinned(&self) -> bool {
        !self.joints.is_empty()
    }
    #[inline]
    pub fn tri(&self, t: usize) -> [usize; 3] {
        [self.idx[t * 3] as usize, self.idx[t * 3 + 1] as usize, self.idx[t * 3 + 2] as usize]
    }
    #[inline]
    pub fn tri_pos(&self, t: usize) -> [V3; 3] {
        let [a, b, c] = self.tri(t);
        [self.pos[a], self.pos[b], self.pos[c]]
    }
    #[inline]
    pub fn face_normal(&self, t: usize) -> V3 {
        let [a, b, c] = self.tri_pos(t);
        cross(sub(b, a), sub(c, a))
    }
    pub fn mat(&mut self, name: &str) -> u16 {
        match self.mats.iter().position(|m| m == name) {
            Some(i) => i as u16,
            None => {
                self.mats.push(name.to_string());
                (self.mats.len() - 1) as u16
            }
        }
    }
    pub fn push(&mut self, p: V3, n: V3, uv: V2, col: [u8; 4]) -> u32 {
        self.pos.push(p);
        self.nrm.push(n);
        self.uv.push(uv);
        self.col.push(col);
        if self.skinned() {
            self.joints.push([0; 4]);
            self.weights.push([1.0, 0.0, 0.0, 0.0]);
        }
        self.extra_push();
        (self.pos.len() - 1) as u32
    }
    pub fn push_copy(&mut self, i: u32) -> u32 {
        self.push_mix(&[(i, 1.0)])
    }
    pub fn push_mix(&mut self, parts: &[(u32, f32)]) -> u32 {
        let (mut p, mut n, mut uv, mut c) = ([0f32; 3], [0f32; 3], [0f32; 2], [0f32; 4]);
        for &(i, w) in parts {
            let i = i as usize;
            p = madd(p, self.pos[i], w);
            n = madd(n, self.nrm[i], w);
            uv = [uv[0] + self.uv[i][0] * w, uv[1] + self.uv[i][1] * w];
            for k in 0..4 {
                c[k] += self.col[i][k] as f32 * w;
            }
        }
        let col = [0, 1, 2, 3].map(|k| (c[k] + 0.5).clamp(0.0, 255.0) as u8);
        let skin = self.skinned().then(|| mix_skin(parts.iter().map(|&(i, w)| (self.joints[i as usize], self.weights[i as usize], w))));
        let id = self.push(p, norm_or(n, self.nrm[parts[0].0 as usize]), uv, col);
        if let Some((j, w)) = skin {
            self.joints[id as usize] = j;
            self.weights[id as usize] = w;
        }
        if self.has_extra() {
            self.extra_mix(id as usize, parts);
        }
        id
    }
    pub fn push_tri(&mut self, a: u32, b: u32, c: u32, mat: u16) {
        self.idx.extend_from_slice(&[a, b, c]);
        self.tri_mat.push(mat);
    }
    pub fn bounds(&self) -> (V3, V3) {
        let Some(&first) = self.pos.first() else { return ([0.0; 3], [0.0; 3]) };
        self.pos.iter().fold((first, first), |(lo, hi), &p| (vmin(lo, p), vmax(hi, p)))
    }
    pub fn area(&self) -> f64 {
        (0..self.nt()).map(|t| len(self.face_normal(t)) as f64 * 0.5).sum()
    }
    pub fn volume(&self) -> f64 {
        (0..self.nt())
            .map(|t| {
                let [a, b, c] = self.tri_pos(t).map(|p| [p[0] as f64, p[1] as f64, p[2] as f64]);
                (a[0] * (b[1] * c[2] - b[2] * c[1]) + a[1] * (b[2] * c[0] - b[0] * c[2]) + a[2] * (b[0] * c[1] - b[1] * c[0])) / 6.0
            })
            .sum()
    }
    pub fn transform(&mut self, xf: Xf) {
        for p in &mut self.pos {
            *p = xf.point(*p);
        }
        let old = if self.morphs.iter().any(|m| !m.dnrm.is_empty()) { self.nrm.clone() } else { Vec::new() };
        for n in &mut self.nrm {
            *n = xf.normal(*n);
        }
        if self.has_extra() {
            self.extra_xf(xf, &old);
        }
        if xf.det() < 0.0 {
            self.flip_winding();
        }
    }
    fn flip_winding(&mut self) {
        for t in self.idx.chunks_exact_mut(3) {
            t.swap(1, 2);
        }
    }
    pub fn flip(&mut self) {
        self.flip_winding();
        for n in self.nrm.iter_mut().chain(self.morphs.iter_mut().flat_map(|m| m.dnrm.iter_mut())) {
            *n = mul(*n, -1.0);
        }
    }
    pub fn append(&mut self, o: &Mesh, xf: Xf) {
        let base = self.nv() as u32;
        let skinned = self.skinned() || o.skinned();
        if skinned {
            self.joints.resize(self.nv(), [0; 4]);
            self.weights.resize(self.nv(), [1.0, 0.0, 0.0, 0.0]);
        }
        let map: Vec<u16> = o.mats.iter().map(|m| self.mat(m)).collect();
        self.pos.extend(o.pos.iter().map(|p| xf.point(*p)));
        self.nrm.extend(o.nrm.iter().map(|n| xf.normal(*n)));
        self.uv.extend_from_slice(&o.uv);
        self.col.extend_from_slice(&o.col);
        if skinned {
            if o.skinned() {
                self.joints.extend_from_slice(&o.joints);
                self.weights.extend_from_slice(&o.weights);
            } else {
                self.joints.resize(self.pos.len(), [0; 4]);
                self.weights.resize(self.pos.len(), [1.0, 0.0, 0.0, 0.0]);
            }
        }
        let mirror = xf.det() < 0.0;
        for t in o.idx.chunks_exact(3) {
            let (a, b, c) = (t[0] + base, t[1] + base, t[2] + base);
            self.idx.extend_from_slice(&if mirror { [a, c, b] } else { [a, b, c] });
        }
        self.tri_mat.extend(o.tri_mat.iter().map(|m| map[*m as usize]));
        if self.has_extra() || o.has_extra() {
            self.extra_append(o, xf, base as usize);
        }
    }
    pub fn keep_tris(&mut self, keep: &[bool]) {
        let (mut idx, mut tm) = (Vec::new(), Vec::new());
        for t in 0..self.nt() {
            if keep[t] {
                idx.extend_from_slice(&self.idx[t * 3..t * 3 + 3]);
                tm.push(self.tri_mat[t]);
            }
        }
        self.idx = idx;
        self.tri_mat = tm;
        self.compact();
    }
    pub fn compact(&mut self) {
        let mut used = vec![false; self.nv()];
        for &i in &self.idx {
            used[i as usize] = true;
        }
        if used.iter().all(|u| *u) {
            return;
        }
        let mut map = vec![u32::MAX; self.nv()];
        let mut n = 0u32;
        for (i, u) in used.iter().enumerate() {
            if *u {
                map[i] = n;
                n += 1;
            }
        }
        fn pick<T: Copy>(v: &mut Vec<T>, used: &[bool]) {
            if !v.is_empty() {
                let mut k = 0;
                v.retain(|_| {
                    k += 1;
                    used[k - 1]
                });
            }
        }
        pick(&mut self.pos, &used);
        pick(&mut self.nrm, &used);
        pick(&mut self.uv, &used);
        pick(&mut self.col, &used);
        pick(&mut self.joints, &used);
        pick(&mut self.weights, &used);
        self.extra_pick(&used);
        for i in &mut self.idx {
            *i = map[*i as usize];
        }
    }
    pub fn digest(&self) -> u64 {
        fn eat(h: &mut u64, b: &[u8]) {
            for x in b {
                *h = (*h ^ *x as u64).wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        for x in self.pos.iter().chain(&self.nrm).flatten().chain(self.uv.iter().flatten()).chain(self.weights.iter().flatten()) {
            eat(&mut h, &x.to_bits().to_le_bytes());
        }
        for c in &self.col {
            eat(&mut h, c);
        }
        for i in &self.idx {
            eat(&mut h, &i.to_le_bytes());
        }
        for j in self.tri_mat.iter().chain(self.joints.iter().flatten()) {
            eat(&mut h, &j.to_le_bytes());
        }
        for m in &self.mats {
            eat(&mut h, m.as_bytes());
        }
        self.extra_digest(&mut |b| eat(&mut h, b));
        h
    }
}

pub fn mix_skin(parts: impl Iterator<Item = ([u16; 4], [f32; 4], f32)>) -> ([u16; 4], [f32; 4]) {
    let mut acc: Vec<(u16, f32)> = Vec::new();
    for (j, w, k) in parts {
        for s in 0..4 {
            if w[s] * k > 0.0 {
                match acc.iter_mut().find(|a| a.0 == j[s]) {
                    Some(a) => a.1 += w[s] * k,
                    None => acc.push((j[s], w[s] * k)),
                }
            }
        }
    }
    acc.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    acc.truncate(4);
    let sum: f32 = acc.iter().map(|a| a.1).sum();
    let (mut j, mut w) = ([0u16; 4], [0f32; 4]);
    if sum <= 0.0 {
        return (j, [1.0, 0.0, 0.0, 0.0]);
    }
    for (s, a) in acc.iter().enumerate() {
        j[s] = a.0;
        w[s] = a.1 / sum;
    }
    (j, w)
}

pub struct Mb<'a> {
    pub m: &'a mut Mesh,
    pub mat: u16,
    pub tint: [u8; 4],
}

impl<'a> Mb<'a> {
    pub fn new(m: &'a mut Mesh, mat: &str) -> Mb<'a> {
        let mat = m.mat(mat);
        Mb { m, mat, tint: [255; 4] }
    }
    #[inline]
    pub fn v(&mut self, p: V3, n: V3, uv: V2) -> u32 {
        self.m.push(p, n, uv, self.tint)
    }
    pub fn tri_o(&mut self, a: u32, b: u32, c: u32, n: V3) {
        let (pa, pb, pc) = (self.m.pos[a as usize], self.m.pos[b as usize], self.m.pos[c as usize]);
        if dot(cross(sub(pb, pa), sub(pc, pa)), n) >= 0.0 {
            self.m.push_tri(a, b, c, self.mat);
        } else {
            self.m.push_tri(a, c, b, self.mat);
        }
    }
    pub fn quad_o(&mut self, a: u32, b: u32, c: u32, d: u32, n: V3) {
        let pos = &self.m.pos;
        let p = |i: u32| pos[i as usize];
        let fwd = dot(cross(sub(p(c), p(a)), sub(p(d), p(b))), n) >= 0.0;
        let tris = if fwd { [[a, b, c], [a, c, d]] } else { [[a, c, b], [a, d, c]] };
        let keep = tris.map(|t| p(t[0]) != p(t[1]) && p(t[1]) != p(t[2]) && p(t[0]) != p(t[2]));
        for (t, k) in tris.iter().zip(keep) {
            if k {
                self.m.push_tri(t[0], t[1], t[2], self.mat);
            }
        }
    }
    pub fn face4(&mut self, p: [V3; 4], uv: [V2; 4], n: V3) {
        let i: [u32; 4] = core::array::from_fn(|k| self.v(p[k], n, uv[k]));
        self.quad_o(i[0], i[1], i[2], i[3], n);
    }
    pub fn grid(&mut self, base: u32, nu: u32, nv: u32, wrap: bool) {
        let cols = if wrap { nu } else { nu.saturating_sub(1) };
        for j in 0..nv.saturating_sub(1) {
            for i in 0..cols {
                let i1 = (i + 1) % nu;
                let (a, b, c, d) = (base + j * nu + i, base + j * nu + i1, base + (j + 1) * nu + i1, base + (j + 1) * nu + i);
                let n = [a, b, c, d].iter().fold([0.0; 3], |s, k| add(s, self.m.nrm[*k as usize]));
                self.quad_o(a, b, c, d, n);
            }
        }
    }
}
