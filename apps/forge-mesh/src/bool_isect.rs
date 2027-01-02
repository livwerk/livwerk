use crate::bool_kernel::Tree;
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
    pub n: Vec<P3>,
    pub d: Vec<f64>,
}

impl Soup {
    pub fn new(pts: &mut Points, pos: &[[f32; 3]], tris: impl Iterator<Item = [usize; 3]>) -> Soup {
        let mut s = Soup { tri: Vec::new(), n: Vec::new(), d: Vec::new() };
        for c in tris {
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
            s.d.push(dot(n, a));
            s.n.push(n);
        }
        s
    }
}

pub fn bbox(pts: &Points, t: [u32; 3]) -> (P3, P3) {
    let p = t.map(|i| pts.p[i as usize]);
    let lo = [0, 1, 2].map(|k| p[0][k].min(p[1][k]).min(p[2][k]));
    let hi = [0, 1, 2].map(|k| p[0][k].max(p[1][k]).max(p[2][k]));
    (lo, hi)
}

pub fn tree(pts: &Points, tris: &[[u32; 3]]) -> Tree {
    Tree::new(&tris.iter().map(|t| bbox(pts, *t)).collect::<Vec<_>>())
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

pub fn cut_pair(pts: &mut Points, a: &Soup, ia: usize, b: &Soup, ib: usize) -> Option<Result<[u32; 2], ()>> {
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
