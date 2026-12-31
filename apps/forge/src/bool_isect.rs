use std::collections::HashMap;

pub type P3 = [f64; 3];

pub fn sub(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn dot(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn cross(a: P3, b: P3) -> P3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub fn lerp(a: P3, b: P3, t: f64) -> P3 {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}
pub fn norm(a: P3) -> P3 {
    let l = dot(a, a).sqrt();
    if l > 0.0 { [a[0] / l, a[1] / l, a[2] / l] } else { [0.0; 3] }
}

pub struct Points {
    pub p: Vec<P3>,
    grid: HashMap<[i64; 3], Vec<u32>>,
    cell: f64,
    pub eps: f64,
}

impl Points {
    pub fn new(eps: f64) -> Points {
        Points { p: Vec::new(), grid: HashMap::new(), cell: eps * 8.0, eps }
    }
    fn key(&self, q: P3) -> [i64; 3] {
        q.map(|x| (x / self.cell).floor() as i64)
    }
    pub fn add(&mut self, q: P3) -> u32 {
        let k = self.key(q);
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    if let Some(list) = self.grid.get(&[k[0] + dx, k[1] + dy, k[2] + dz]) {
                        for &id in list {
                            let o = self.p[id as usize];
                            if (o[0] - q[0]).abs() <= self.eps && (o[1] - q[1]).abs() <= self.eps && (o[2] - q[2]).abs() <= self.eps {
                                return id;
                            }
                        }
                    }
                }
            }
        }
        let id = self.p.len() as u32;
        self.p.push(q);
        self.grid.entry(k).or_default().push(id);
        id
    }
}

pub struct Soup {
    pub tri: Vec<[u32; 3]>,
    pub src: Vec<u32>,
    pub n: Vec<P3>,
    pub d: Vec<f64>,
}

impl Soup {
    pub fn new(pts: &mut Points, pos: &[[f32; 3]], tris: impl Iterator<Item = [usize; 3]>) -> Soup {
        let mut s = Soup { tri: Vec::new(), src: Vec::new(), n: Vec::new(), d: Vec::new() };
        for (t, c) in tris.enumerate() {
            let ids = c.map(|i| pts.add(pos[i].map(|x| x as f64)));
            if ids[0] == ids[1] || ids[1] == ids[2] || ids[0] == ids[2] {
                continue;
            }
            let [a, b, cc] = ids.map(|i| pts.p[i as usize]);
            let n = cross(sub(b, a), sub(cc, a));
            if dot(n, n) == 0.0 {
                continue;
            }
            let n = norm(n);
            s.tri.push(ids);
            s.src.push(t as u32);
            s.d.push(dot(n, a));
            s.n.push(n);
        }
        s
    }
}

pub struct Bvh {
    lo: Vec<P3>,
    hi: Vec<P3>,
    a: Vec<u32>,
    n: Vec<u32>,
    idx: Vec<u32>,
}

pub(crate) fn bbox(pts: &Points, t: [u32; 3]) -> (P3, P3) {
    let p = t.map(|i| pts.p[i as usize]);
    let lo = [0, 1, 2].map(|k| p[0][k].min(p[1][k]).min(p[2][k]));
    let hi = [0, 1, 2].map(|k| p[0][k].max(p[1][k]).max(p[2][k]));
    (lo, hi)
}

