use crate::ray::Bvh;
use crate::stroke::Stroke;
use engine_core_mesh::v::*;

pub struct Way {
    pub p: Vec<V3>,
    pub s: Vec<f32>,
    pub r: Vec<f32>,
    pub d: Vec<f32>,
    pub lo: V3,
    pub hi: V3,
    pub big: f32,
    far: Vec<(V3, f32)>,
}

const SPAN: usize = 10;

fn lerp_list(v: &[f32], t: f32) -> f32 {
    if v.len() < 2 {
        return v.first().copied().unwrap_or(0.0);
    }
    let x = t.clamp(0.0, 1.0) * (v.len() - 1) as f32;
    let i = (x as usize).min(v.len() - 2);
    v[i] + (v[i + 1] - v[i]) * (x - i as f32)
}

pub struct Hint<'a> {
    pub bvh: &'a Bvh,
    pub diag: f32,
}

impl Way {
    pub fn new(o: &Stroke, path: &[V3], ray: Option<V3>, h: &Hint) -> Option<Way> {
        let big = o.r.iter().copied().fold(0f32, f32::max);
        let small = o.r.iter().copied().fold(f32::INFINITY, f32::min).max(big * 0.15);
        let total: f32 = path.windows(2).map(|w| dist(w[0], w[1])).sum();
        let step = (small * 0.3).max(big * 0.2).max(total / 4000.0);
        let mut p: Vec<V3> = Vec::new();
        for (i, a) in path.iter().enumerate() {
            let n = path.get(i + 1).map_or(1, |b| ((dist(*a, *b) / step).ceil() as usize).max(1));
            p.extend((0..n).map(|k| path.get(i + 1).map_or(*a, |b| lerp(*a, *b, k as f32 / n as f32))));
        }
        if o.snap {
            p = p.into_iter().filter_map(|q| match ray {
                Some(d) => h.bvh.hit(madd(q, d, -h.diag * 2.0), d, 0.0, h.diag * 5.0).map(|x| madd(madd(q, d, -h.diag * 2.0), d, x.t)),
                None => h.bvh.nearest(q, h.diag * 2.0).map(|x| x.1),
            }).collect();
        }
        if p.is_empty() {
            return None;
        }
        let mut s = vec![0f32];
        for w in p.windows(2) {
            s.push(s[s.len() - 1] + dist(w[0], w[1]));
        }
        let all = s[s.len() - 1].max(1e-9);
        let at = |l: &[f32]| -> Vec<f32> { s.iter().map(|x| lerp_list(l, x / all)).collect() };
        let (r, d) = (at(&o.r), at(&o.depth));
        let (lo, hi) = p.iter().fold((p[0], p[0]), |(l, h), q| (vmin(l, *q), vmax(h, *q)));
        let far = (0..(p.len() - 1).div_ceil(SPAN)).map(|k| {
            let l = &p[k * SPAN..=((k + 1) * SPAN).min(p.len() - 1)];
            let c = mul(l.iter().fold([0.0; 3], |s, x| add(s, *x)), 1.0 / l.len() as f32);
            (c, l.iter().map(|x| dist(*x, c)).fold(0f32, f32::max))
        }).collect();
        Some(Way { p, s, r, d, lo: sub(lo, [big; 3]), hi: add(hi, [big; 3]), big, far })
    }

    pub fn near(&self, q: V3) -> (f32, usize, f32) {
        let mut best = (f32::INFINITY, 0usize, 0f32);
        if self.p.len() == 1 {
            return (dist(q, self.p[0]) / self.r[0].max(1e-9), 0, 0.0);
        }
        for (k, (c, s)) in self.far.iter().enumerate() {
            if (dist(q, *c) - s) / self.big >= best.0 {
                continue;
            }
            for i in k * SPAN..((k + 1) * SPAN).min(self.p.len() - 1) {
                let e = sub(self.p[i + 1], self.p[i]);
                let t = (dot(sub(q, self.p[i]), e) / dot(e, e).max(1e-20)).clamp(0.0, 1.0);
                let d = dist(q, madd(self.p[i], e, t)) / (self.r[i] + (self.r[i + 1] - self.r[i]) * t).max(1e-9);
                if d < best.0 {
                    best = (d, i, t);
                }
            }
        }
        best
    }

    pub fn mix(&self, l: &[f32], i: usize, t: f32) -> f32 {
        l.get(i + 1).map_or(l[i], |b| l[i] + (b - l[i]) * t)
    }

    pub fn point(&self, i: usize, t: f32) -> V3 {
        self.p.get(i + 1).map_or(self.p[i], |b| lerp(self.p[i], *b, t))
    }

    pub fn tangent(&self, i: usize) -> V3 {
        if self.p.len() < 2 { [0.0; 3] } else { let i = i.min(self.p.len() - 2); norm(sub(self.p[i + 1], self.p[i])) }
    }

    pub fn inside(&self, p: V3, pad: f32) -> bool {
        (0..3).all(|k| p[k] >= self.lo[k] - pad && p[k] <= self.hi[k] + pad)
    }
}

pub fn ways_of(o: &Stroke, h: &Hint) -> Vec<(Way, V3, V3)> {
    let mut sides: Vec<(Vec<V3>, Option<V3>, V3, V3)> = vec![(o.path.clone(), o.ray, o.mv, o.rot)];
    for &(k, c) in &o.mirror {
        for (p, ray, mv, rot) in sides.clone() {
            let flip = |mut v: V3, c: f32| { v[k] = 2.0 * c - v[k]; v };
            let mut r2 = mul(rot, -1.0);
            r2[k] = rot[k];
            sides.push((p.iter().map(|q| flip(*q, c)).collect(), ray.map(|d| flip(d, 0.0)), flip(mv, 0.0), r2));
        }
    }
    sides.into_iter().filter_map(|(p, ray, mv, rot)| Way::new(o, &p, ray, h).map(|w| (w, mv, rot))).collect()
}
