use engine_core_mesh::topo;
use engine_core_mesh::v::*;
use engine_core_trace::tri::{TriBvh, closest_on_tri};

pub struct Wall {
    bvh: TriBvh,
    tris: Vec<[V3; 3]>,
    was: Option<Vec<[V3; 3]>>,
    idx: Vec<[u32; 3]>,
    next: Vec<[u32; 3]>,
    soft: Vec<V3>,
    open: Vec<bool>,
    lo: V3,
    hi: V3,
    pub grip: f32,
    pub pad: f32,
    pub limp: bool,
    pub yields: bool,
}

#[derive(Clone, Copy)]
pub struct Place {
    pub now: Xf,
    pub next: Xf,
    pub back: [Xf; 2],
    pub live: bool,
}

impl Place {
    pub fn new(now: Xf, next: Xf) -> Place {
        match (now.inverse(), next.inverse()) {
            (Some(a), Some(b)) if now.det() > 1e-9 && next.det() > 1e-9 => Place { now, next, back: [a, b], live: true },
            _ => Place { now, next, back: [Xf::ID; 2], live: false },
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Touch {
    pub wall: u32,
    pub tri: u32,
    pub from: V3,
    pub to: V3,
    pub n: V3,
    pub gap: f32,
}

fn face(t: &[V3; 3]) -> V3 {
    norm_or(cross(sub(t[1], t[0]), sub(t[2], t[0])), Y)
}

fn bounds(t: &[[V3; 3]]) -> (V3, V3) {
    t.iter().flatten().fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), p| (vmin(l, *p), vmax(h, *p)))
}

fn bary(p: V3, t: &[V3; 3]) -> V3 {
    let (a, b, c) = (sub(t[1], t[0]), sub(t[2], t[0]), sub(p, t[0]));
    let (d00, d01, d11, d20, d21) = (dot(a, a), dot(a, b), dot(b, b), dot(c, a), dot(c, b));
    let den = d00 * d11 - d01 * d01;
    if den.abs() < 1e-20 {
        return [1.0, 0.0, 0.0];
    }
    let (v, w) = ((d11 * d20 - d01 * d21) / den, (d00 * d21 - d01 * d20) / den);
    [1.0 - v - w, v, w]
}

impl Wall {
    pub fn new(tris: Vec<[V3; 3]>, grip: f32) -> Wall {
        let w = topo::weld(tris.as_flattened(), 1e-6);
        let idx: Vec<[u32; 3]> = (0..tris.len()).map(|t| [0, 1, 2].map(|k| w.class[t * 3 + k])).collect();
        let mut sides: Vec<(u32, u32, u32, u32)> = idx.iter().enumerate().flat_map(|(t, v)| (0..3).map(move |k| { let (a, b) = (v[k], v[(k + 1) % 3]); (a.min(b), a.max(b), t as u32, k as u32) })).collect();
        sides.sort_unstable();
        let mut next = vec![[u32::MAX; 3]; tris.len()];
        for s in sides.chunk_by(|a, b| a.0 == b.0 && a.1 == b.1) {
            if let [a, b] = s {
                next[a.2 as usize][a.3 as usize] = b.2;
                next[b.2 as usize][b.3 as usize] = a.2;
            }
        }
        let flat: Vec<u32> = (0..tris.len() as u32 * 3).collect();
        let (part, n) = topo::components(&flat, &w.class, w.n);
        let (mut free, mut all) = (vec![0u32; n], vec![0u32; n]);
        for (t, k) in next.iter().zip(&part) {
            free[*k as usize] += t.iter().filter(|x| **x == u32::MAX).count() as u32;
            all[*k as usize] += 3;
        }
        let open = part.iter().map(|k| free[*k as usize] * 50 > all[*k as usize]).collect();
        let (lo, hi) = bounds(&tris);
        let mut o = Wall { bvh: TriBvh::build(&tris), tris, was: None, idx, next, soft: vec![[0.0; 3]; w.n], open, lo, hi, grip, pad: 0.0, limp: false, yields: false };
        o.bend();
        o
    }

    pub fn bent(tris: Vec<[V3; 3]>, grip: f32) -> Wall {
        let mut w = Wall::new(tris, grip);
        w.was = Some(w.tris.clone());
        w
    }

    fn bend(&mut self) {
        self.soft.fill([0.0; 3]);
        for (t, v) in self.tris.iter().zip(&self.idx) {
            let n = face(t);
            for k in 0..3 {
                let (a, b) = (norm_or(sub(t[(k + 1) % 3], t[k]), X), norm_or(sub(t[(k + 2) % 3], t[k]), X));
                let c = dot(a, b).clamp(-1.0, 1.0);
                let wide = engine_core_base::fm::atan2f(len(cross(a, b)), c);
                self.soft[v[k] as usize] = madd(self.soft[v[k] as usize], n, wide);
            }
        }
    }

