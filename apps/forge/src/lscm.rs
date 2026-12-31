use crate::digest::Sink;
use engine_core_mesh::v::*;

pub const ARAP_ITERS: u32 = 8;

#[derive(Clone)]
pub struct Flat {
    pub uv: Vec<[f32; 2]>,
    pub conformal: bool,
    pub flips: usize,
    pub stretch: (f32, f32),
    pub sprawl: f32,
    pub reach: f32,
}

impl Flat {
    pub fn bad(&self) -> bool {
        self.flips > 0 || self.stretch.1 > 6.0 * self.stretch.0.max(1e-6) || self.sprawl > 40.0 || self.reach > 3.0 && self.stretch.1 > 2.0 * self.stretch.0.max(1e-6)
    }
}

fn sprawl(uv: &[[f32; 2]], area: f32) -> f32 {
    let (lo, hi) = uv.iter().fold(([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]), |(l, h), p| ([l[0].min(p[0]), l[1].min(p[1])], [h[0].max(p[0]), h[1].max(p[1])]));
    if uv.is_empty() || area <= 0.0 { 1.0 } else { (hi[0] - lo[0]) * (hi[1] - lo[1]) / area }
}

fn reach(pos: &[V3], uv: &[[f32; 2]]) -> f32 {
    let (lo, hi) = pos.iter().fold(([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]), |(l, h), p| (vmin(l, *p), vmax(h, *p)));
    let (a, b) = uv.iter().fold(([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]), |(l, h), p| ([l[0].min(p[0]), l[1].min(p[1])], [h[0].max(p[0]), h[1].max(p[1])]));
    if pos.is_empty() { 1.0 } else { (b[0] - a[0]).hypot(b[1] - a[1]) / dist(lo, hi).max(1e-9) }
}

pub(crate) fn local(p: [V3; 3]) -> [[f64; 2]; 3] {
    let (e1, e2) = (sub(p[1], p[0]), sub(p[2], p[0]));
    let l = len(e1) as f64;
    if l < 1e-20 {
        return [[0.0; 2]; 3];
    }
    let x = dot(e2, e1) as f64 / l;
    let y = (dot(e2, e2) as f64 - x * x).max(0.0).sqrt();
    [[0.0, 0.0], [l, 0.0], [x, y]]
}

fn coeffs(pos: &[V3], tris: &[[u32; 3]]) -> Vec<[[f64; 2]; 3]> {
    tris.iter().map(|t| {
        let q = local(t.map(|v| pos[v as usize]));
        let area2 = (q[1][0] * q[2][1]).abs();
        if area2 < 1e-24 {
            return [[0.0; 2]; 3];
        }
        let k = 1.0 / area2.sqrt();
        [[(q[2][0] - q[1][0]) * k, (q[2][1] - q[1][1]) * k], [(q[0][0] - q[2][0]) * k, (q[0][1] - q[2][1]) * k], [(q[1][0] - q[0][0]) * k, (q[1][1] - q[0][1]) * k]]
    }).collect()
}

fn signed_area(a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> f32 {
    0.5 * ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]))
}

fn quality(pos: &[V3], tris: &[[u32; 3]], uv: &[[f32; 2]]) -> (usize, f32, f32, f32, f32) {
    let (mut a3, mut a2) = (0f64, 0f64);
    let mut ratios: Vec<(f32, f32)> = Vec::with_capacity(tris.len());
    let mut flips = 0;
    for t in tris {
        let p = t.map(|v| pos[v as usize]);
        let s3 = 0.5 * len(cross(sub(p[1], p[0]), sub(p[2], p[0])));
        let s2 = signed_area(uv[t[0] as usize], uv[t[1] as usize], uv[t[2] as usize]);
        if s3 > 1e-14 {
            if s2 <= 0.0 {
                flips += 1;
            }
            ratios.push((s2.abs() / s3, s3));
            a3 += s3 as f64;
            a2 += s2.abs() as f64;
        }
    }
    let k = if a3 > 0.0 { ((a2 / a3) as f32).max(1e-20) } else { 1.0 };
    ratios.sort_by(|x, y| x.0.total_cmp(&y.0));
    let at = |share: f64| -> f32 {
        let mut acc = 0f64;
        for (r, s) in &ratios {
            acc += *s as f64;
            if acc >= share * a3 {
                return r / k;
            }
        }
        ratios.last().map(|r| r.0 / k).unwrap_or(1.0)
    };
    (flips, at(0.05), at(0.95), a3 as f32, a2 as f32)
}