impl Bvh {
    pub fn new(pts: &Points, tris: &[[u32; 3]]) -> Bvh {
        let boxes: Vec<(P3, P3)> = tris.iter().map(|t| bbox(pts, *t)).collect();
        let mut b = Bvh { lo: vec![[0.0; 3]], hi: vec![[0.0; 3]], a: vec![0], n: vec![0], idx: (0..tris.len() as u32).collect() };
        let mut stack = vec![(0usize, 0usize, tris.len())];
        while let Some((node, s, e)) = stack.pop() {
            let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
            for &i in &b.idx[s..e] {
                for k in 0..3 {
                    lo[k] = lo[k].min(boxes[i as usize].0[k]);
                    hi[k] = hi[k].max(boxes[i as usize].1[k]);
                }
            }
            (b.lo[node], b.hi[node]) = (lo, hi);
            if e - s <= 4 {
                (b.a[node], b.n[node]) = (s as u32, (e - s) as u32);
                continue;
            }
            let ax = (0..3).max_by(|x, y| (hi[*x] - lo[*x]).total_cmp(&(hi[*y] - lo[*y]))).unwrap_or(0);
            let c = |i: &u32| boxes[*i as usize].0[ax] + boxes[*i as usize].1[ax];
            b.idx[s..e].sort_by(|x, y| c(x).total_cmp(&c(y)).then(x.cmp(y)));
            let m = (s + e) / 2;
            let left = b.lo.len();
            for _ in 0..2 {
                b.lo.push([0.0; 3]);
                b.hi.push([0.0; 3]);
                b.a.push(0);
                b.n.push(0);
            }
            (b.a[node], b.n[node]) = (left as u32, 0);
            stack.push((left + 1, m, e));
            stack.push((left, s, m));
        }
        b
    }
    pub fn query(&self, lo: P3, hi: P3, out: &mut Vec<u32>) {
        out.clear();
        if self.idx.is_empty() {
            return;
        }
        let mut stack = vec![0usize];
        while let Some(i) = stack.pop() {
            if (0..3).any(|k| self.lo[i][k] > hi[k] || self.hi[i][k] < lo[k]) {
                continue;
            }
            if self.n[i] > 0 {
                out.extend_from_slice(&self.idx[self.a[i] as usize..(self.a[i] + self.n[i]) as usize]);
            } else {
                stack.push(self.a[i] as usize + 1);
                stack.push(self.a[i] as usize);
            }
        }
        out.sort_unstable();
    }
}

pub struct Cuts {
    pub segs: Vec<Vec<[u32; 2]>>,
    pub copl: Vec<Vec<u32>>,
}

fn side(x: f64, eps: f64) -> i8 {
    if x > eps { 1 } else if x < -eps { -1 } else { 0 }
}

fn plane_hits(pts: &mut Points, t: [u32; 3], n: P3, d: f64) -> (Vec<u32>, [i8; 3]) {
    let s = t.map(|i| dot(n, pts.p[i as usize]) - d);
    let sg = s.map(|x| side(x, pts.eps));
    let mut out = Vec::new();
    for k in 0..3 {
        if sg[k] == 0 {
            out.push(t[k]);
        }
        let j = (k + 1) % 3;
        if sg[k] * sg[j] < 0 {
            let (u, v, su, sv) = if t[k] < t[j] { (t[k], t[j], s[k], s[j]) } else { (t[j], t[k], s[j], s[k]) };
            let q = lerp(pts.p[u as usize], pts.p[v as usize], su / (su - sv));
            out.push(pts.add(q));
        }
    }
    out.dedup();
    if out.len() > 1 && out[0] == out[out.len() - 1] {
        out.pop();
    }
    (out, sg)
}

pub(crate) fn cut_pair(pts: &mut Points, a: &Soup, ia: usize, b: &Soup, ib: usize) -> Option<Result<[u32; 2], ()>> {
    let (ta, tb) = (a.tri[ia], b.tri[ib]);
    let (ha, sa) = plane_hits(pts, ta, b.n[ib], b.d[ib]);
    if sa.iter().all(|x| *x == 0) {
        return Some(Err(()));
    }
    if ha.is_empty() {
        return None;
    }
    let (hb, sb) = plane_hits(pts, tb, a.n[ia], a.d[ia]);
    if sb.iter().all(|x| *x == 0) {
        return Some(Err(()));
    }
    if hb.is_empty() {
        return None;
    }
    let dir = cross(a.n[ia], b.n[ib]);
    let range = |h: &[u32]| {
        let t: Vec<(f64, u32)> = h.iter().map(|&i| (dot(dir, pts.p[i as usize]), i)).collect();
        let lo = t.iter().copied().min_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)))?;
        let hi = t.iter().copied().max_by(|x, y| x.0.total_cmp(&y.0).then(y.1.cmp(&x.1)))?;
        Some((lo, hi))
    };
    let ((alo, ahi), (blo, bhi)) = (range(&ha)?, range(&hb)?);
    let lo = if alo.0 >= blo.0 { alo } else { blo };
    let hi = if ahi.0 <= bhi.0 { ahi } else { bhi };
    if lo.1 == hi.1 || hi.0 - lo.0 <= 0.0 {
        return None;
    }
    Some(Ok([lo.1, hi.1]))
}