    pub fn reshape(&mut self, tris: impl Iterator<Item = [V3; 3]>) {
        let new: Vec<[V3; 3]> = tris.collect();
        if new.len() != self.tris.len() {
            return;
        }
        let same = new.iter().flatten().zip(self.tris.iter().flatten()).all(|(a, b)| { let d = sub(*a, *b); dot(d, d) < 4e-8 });
        if same && self.lo[0] <= self.hi[0] {
            self.was = None;
            return;
        }
        self.was = Some(std::mem::replace(&mut self.tris, new));
        self.bvh = TriBvh::build(&self.tris);
        (self.lo, self.hi) = bounds(&self.tris);
        self.bend();
    }

    pub fn park(&mut self) {
        (self.lo, self.hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    }

    pub fn bends(&self) -> bool {
        self.was.is_some()
    }

    pub fn is_empty(&self) -> bool {
        self.tris.is_empty() || self.lo[0] > self.hi[0]
    }

    pub fn bounds(&self) -> (V3, V3) {
        (self.lo, self.hi)
    }

    fn normal(&self, t: usize, at: V3) -> V3 {
        let b = bary(at, &self.tris[t]);
        const E: f32 = 1e-3;
        let n = face(&self.tris[t]);
        let (many, edge) = (0..3).fold((0, 0), |(m, e), k| if b[k] < E { (m + 1, k) } else { (m, e) });
        match many {
            0 => n,
            1 => match self.next[t][(edge + 1) % 3] {
                u32::MAX => n,
                o => norm_or(add(n, face(&self.tris[o as usize])), n),
            },
            _ => {
                let k = (0..3).max_by(|x, y| b[*x].total_cmp(&b[*y])).unwrap_or(0);
                norm_or(self.soft[self.idx[t][k] as usize], n)
            }
        }
    }

    pub fn near(&self, lo: V3, hi: V3) -> bool {
        (0..3).all(|a| lo[a] <= self.hi[a] && hi[a] >= self.lo[a])
    }

    pub fn ray(&self, p: V3, d: V3, most: f32) -> Option<f32> {
        self.bvh.hit(p, d, 0.0, most).map(|h| h.t)
    }

    pub fn inside(&self, p: V3) -> bool {
        let d = norm([0.2173, 0.9341, 0.1457]);
        let (mut from, mut n) = (0.0f32, 0u32);
        while let Some(h) = self.bvh.hit(p, d, from, f32::MAX) {
            n += 1;
            from = h.t * (1.0 + 1e-6) + 1e-7;
            if n > 200 {
                break;
            }
        }
        n % 2 == 1
    }

    pub fn feel(&self, own: u32, at: &Place, was: V3, p: V3, reach: f32, thick: f32) -> Option<Touch> {
        if !at.live {
            return None;
        }
        let (a, b) = (at.back[0].point(was), at.back[1].point(p));
        let (l, h) = (vmin(a, b), vmax(a, b));
        if (0..3).any(|k| h[k] < self.lo[k] - reach || l[k] > self.hi[k] + reach) {
            return None;
        }
        let way = sub(b, a);
        let far = len(way);
        let crossed = if far > thick * 0.25 && self.was.is_none() {
            let d = mul(way, 1.0 / far);
            let o = madd(a, d, -thick);
            self.bvh.hit(o, d, 0.0, far + thick * 2.0).and_then(|h| {
                let n = face(&self.tris[h.tri as usize]);
                let side = dot(d, n);
                (side < 0.0 || self.open[h.tri as usize]).then(|| (h.tri as usize, madd(o, d, h.t), if side < 0.0 { n } else { mul(n, -1.0) }))
            })
        } else {
            None
        };
        let (t, c, n, gap) = match crossed {
            Some((t, c, n)) => (t, c, n, dot(sub(b, c), n)),
            None => {
                let (t, c, _) = self.bvh.nearest(b, reach)?;
                let t = t as usize;
                let (away, mut n) = (sub(b, c), self.normal(t, c));
                if self.open[t] && dot(sub(a, c), n) < 0.0 {
                    n = mul(n, -1.0);
                }
                let (l, out) = (len(away), dot(away, n) >= 0.0);
                if l > thick * 0.05 {
                    n = mul(away, if out { 1.0 } else { -1.0 } / l);
                }
                (t, c, n, if out { l } else { -l })
            }
        };
        let old = match &self.was {
            Some(w) => {
                let k = bary(c, &self.tris[t]);
                let w = &w[t];
                add(add(mul(w[0], k[0]), mul(w[1], k[1])), mul(w[2], k[2]))
            }
            None => c,
        };
        Some(Touch { wall: own, tri: t as u32, from: at.now.point(old), to: at.next.point(c), n: norm_or(at.next.normal(n), Y), gap })
    }

    pub fn closest(&self, p: V3, reach: f32) -> Option<(usize, V3)> {
        self.bvh.nearest(p, reach).map(|(t, c, _)| (t as usize, c))
    }

    pub fn tri(&self, t: usize) -> [V3; 3] {
        self.tris[t]
    }

    pub fn shares(&self, p: V3, t: usize) -> V3 {
        bary(closest_on_tri(p, &self.tris[t]), &self.tris[t])
    }
}
