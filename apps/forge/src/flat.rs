use crate::trim::{P2, Work};
use engine_core_mesh::v::*;

pub fn orient(a: P2, b: P2, c: P2) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

pub fn minus(a: P2, b: P2) -> P2 {
    [a[0] - b[0], a[1] - b[1]]
}

pub fn unit(a: P2) -> P2 {
    let l = a[0].hypot(a[1]).max(1e-15);
    [a[0] / l, a[1] / l]
}

pub fn within(rings: &[Vec<P2>], p: P2) -> bool {
    rings.iter().any(|r| (0..r.len()).filter(|i| { let (a, b) = (r[*i], r[(i + 1) % r.len()]); (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) }).count() % 2 == 1)
}

pub struct Bins {
    lo: P2,
    cell: f64,
    n: [usize; 2],
    at: Vec<Vec<u32>>,
}

impl Bins {
    pub fn new(boxes: &[(u32, P2, P2)]) -> Bins {
        let (lo, hi) = boxes.iter().fold(([f64::MAX; 2], [f64::MIN; 2]), |(l, h), b| ([l[0].min(b.1[0]), l[1].min(b.1[1])], [h[0].max(b.2[0]), h[1].max(b.2[1])]));
        let wide = (hi[0] - lo[0]).max(hi[1] - lo[1]).max(1e-9);
        let cell = wide / (boxes.len() as f64).sqrt().clamp(1.0, 400.0);
        let n = [0, 1].map(|k| ((hi[k] - lo[k]) / cell) as usize + 1);
        let mut b = Bins { lo, cell, n, at: vec![Vec::new(); n[0] * n[1]] };
        for (id, l, h) in boxes {
            let (i, j) = (b.of(*l), b.of(*h));
            (i[1]..=j[1]).for_each(|y| (i[0]..=j[0]).for_each(|x| b.at[y * n[0] + x].push(*id)));
        }
        b
    }
    pub fn of(&self, p: P2) -> [usize; 2] {
        [0, 1].map(|k| (((p[k] - self.lo[k]) / self.cell).max(0.0) as usize).min(self.n[k] - 1))
    }
    pub fn near(&self, l: P2, h: P2) -> Vec<u32> {
        let (i, j) = (self.of(l), self.of(h));
        let mut out: Vec<u32> = (i[1]..=j[1]).flat_map(|y| (i[0]..=j[0]).flat_map(move |x| self.at[y * self.n[0] + x].iter().copied())).collect();
        out.sort_unstable();
        out.dedup();
        out
    }
}

pub struct Flat {
    pub q: Vec<P2>,
    pub faces: Vec<u32>,
    pub bins: Bins,
}

impl Flat {
    pub fn new(w: &Work, x: &[V3; 3], through: bool) -> Flat {
        let q: Vec<P2> = w.p.iter().map(|p| [0, 1].map(|k| (0..3).map(|c| p[c] as f64 * x[k][c] as f64).sum())).collect();
        let faces: Vec<u32> = (0..w.tris.len() as u32).filter(|t| through || w.tris[*t as usize].iter().map(|i| dot(w.n[*i as usize], x[2])).sum::<f32>() > 0.01).collect();
        let boxes: Vec<(u32, P2, P2)> = faces.iter().map(|t| { let c = w.tris[*t as usize].map(|i| q[i as usize]); (*t, [0, 1].map(|k| c[0][k].min(c[1][k]).min(c[2][k])), [0, 1].map(|k| c[0][k].max(c[1][k]).max(c[2][k]))) }).collect();
        let bins = Bins::new(&boxes);
        Flat { q, faces, bins }
    }
    pub fn normal(&self, w: &Work, d: V3, p: P2) -> Option<V3> {
        self.bins.near(p, p).into_iter().filter_map(|t| {
            let i = w.tris[t as usize];
            let c = i.map(|i| self.q[i as usize]);
            let all = orient(c[0], c[1], c[2]);
            if all < 1e-12 {
                return None;
            }
            let b = [orient(c[1], c[2], p) / all, orient(c[2], c[0], p) / all, orient(c[0], c[1], p) / all];
            if b.iter().any(|x| *x < -1e-6) {
                return None;
            }
            let mix = |l: &[V3]| (0..3).fold([0f32; 3], |s, k| madd(s, l[i[k] as usize], b[k] as f32));
            Some((dot(mix(&w.p), d), norm_or(mix(&w.n), d)))
        }).max_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1)
    }
}

pub fn ears(p: &[P2]) -> Vec<[u32; 3]> {
    let mut l: Vec<u32> = (0..p.len() as u32).collect();
    let mut out = Vec::with_capacity(p.len());
    let at = |i: u32| p[i as usize];
    while l.len() > 3 {
        let n = l.len();
        let mut best = (f64::MIN, 0);
        for i in 0..n {
            let t = [l[(i + n - 1) % n], l[i], l[(i + 1) % n]];
            let [a, b, c] = t.map(at);
            let area = orient(a, b, c);
            let long = [minus(b, a), minus(c, b), minus(a, c)].iter().map(|d| d[0] * d[0] + d[1] * d[1]).fold(1e-300, f64::max);
            let shape = area / long;
            if shape <= best.0 {
                continue;
            }
            let free = area <= 0.0 || !l.iter().any(|q| !t.contains(q) && { let q = at(*q); q != a && q != b && q != c && orient(a, b, q) >= 0.0 && orient(b, c, q) >= 0.0 && orient(c, a, q) >= 0.0 });
            if free {
                best = (shape, i);
            }
        }
        let i = best.1;
        out.push([l[(i + n - 1) % n], l[i], l[(i + 1) % n]]);
        l.remove(i);
    }
    out.extend((l.len() == 3).then(|| [l[0], l[1], l[2]]));
    out
}