fn project(pos: &[V3], tris: &[[u32; 3]]) -> Vec<[f32; 2]> {
    let n = norm_or(tris.iter().fold([0f32; 3], |s, t| add(s, cross(sub(pos[t[1] as usize], pos[t[0] as usize]), sub(pos[t[2] as usize], pos[t[0] as usize])))), Y);
    let x = perp(n);
    let y = cross(n, x);
    pos.iter().map(|p| [dot(*p, x), dot(*p, y)]).collect()
}

fn level(pos: &[V3], tris: &[[u32; 3]]) -> Option<Flat> {
    let uv = project(pos, tris);
    let (mut all, mut off) = (0f64, 0f64);
    for t in tris {
        let p = t.map(|v| pos[v as usize]);
        let s3 = 0.5 * len(cross(sub(p[1], p[0]), sub(p[2], p[0])));
        all += s3 as f64;
        if signed_area(uv[t[0] as usize], uv[t[1] as usize], uv[t[2] as usize]) < s3 * 0.95 {
            off += s3 as f64;
        }
    }
    (all > 0.0 && off <= all * 1e-4).then(|| Flat { flips: 0, ..flatten_by_projection(pos, tris) })
}

static FLAT: crate::solid::Memo<std::sync::Arc<Flat>> = crate::solid::Memo::new();

pub fn trim() {
    FLAT.trim(3);
}

pub fn flatten(pos: &[V3], tris: &[[u32; 3]]) -> Flat {
    let mut h = crate::digest::Hash::default();
    pos.iter().flatten().for_each(|x| h.word(x.to_bits()));
    h.word(u32::MAX);
    tris.iter().flatten().for_each(|x| h.word(*x));
    (*FLAT.of(h.end(), || std::sync::Arc::new(spread(pos, tris)))).clone()
}

