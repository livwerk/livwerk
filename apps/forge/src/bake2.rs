use crate::bake::{Texel, dilate, raster_with};
use crate::ray::Bvh;
use crate::stage::{Mat, Tex};
use engine_core_base::fm;
use engine_core_mesh::v::*;
use engine_core_mesh::{Mesh, topo};

fn rnd(a: u32, b: u32) -> f32 {
    let mut x = a.wrapping_mul(0x9E37_79B9) ^ b.wrapping_mul(0x85EB_CA6B) ^ 0x27d4_eb2f;
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    (x >> 8) as f32 / (1u32 << 24) as f32
}

fn cosine(n: V3, u1: f32, u2: f32) -> V3 {
    let (t, b) = { let t = perp(n); (t, cross(n, t)) };
    let r = fm::sqrtf(u1);
    let ph = 6.283_185_5 * u2;
    let (x, y, z) = (r * fm::cosf(ph), r * fm::sinf(ph), fm::sqrtf((1.0 - u1).max(0.0)));
    norm(add(add(mul(t, x), mul(b, y)), mul(n, z)))
}

pub(crate) fn at(m: &Mesh, c: Texel) -> (V3, V3) {
    let [a, b, d] = m.tri(c.tri as usize);
    let w = [1.0 - c.u - c.v, c.u, c.v];
    let p = add(add(mul(m.pos[a], w[0]), mul(m.pos[b], w[1])), mul(m.pos[d], w[2]));
    let n = norm_or(add(add(mul(m.nrm[a], w[0]), mul(m.nrm[b], w[1])), mul(m.nrm[d], w[2])), norm_or(m.face_normal(c.tri as usize), Y));
    (p, n)
}

fn gray(m: &Mesh, uvs: &[V2], size: u32, pad: u32, f: &(dyn Fn(usize, V3, V3) -> f32 + Sync)) -> (Tex, f32) {
    let cells = raster_with(m, uvs, size, &|_| true);
    let n = size as usize;
    let rows = crate::par::rows(size, &|y| {
        (0..n).map(|x| {
            let i = y as usize * n + x;
            cells[i].map(|c| { let (p, nn) = at(m, c); f(i, p, nn).clamp(0.0, 1.0) })
        }).collect::<Vec<_>>()
    });
    let mut t = Tex::new(size, size, false);
    let mut cov = vec![false; n * n];
    let mut sum = 0f64;
    for (y, r) in rows.into_iter().enumerate() {
        for (x, v) in r.into_iter().enumerate() {
            let k = (v.unwrap_or(1.0) * 255.0 + 0.5) as u8;
            t.put(x as u32, y as u32, [k, k, k, 255]);
            if v.is_some() {
                cov[y * n + x] = true;
                sum += v.unwrap() as f64;
            }
        }
    }
    let cnt = cov.iter().filter(|c| **c).count();
    dilate(&mut t, &mut cov, pad);
    (t, (sum / cnt.max(1) as f64) as f32)
}

pub fn ao(m: &Mesh, uvs: &[V2], occ: &[[V3; 3]], size: u32, pad: u32, samples: u32, reach: f32) -> (Tex, f32) {
    let bvh = Bvh::build(occ);
    let (lo, hi) = m.bounds();
    let eps = len(sub(hi, lo)) * 1e-4 + 1e-6;
    gray(m, uvs, size, pad, &|i, p, n| {
        let mut open = 0u32;
        for s in 0..samples {
            let d = cosine(n, rnd(i as u32, s * 2), rnd(i as u32, s * 2 + 1));
            if !bvh.blocked(madd(p, n, eps), d, 0.0, reach, &mut |_, _, _, _| true) {
                open += 1;
            }
        }
        open as f32 / samples.max(1) as f32
    })
}

