use crate::cloth_patch::Patch;
use engine_core_base::fm;
use engine_core_mesh::noise::perlin;
use engine_core_mesh::v::*;
use std::collections::BTreeMap;

const STEPS: [f32; 5] = [0.0, 0.12, 0.3, 0.6, 1.0];
const HEIGHT: [f32; 4] = [1.0, 0.92, 0.6, 0.28];
const MOST: usize = 400_000;

pub struct Shirr {
    pub side: usize,
    pub each: f32,
    pub fade: f32,
    pub to: f32,
    pub deep: f32,
    pub seed: u32,
}

pub struct Skin {
    pub uv: Vec<V2>,
    pub tris: Vec<[u32; 3]>,
    pub shots: Vec<(Vec<V3>, Vec<V3>)>,
}

fn ramp(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a).max(1e-9)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Shirr {
    pub fn tight(&self, d: f32) -> f32 {
        self.to + (1.0 - self.to) * ramp(0.0, 1.0, d / self.fade)
    }

    fn wave(&self, s: f32, d: f32) -> f32 {
        let g = self.tight(d);
        let over = (1.0 / g - 1.0).max(0.0).sqrt() / std::f32::consts::PI;
        let base = self.each / self.to;
        let s = s + base * 0.3 * perlin([s / base * 0.31, 0.5, 0.0], self.seed);
        let t = d / self.fade;
        (0..4).map(|k| {
            let on = if k == 0 { 1.0 } else { ramp(STEPS[k] * 0.55, STEPS[k] * 1.25, t) } * if k == 3 { 1.0 } else { 1.0 - ramp(STEPS[k + 1] * 0.55, STEPS[k + 1] * 1.25, t) };
            let long = base * (1u32 << k) as f32;
            let x = s / long * std::f32::consts::TAU;
            let most = 1.0 + 0.35 * perlin([s / long * 0.43, 2.0 + k as f32, 0.0], self.seed + 1);
            on.sqrt() * HEIGHT[k] * over * long * g * most * (fm::sinf(x) + 0.12 * fm::sinf(2.0 * x + 0.6))
        }).sum::<f32>() * self.deep
    }

    fn need(&self, d: f32) -> f32 {
        let k = (1..4).filter(|k| d / self.fade > STEPS[*k] * 1.25).count();
        if d > self.fade { f32::MAX } else { self.each / self.to * (1u32 << k) as f32 / 6.0 }
    }
}

pub fn along(line: &[V2], q: V2) -> (f32, f32) {
    let (mut best, mut run) = ((f32::MAX, 0.0), 0.0);
    for w in line.windows(2) {
        let (e, p) = ([w[1][0] - w[0][0], w[1][1] - w[0][1]], [q[0] - w[0][0], q[1] - w[0][1]]);
        let l2 = (e[0] * e[0] + e[1] * e[1]).max(1e-12);
        let t = ((p[0] * e[0] + p[1] * e[1]) / l2).clamp(0.0, 1.0);
        let d = (p[0] - e[0] * t).hypot(p[1] - e[1] * t);
        if d < best.0 {
            best = (d, run + t * l2.sqrt());
        }
        run += l2.sqrt();
    }
    best
}

fn bulge(a: (V3, V3), b: (V3, V3)) -> (V3, V3) {
    let m = mul(add(a.0, b.0), 0.5);
    let drop = |p: V3, n: V3| madd(m, n, -dot(sub(m, p), n));
    let soft = mul(add(drop(a.0, a.1), drop(b.0, b.1)), 0.5);
    (lerp(m, soft, 0.7), norm_or(add(a.1, b.1), a.1))
}

pub fn gather(patch: &Patch, pull: &Shirr, shots: Vec<Vec<V3>>) -> Skin {
    let line: Vec<V2> = patch.sides[pull.side].iter().map(|i| patch.uv[*i as usize]).collect();
    let mut out = Skin { uv: patch.uv.clone(), tris: patch.tris.clone(), shots: Vec::new() };
    let flat = |t: &[[u32; 3]]| t.iter().flatten().copied().collect::<Vec<u32>>();
    out.shots = shots.into_iter().map(|p| { let n = crate::morph::smooth_normals(&p, &flat(&patch.tris)); (p, n) }).collect();
    let mut at: Vec<(f32, f32)> = out.uv.iter().map(|q| along(&line, *q)).collect();
    for _ in 0..12 {
        let mut cut: BTreeMap<(u32, u32), u32> = BTreeMap::new();
        for t in &out.tris {
            for k in 0..3 {
                let (a, b) = (t[k].min(t[(k + 1) % 3]), t[k].max(t[(k + 1) % 3]));
                let (p, q) = (out.uv[a as usize], out.uv[b as usize]);
                let long = (p[0] - q[0]).hypot(p[1] - q[1]);
                if long > pull.need(at[a as usize].0.min(at[b as usize].0)) * 1.4 {
                    cut.entry((a, b)).or_insert(0);
                }
            }
        }
        if cut.is_empty() || out.tris.len() > MOST {
            break;
        }
        for ((a, b), id) in cut.iter_mut() {
            *id = out.uv.len() as u32;
            let (p, q) = (out.uv[*a as usize], out.uv[*b as usize]);
            let m = [(p[0] + q[0]) * 0.5, (p[1] + q[1]) * 0.5];
            out.uv.push(m);
            at.push(along(&line, m));
            for (pos, nrm) in &mut out.shots {
                let (x, n) = bulge((pos[*a as usize], nrm[*a as usize]), (pos[*b as usize], nrm[*b as usize]));
                pos.push(x);
                nrm.push(n);
            }
        }
        let mut next = Vec::with_capacity(out.tris.len() * 2);
        for t in &out.tris {
            let m: Vec<Option<u32>> = (0..3).map(|k| cut.get(&(t[k].min(t[(k + 1) % 3]), t[k].max(t[(k + 1) % 3]))).copied()).collect();
            match (m[0], m[1], m[2]) {
                (None, None, None) => next.push(*t),
                (Some(a), Some(b), Some(c)) => next.extend([[t[0], a, c], [a, t[1], b], [c, b, t[2]], [a, b, c]]),
                _ => {
                    let k = if m.iter().flatten().count() == 1 { m.iter().position(Option::is_some).unwrap_or(0) } else { (m.iter().position(Option::is_none).unwrap_or(0) + 1) % 3 };
                    let (p, q, r) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
                    let x = m[k].unwrap_or(p);
                    match m[(k + 1) % 3] {
                        None => next.extend([[p, x, r], [x, q, r]]),
                        Some(y) => next.extend([[p, x, r], [x, q, y], [x, y, r]]),
                    }
                }
            }
        }
        out.tris = next;
    }
    let idx = flat(&out.tris);
    for (pos, nrm) in &mut out.shots {
        for (i, (d, s)) in at.iter().enumerate() {
            if *d < pull.fade {
                pos[i] = madd(pos[i], nrm[i], pull.wave(*s, *d));
            }
        }
        *nrm = crate::morph::smooth_normals(pos, &idx);
    }
    out
}