fn spread(pos: &[V3], tris: &[[u32; 3]]) -> Flat {
    if let Some(l) = level(pos, tris) {
        return l;
    }
    let n = pos.len();
    let finish = |mut uv: Vec<[f32; 2]>, conformal: bool| -> Flat {
        let (flips, lo, hi, a3, a2) = quality(pos, tris, &uv);
        let k = if a2 > 0.0 { (a3 / a2).sqrt() } else { 1.0 };
        for p in &mut uv {
            *p = [p[0] * k, p[1] * k];
        }
        let (sprawl, reach) = (sprawl(&uv, a3), reach(pos, &uv));
        Flat { uv, conformal, flips, stretch: (lo, hi), sprawl, reach }
    };
    if n < 3 || tris.is_empty() {
        return finish(project(pos, tris), false);
    }
    let far = |from: usize| (0..n).max_by(|i, j| dist(pos[*i], pos[from]).total_cmp(&dist(pos[*j], pos[from])).then(j.cmp(i))).unwrap_or(0);
    let a = far(0);
    let b = far(a);
    let span = dist(pos[a], pos[b]) as f64;
    if a == b || span < 1e-12 {
        return finish(project(pos, tris), false);
    }
    let w = coeffs(pos, tris);
    let apply = |x: &[f64], out: &mut [f64]| {
        for (t, tri) in tris.iter().enumerate() {
            let (mut re, mut im) = (0.0, 0.0);
            for k in 0..3 {
                let v = tri[k] as usize;
                re += w[t][k][0] * x[v] - w[t][k][1] * x[n + v];
                im += w[t][k][1] * x[v] + w[t][k][0] * x[n + v];
            }
            out[t * 2] = re;
            out[t * 2 + 1] = im;
        }
    };
    let apply_t = |r: &[f64], out: &mut [f64]| {
        out.fill(0.0);
        for (t, tri) in tris.iter().enumerate() {
            for k in 0..3 {
                let v = tri[k] as usize;
                out[v] += w[t][k][0] * r[t * 2] + w[t][k][1] * r[t * 2 + 1];
                out[n + v] += -w[t][k][1] * r[t * 2] + w[t][k][0] * r[t * 2 + 1];
            }
        }
        for v in [a, b] {
            out[v] = 0.0;
            out[n + v] = 0.0;
        }
    };
    let start = project(pos, tris);
    let (pa, pb) = (start[a], start[b]);
    let (dx, dy) = ((pb[0] - pa[0]) as f64, (pb[1] - pa[1]) as f64);
    let l = (dx * dx + dy * dy).sqrt().max(1e-20);
    let (cs, sn) = (dx / l * span / l, -dy / l * span / l);
    let mut x = vec![0f64; 2 * n];
    for v in 0..n {
        let (px, py) = ((start[v][0] - pa[0]) as f64, (start[v][1] - pa[1]) as f64);
        x[v] = px * cs - py * sn;
        x[n + v] = px * sn + py * cs;
    }
    (x[a], x[n + a], x[b], x[n + b]) = (0.0, 0.0, span, 0.0);
    let mut diag = vec![0f64; 2 * n];
    for (t, tri) in tris.iter().enumerate() {
        for k in 0..3 {
            let d = w[t][k][0] * w[t][k][0] + w[t][k][1] * w[t][k][1];
            diag[tri[k] as usize] += d;
            diag[n + tri[k] as usize] += d;
        }
    }
    let m = tris.len() * 2;
    let (mut res, mut g, mut z, mut p, mut ap, mut tmp) = (vec![0f64; m], vec![0f64; 2 * n], vec![0f64; 2 * n], vec![0f64; 2 * n], vec![0f64; 2 * n], vec![0f64; m]);
    apply(&x, &mut res);
    apply_t(&res, &mut g);
    let precond = |g: &[f64], z: &mut [f64]| {
        for i in 0..2 * n {
            z[i] = if diag[i] > 0.0 { g[i] / diag[i] } else { 0.0 };
        }
    };
    precond(&g, &mut z);
    p.copy_from_slice(&z);
    let mut gz: f64 = g.iter().zip(&z).map(|(a, b)| a * b).sum();
    let gz0 = gz.max(1e-300);
    let iters = (20 * n).clamp(200, 20_000);
    for _ in 0..iters {
        if gz <= gz0 * 1e-16 {
            break;
        }
        apply(&p, &mut tmp);
        apply_t(&tmp, &mut ap);
        let pap: f64 = p.iter().zip(&ap).map(|(a, b)| a * b).sum();
        if pap <= 0.0 {
            break;
        }
        let alpha = gz / pap;
        for i in 0..2 * n {
            x[i] -= alpha * p[i];
            g[i] -= alpha * ap[i];
        }
        precond(&g, &mut z);
        let next: f64 = g.iter().zip(&z).map(|(a, b)| a * b).sum();
        let beta = next / gz;
        gz = next;
        for i in 0..2 * n {
            p[i] = z[i] + beta * p[i];
        }
    }
    let mut uv: Vec<[f32; 2]> = (0..n).map(|v| [x[v] as f32, x[n + v] as f32]).collect();
    if uv.iter().flatten().any(|c| !c.is_finite()) {
        return finish(start, false);
    }
    let (flips, lo, hi, a3, a2) = quality(pos, tris, &uv);
    if flips == 0 && a2 > 0.0 {
        let k = (a3 / a2).sqrt();
        uv.iter_mut().for_each(|p| *p = [p[0] * k, p[1] * k]);
        if let Some(r) = crate::arap::relax(pos, tris, &uv, ARAP_ITERS) {
            let (f2, lo2, hi2, _, _) = quality(pos, tris, &r);
            if f2 == 0 && hi2 / lo2.max(1e-6) < hi / lo.max(1e-6) {
                uv = r;
            }
        }
    }
    finish(uv, true)
}

pub fn flatten_by_projection(pos: &[V3], tris: &[[u32; 3]]) -> Flat {
    let mut uv = project(pos, tris);
    let (flips, lo, hi, a3, a2) = quality(pos, tris, &uv);
    let k = if a2 > 0.0 { (a3 / a2).sqrt() } else { 1.0 };
    for p in &mut uv {
        *p = [p[0] * k, p[1] * k];
    }
    let (sprawl, reach) = (sprawl(&uv, a3), reach(pos, &uv));
    Flat { uv, conformal: false, flips, stretch: (lo, hi), sprawl, reach }
}