pub fn thickness(m: &Mesh, uvs: &[V2], occ: &[[V3; 3]], size: u32, pad: u32, samples: u32, reach: f32) -> (Tex, f32) {
    let bvh = Bvh::build(occ);
    let (lo, hi) = m.bounds();
    let eps = len(sub(hi, lo)) * 1e-4 + 1e-6;
    gray(m, uvs, size, pad, &|i, p, n| {
        let inward = mul(n, -1.0);
        let mut sum = 0f32;
        for s in 0..samples {
            let d = cosine(inward, rnd(i as u32, s * 2 + 7), rnd(i as u32, s * 2 + 8));
            sum += bvh.hit(madd(p, inward, eps), d, 0.0, reach).map(|h| h.t).unwrap_or(reach);
        }
        sum / samples.max(1) as f32 / reach
    })
}

pub fn convexity(m: &Mesh, scale: f32, smooth: u32) -> Vec<f32> {
    let w = topo::weld(&m.pos, 0.0);
    let nrm = crate::morph::smooth_normals(&m.pos, &m.idx);
    let (mut num, mut den) = (vec![0f32; w.n], vec![0f32; w.n]);
    let mut nb: Vec<Vec<u32>> = vec![Vec::new(); w.n];
    for t in m.idx.chunks_exact(3) {
        for k in 0..3 {
            let (a, b) = (t[k] as usize, t[(k + 1) % 3] as usize);
            let (ca, cb) = (w.class[a] as usize, w.class[b] as usize);
            if ca == cb {
                continue;
            }
            for (x, y, px, py) in [(ca, cb, a, b), (cb, ca, b, a)] {
                let e = sub(m.pos[py], m.pos[px]);
                num[x] += dot(e, nrm[px]);
                den[x] += dot(e, e);
                nb[x].push(y as u32);
            }
        }
    }
    let mut c: Vec<f32> = (0..w.n).map(|k| if den[k] > 0.0 { (-2.0 * num[k] / den[k] * scale).clamp(-1.0, 1.0) } else { 0.0 }).collect();
    for _ in 0..smooth {
        c = (0..w.n).map(|k| if nb[k].is_empty() { c[k] } else { 0.5 * c[k] + 0.5 * nb[k].iter().map(|j| c[*j as usize]).sum::<f32>() / nb[k].len() as f32 }).collect();
    }
    (0..m.nv()).map(|v| c[w.class[v] as usize]).collect()
}

pub fn convexity_even(m: &Mesh, scale: f32, smooth: u32) -> Vec<f32> {
    let w = topo::weld(&m.pos, 0.0);
    let raw = convexity(m, scale, 0);
    let mut c = vec![0f32; w.n];
    let (mut nb, mut span) = (vec![Vec::<u32>::new(); w.n], vec![(0f32, 0f32); w.n]);
    raw.iter().enumerate().for_each(|(v, x)| c[w.class[v] as usize] = *x);
    for t in m.idx.chunks_exact(3) {
        for k in 0..3 {
            let (a, b) = (t[k] as usize, t[(k + 1) % 3] as usize);
            let (ca, cb, l) = (w.class[a] as usize, w.class[b] as usize, dist(m.pos[a], m.pos[b]));
            if ca != cb {
                nb[ca].push(cb as u32);
                nb[cb].push(ca as u32);
                span[ca] = (span[ca].0 + l * l, span[ca].1 + 1.0);
                span[cb] = (span[cb].0 + l * l, span[cb].1 + 1.0);
            }
        }
    }
    let r = scale * 0.11;
    let want: Vec<f32> = span.iter().map(|s| 2.0 * r * r / (s.0 / s.1.max(1.0)).max(1e-20) + 0.5 * smooth as f32).collect();
    let times = want.iter().copied().fold(0f32, f32::max).ceil().clamp(0.0, 64.0);
    for _ in 0..times as u32 {
        c = (0..w.n).map(|k| {
            let t = (want[k] / times).min(0.8);
            if nb[k].is_empty() { c[k] } else { (1.0 - t) * c[k] + t * nb[k].iter().map(|j| c[*j as usize]).sum::<f32>() / nb[k].len() as f32 }
        }).collect();
    }
    (0..m.nv()).map(|v| c[w.class[v] as usize]).collect()
}