pub fn axis(n: P3) -> usize {
    let a = n.map(f64::abs);
    if a[0] >= a[1] && a[0] >= a[2] { 0 } else if a[1] >= a[2] { 1 } else { 2 }
}
pub fn to2(p: P3, ax: usize, flip: bool) -> [f64; 2] {
    let (u, v) = match ax {
        0 => (p[1], p[2]),
        1 => (p[2], p[0]),
        _ => (p[0], p[1]),
    };
    if flip { [v, u] } else { [u, v] }
}
fn cr2(o: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
}

fn clip_edges(pts: &mut Points, a: &Soup, ia: usize, b: &Soup, ib: usize, out: &mut Vec<[u32; 2]>) {
    let n = a.n[ia];
    let ax = axis(n);
    let flip = n[ax] < 0.0;
    let ta = a.tri[ia];
    let pa = ta.map(|i| to2(pts.p[i as usize], ax, flip));
    let inside = |q: [f64; 2]| (0..3).all(|k| cr2(pa[k], pa[(k + 1) % 3], q) >= 0.0);
    let tb = b.tri[ib];
    for k in 0..3 {
        let (u, v) = (tb[k], tb[(k + 1) % 3]);
        let (pu, pv) = (pts.p[u as usize], pts.p[v as usize]);
        let (qu, qv) = (to2(pu, ax, flip), to2(pv, ax, flip));
        let mut ts: Vec<(f64, u32)> = vec![(0.0, u), (1.0, v)];
        for e in 0..3 {
            let (c, d) = (pa[e], pa[(e + 1) % 3]);
            let den = cr2([0.0, 0.0], [qv[0] - qu[0], qv[1] - qu[1]], [d[0] - c[0], d[1] - c[1]]);
            if den == 0.0 {
                continue;
            }
            let t = cr2([0.0, 0.0], [c[0] - qu[0], c[1] - qu[1]], [d[0] - c[0], d[1] - c[1]]) / den;
            let s = cr2([0.0, 0.0], [c[0] - qu[0], c[1] - qu[1]], [qv[0] - qu[0], qv[1] - qu[1]]) / den;
            if t > 0.0 && t < 1.0 && (0.0..=1.0).contains(&s) {
                let (e0, e1) = (ta[e], ta[(e + 1) % 3]);
                let (lo, hi, s) = if e0 < e1 { (e0, e1, s) } else { (e1, e0, 1.0 - s) };
                ts.push((t, pts.add(lerp(pts.p[lo as usize], pts.p[hi as usize], s))));
            }
        }
        ts.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)));
        for w in ts.windows(2) {
            if w[0].1 == w[1].1 {
                continue;
            }
            let m = lerp(pu, pv, (w[0].0 + w[1].0) * 0.5);
            if inside(to2(m, ax, flip)) {
                out.push([w[0].1, w[1].1]);
            }
        }
    }
}

pub fn cuts(pts: &mut Points, a: &Soup, b: &Soup) -> Cuts {
    let (na, nb) = (a.tri.len(), b.tri.len());
    let mut c = Cuts { segs: vec![Vec::new(); na + nb], copl: vec![Vec::new(); na + nb] };
    let tree = Bvh::new(pts, &b.tri);
    let mut hits = Vec::new();
    let pad = pts.eps;
    for ia in 0..na {
        let (lo, hi) = bbox(pts, a.tri[ia]);
        tree.query(lo.map(|x| x - pad), hi.map(|x| x + pad), &mut hits);
        for &ib in &hits {
            let ib = ib as usize;
            match cut_pair(pts, a, ia, b, ib) {
                None => {}
                Some(Ok(s)) => {
                    c.segs[ia].push(s);
                    c.segs[na + ib].push(s);
                }
                Some(Err(())) => {
                    c.copl[ia].push((na + ib) as u32);
                    c.copl[na + ib].push(ia as u32);
                    let mut s = Vec::new();
                    clip_edges(pts, a, ia, b, ib, &mut s);
                    c.segs[ia].extend(s);
                    let mut s = Vec::new();
                    clip_edges(pts, b, ib, a, ia, &mut s);
                    c.segs[na + ib].extend(s);
                }
            }
        }
    }
    c
}
