use engine_core_base::fm;
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, topo};

pub struct Faces {
    pub quads: Vec<[u32; 4]>,
    pub tris: Vec<[u32; 3]>,
    pub pos: Vec<V3>,
}

pub fn faces(m: &Mesh) -> Faces {
    let w = topo::weld(&m.pos, 0.0);
    let c = |v: usize| w.class[v];
    let (mut quads, mut tris) = (Vec::new(), Vec::new());
    let mut t = 0;
    while t < m.nt() {
        let [a, b, cc] = m.tri(t);
        if t + 1 < m.nt() {
            let [a2, c2, d] = m.tri(t + 1);
            if c(a2) == c(a) && c(c2) == c(cc) && c(d) != c(b) && c(d) != c(a) && c(d) != c(cc) {
                quads.push([c(a), c(b), c(cc), c(d)]);
                t += 2;
                continue;
            }
        }
        tris.push([c(a), c(b), c(cc)]);
        t += 1;
    }
    Faces { quads, tris, pos: w.rep.iter().map(|r| m.pos[*r as usize]).collect() }
}

#[derive(Clone, Debug, Default)]
pub struct Quality {
    pub quads: usize,
    pub tris: usize,
    pub inner: usize,
    pub regular: f32,
    pub val3: usize,
    pub val5: usize,
    pub val6: usize,
    pub ang_mean: f32,
    pub ang_p95: f32,
    pub ang_max: f32,
    pub aspect_p95: f32,
    pub edge_cv: f32,
    pub edge_mean: f32,
    pub open_edges: usize,
    pub nonmanifold_edges: usize,
    pub flipped_edges: usize,
    pub folded: usize,
    pub nonmanifold_at: Vec<V3>,
    pub open_at: Vec<V3>,
}

fn ang(a: V3, b: V3, c: V3) -> f32 {
    let (u, v) = (norm_or(sub(a, b), X), norm_or(sub(c, b), Y));
    fm::acosf(dot(u, v).clamp(-1.0, 1.0)).to_degrees()
}

fn pct(v: &mut [f32], p: usize) -> f32 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(f32::total_cmp);
    v[(v.len() * p / 100).min(v.len() - 1)]
}

pub fn quality(f: &Faces) -> Quality {
    let n = f.pos.len();
    let mut half: Vec<(u32, u32, bool)> = Vec::new();
    let polys = f.quads.iter().map(|q| &q[..]).chain(f.tris.iter().map(|t| &t[..]));
    for p in polys {
        for i in 0..p.len() {
            let (a, b) = (p[i], p[(i + 1) % p.len()]);
            if a != b {
                half.push((a.min(b), a.max(b), a < b));
            }
        }
    }
    half.sort_unstable();
    let (mut open, mut nonman, mut flipped) = (0, 0, 0);
    let (mut nonmanifold_at, mut open_at) = (Vec::new(), Vec::new());
    let mid = |a: usize, b: usize| mul(add(f.pos[a], f.pos[b]), 0.5);
    let mut deg = vec![0u32; n];
    let mut border = vec![false; n];
    let mut lens: Vec<f32> = Vec::new();
    let mut i = 0;
    while i < half.len() {
        let mut j = i;
        while j < half.len() && half[j].0 == half[i].0 && half[j].1 == half[i].1 {
            j += 1;
        }
        let (a, b) = (half[i].0 as usize, half[i].1 as usize);
        deg[a] += 1;
        deg[b] += 1;
        lens.push(dist(f.pos[a], f.pos[b]));
        match j - i {
            1 => {
                open += 1;
                if open_at.len() < 8 {
                    open_at.push(mid(a, b));
                }
                border[a] = true;
                border[b] = true;
            }
            2 => {
                if half[i].2 == half[i + 1].2 {
                    flipped += 1;
                }
            }
            _ => {
                nonman += 1;
                if nonmanifold_at.len() < 8 {
                    nonmanifold_at.push(mid(a, b));
                }
            }
        }
        i = j;
    }
    let inner: Vec<u32> = (0..n).filter(|k| !border[*k] && deg[*k] > 0).map(|k| deg[k]).collect();
    let mut folded = 0;
    for q in &f.quads {
        let p = q.map(|v| f.pos[v as usize]);
        let tn = |a: V3, b: V3, c: V3| cross(sub(b, a), sub(c, a));
        if dot(tn(p[0], p[1], p[2]), tn(p[0], p[2], p[3])) < 0.0 || dot(tn(p[1], p[2], p[3]), tn(p[1], p[3], p[0])) < 0.0 {
            folded += 1;
        }
    }
    let mut devs: Vec<f32> = Vec::with_capacity(f.quads.len() * 4);
    let mut aspect: Vec<f32> = Vec::with_capacity(f.quads.len());
    for q in &f.quads {
        let p = q.map(|v| f.pos[v as usize]);
        let mut e = [0f32; 4];
        for k in 0..4 {
            devs.push((ang(p[(k + 3) % 4], p[k], p[(k + 1) % 4]) - 90.0).abs());
            e[k] = dist(p[k], p[(k + 1) % 4]);
        }
        let (lo, hi) = (e.iter().copied().fold(f32::INFINITY, f32::min), e.iter().copied().fold(0f32, f32::max));
        aspect.push(if lo > 0.0 { hi / lo } else { 1e3 });
    }
    let ang_mean = (devs.iter().map(|x| *x as f64).sum::<f64>() / devs.len().max(1) as f64) as f32;
    let emean = lens.iter().map(|x| *x as f64).sum::<f64>() / lens.len().max(1) as f64;
    let evar = lens.iter().map(|x| (*x as f64 - emean).powi(2)).sum::<f64>() / lens.len().max(1) as f64;
    Quality {
        quads: f.quads.len(),
        tris: f.tris.len(),
        inner: inner.len(),
        regular: inner.iter().filter(|d| **d == 4).count() as f32 / inner.len().max(1) as f32,
        val3: inner.iter().filter(|d| **d == 3).count(),
        val5: inner.iter().filter(|d| **d == 5).count(),
        val6: inner.iter().filter(|d| **d >= 6).count(),
        ang_mean,
        ang_p95: pct(&mut devs, 95),
        ang_max: devs.last().copied().unwrap_or(0.0),
        aspect_p95: pct(&mut aspect, 95),
        edge_cv: if emean > 0.0 { (evar.sqrt() / emean) as f32 } else { 0.0 },
        edge_mean: emean as f32,
        open_edges: open,
        nonmanifold_edges: nonman,
        flipped_edges: flipped,
        folded,
        nonmanifold_at,
        open_at,
    }
}