pub fn curvature(m: &Mesh, uvs: &[V2], size: u32, pad: u32, scale: f32, smooth: u32) -> (Tex, f32) {
    let c = convexity(m, scale, smooth);
    let cells = raster_with(m, uvs, size, &|_| true);
    gray(m, uvs, size, pad, &|i, _, _| {
        let Some(t) = cells[i] else { return 0.5 };
        let [a, b, d] = m.tri(t.tri as usize);
        0.5 + 0.5 * (c[a] * (1.0 - t.u - t.v) + c[b] * t.u + c[d] * t.v)
    })
}

pub fn pattern(m: &Mesh, world: &Mesh, mi: u16, mat: &Mat, base_tex: Option<&Tex>, emit_tex: Option<&Tex>, size: u32, pad: u32) -> (Tex, Option<(Tex, f32)>, Option<Tex>) {
    let pats = mat.layers();
    let with_mr = pats.iter().any(|l| l.rough >= 0.0 || l.metal >= 0.0);
    let (rough0, metal0, emit0) = (mat.num("surf.rough"), mat.num("surf.metal"), mat.rgb("surf.emit_rgb"));
    let cells = raster_with(m, &m.uv, size, &|t| m.tri_mat[t] == mi);
    let n = size as usize;
    let rows = crate::par::rows(size, &|y| {
        (0..n).map(|x| {
            let c = cells[y as usize * n + x]?;
            let (wp, wn) = at(world, c);
            let [a, b, d] = m.tri(c.tri as usize);
            let w = [1.0 - c.u - c.v, c.u, c.v];
            let uv = [0, 1].map(|k| m.uv[a][k] * w[0] + m.uv[b][k] * w[1] + m.uv[d][k] * w[2]);
            let t = base_tex.map(|t| crate::scene::sample(t, uv)).unwrap_or([1.0; 4]);
            let mut col: [f32; 4] = core::array::from_fn(|i| t[i] * mat.base[i]);
            let et = emit_tex.map(|t| crate::scene::sample(t, uv)).unwrap_or([1.0; 4]);
            let mut e = [emit0[0] * et[0], emit0[1] * et[1], emit0[2] * et[2]];
            for p in &pats {
                let k = p.at_n(wp, wn);
                for i in 0..3 {
                    col[i] += (p.color[i] - col[i]) * k * p.mix;
                }
                e = madd(e, p.color, k * p.emit);
            }
            let (mut r, mut mt) = (rough0, metal0);
            for l in &pats {
                let k = l.at_n(wp, wn) * l.mix;
                if l.rough >= 0.0 {
                    r += (l.rough - r) * k;
                }
                if l.metal >= 0.0 {
                    mt += (l.metal - mt) * k;
                }
            }
            Some((col, e, [r, mt]))
        }).collect::<Vec<_>>()
    });
    let (mut base, mut emit, mut mr) = (Tex::new(size, size, true), Tex::new(size, size, true), Tex::new(size, size, false));
    let peak = rows.iter().flatten().flatten().map(|v| v.1[0].max(v.1[1]).max(v.1[2])).fold(0f32, f32::max).max(1e-6);
    let mut cov = vec![false; n * n];
    for (y, r) in rows.into_iter().enumerate() {
        for (x, v) in r.into_iter().enumerate() {
            let Some((c, e, rm)) = v else { continue };
            let b = crate::color::to_byte;
            let lin = |x: f32| (x.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            base.put(x as u32, y as u32, [b(c[0]), b(c[1]), b(c[2]), lin(c[3])]);
            emit.put(x as u32, y as u32, [b(e[0] / peak), b(e[1] / peak), b(e[2] / peak), 255]);
            mr.put(x as u32, y as u32, [lin(rm[0]), 128, 255, lin(rm[1])]);
            cov[y * n + x] = true;
        }
    }
    let (mut cov2, mut cov3) = (cov.clone(), cov.clone());
    dilate(&mut base, &mut cov, pad);
    dilate(&mut emit, &mut cov2, pad);
    dilate(&mut mr, &mut cov3, pad);
    let glows = pats.iter().any(|p| p.emit > 0.0) || emit0 != [0.0; 3];
    (base, glows.then_some((emit, peak)), with_mr.then_some(mr))
}
