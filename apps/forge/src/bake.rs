use crate::color;
use crate::scene::{RScene, frame};
use crate::stage::Tex;
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;

pub struct Opts {
    pub size: u32,
    pub pad: u32,
    pub reach: f32,
}

pub struct Baked {
    pub base: Tex,
    pub normal: Tex,
    pub data: Option<Tex>,
    pub covered: f32,
    pub fallback: usize,
    pub missed: usize,
}

#[derive(Clone, Copy)]
pub(crate) struct Texel {
    pub(crate) tri: u32,
    pub(crate) u: f32,
    pub(crate) v: f32,
}

fn raster(m: &Mesh, size: u32) -> Vec<Option<Texel>> {
    raster_with(m, &m.uv, size, &|_| true)
}

pub(crate) fn raster_with(m: &Mesh, uvs: &[V2], size: u32, keep: &dyn Fn(usize) -> bool) -> Vec<Option<Texel>> {
    let n = size as usize;
    let mut out: Vec<Option<Texel>> = vec![None; n * n];
    for (t, thin) in (0..m.nt()).filter(|t| keep(*t)).map(|t| (t, false)).chain((0..m.nt()).filter(|t| keep(*t)).map(|t| (t, true))) {
        let [a, b, c] = m.tri(t);
        let p = [a, b, c].map(|v| [uvs[v][0] * size as f32, uvs[v][1] * size as f32]);
        let area = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[1][1] - p[0][1]) * (p[2][0] - p[0][0]);
        if area.abs() < 1e-12 {
            continue;
        }
        let long = (0..3).map(|k| (p[k][0] - p[(k + 1) % 3][0]).powi(2) + (p[k][1] - p[(k + 1) % 3][1]).powi(2)).fold(0f32, f32::max);
        if thin && area * area > long * 2.0 {
            continue;
        }
        let (x0, x1) = (p.iter().fold(f32::INFINITY, |s, q| s.min(q[0])), p.iter().fold(f32::NEG_INFINITY, |s, q| s.max(q[0])));
        let (y0, y1) = (p.iter().fold(f32::INFINITY, |s, q| s.min(q[1])), p.iter().fold(f32::NEG_INFINITY, |s, q| s.max(q[1])));
        for y in (y0 - 0.5).floor().max(0.0) as usize..=((y1 + 0.5).floor() as usize).min(n - 1) {
            for x in (x0 - 0.5).floor().max(0.0) as usize..=((x1 + 0.5).floor() as usize).min(n - 1) {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let u = ((px - p[0][0]) * (p[2][1] - p[0][1]) - (py - p[0][1]) * (p[2][0] - p[0][0])) / area;
                let v = ((p[1][0] - p[0][0]) * (py - p[0][1]) - (p[1][1] - p[0][1]) * (px - p[0][0])) / area;
                let e = 1e-4;
                if !thin && u >= -e && v >= -e && u + v <= 1.0 + e {
                    out[y * n + x] = Some(Texel { tri: t as u32, u, v });
                } else if thin && out[y * n + x].is_none() {
                    let (u, v) = (u.max(0.0), v.max(0.0));
                    let k = (u + v).max(1.0);
                    let (u, v) = (u / k, v / k);
                    let off = [0, 1].map(|k| p[0][k] + (p[1][k] - p[0][k]) * u + (p[2][k] - p[0][k]) * v);
                    if (off[0] - px).powi(2) + (off[1] - py).powi(2) < 0.5 {
                        out[y * n + x] = Some(Texel { tri: t as u32, u, v });
                    }
                }
            }
        }
    }
    out
}

pub(crate) fn dilate(t: &mut Tex, covered: &mut [bool], pad: u32) {
    let (w, h) = (t.w as i64, t.h as i64);
    let round = |i: usize| {
        let (x, y) = (i as i64 % w, i as i64 / w);
        [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)].into_iter().map(move |(dx, dy)| (x + dx, y + dy)).filter(move |(x, y)| *x >= 0 && *y >= 0 && *x < w && *y < h).map(move |(x, y)| (y * w + x) as usize)
    };
    let mut open: Vec<usize> = (0..covered.len()).filter(|i| covered[*i]).collect();
    for _ in 0..pad {
        let mut next: Vec<usize> = open.iter().flat_map(|i| round(*i)).filter(|i| !covered[*i]).collect();
        next.sort_unstable();
        next.dedup();
        let add: Vec<[u8; 4]> = next.iter().map(|i| {
            let (mut sum, mut n) = ([0u32; 4], 0u32);
            for j in round(*i).filter(|j| covered[*j]) {
                (0..4).for_each(|k| sum[k] += t.px[j * 4 + k] as u32);
                n += 1;
            }
            sum.map(|s| ((s + n / 2) / n) as u8)
        }).collect();
        for (i, c) in next.iter().zip(add) {
            t.px[i * 4..i * 4 + 4].copy_from_slice(&c);
            covered[*i] = true;
        }
        open = next;
    }
}

pub fn bake(src: &RScene, dst: &Mesh, o: &Opts) -> Baked {
    let n = o.size as usize;
    let cells = raster(dst, o.size);
    let has_data = src.sc.mats.iter().any(|m| m.data_tex.is_some() || m.layers.iter().any(|l| l.rough >= 0.0 || l.metal >= 0.0)) || src.sc.mats.windows(2).any(|w| (w[0].rough - w[1].rough).abs() + (w[0].metal - w[1].metal).abs() > 0.02);
    let row = |y: u32| -> (Vec<[u8; 4]>, Vec<[u8; 4]>, Vec<[u8; 4]>, usize, usize) {
        let (mut base, mut nrm, mut mr) = (vec![[0u8; 4]; n], vec![[128, 128, 255, 255]; n], vec![[255, 128, 255, 0]; n]);
        let (mut fallback, mut missed) = (0, 0);
        for x in 0..n {
            let Some(c) = cells[y as usize * n + x] else { continue };
            let [ia, ib, ic] = dst.tri(c.tri as usize);
            let w = [1.0 - c.u - c.v, c.u, c.v];
            let p = add(add(mul(dst.pos[ia], w[0]), mul(dst.pos[ib], w[1])), mul(dst.pos[ic], w[2]));
            let nn = norm_or(add(add(mul(dst.nrm[ia], w[0]), mul(dst.nrm[ib], w[1])), mul(dst.nrm[ic], w[2])), Y);
            let mut hit = src.bvh.closest(madd(p, nn, o.reach), mul(nn, -1.0), 0.0, 2.0 * o.reach, &mut |t, u, v, _| src.solid_at(t, u, v));
            if hit.is_none() {
                fallback += 1;
                hit = src.bvh.nearest(p, o.reach * 8.0).map(|(t, q, _)| {
                    let tp = src.tri_at(t);
                    let (e1, e2, d) = (sub(tp[1], tp[0]), sub(tp[2], tp[0]), sub(q, tp[0]));
                    let (d11, d12, d22, r1, r2) = (dot(e1, e1), dot(e1, e2), dot(e2, e2), dot(d, e1), dot(d, e2));
                    let det = (d11 * d22 - d12 * d12).max(1e-30);
                    crate::ray::Hit { t: 0.0, tri: t, u: ((r1 * d22 - r2 * d12) / det).clamp(0.0, 1.0), v: ((r2 * d11 - r1 * d12) / det).clamp(0.0, 1.0) }
                });
            }
            let Some(h) = hit else {
                missed += 1;
                continue;
            };
            let s = src.surf(&h);
            let col = src.base(&s);
            base[x] = [color::to_byte(col[0]), color::to_byte(col[1]), color::to_byte(col[2]), (col[3].clamp(0.0, 1.0) * 255.0 + 0.5) as u8];
            let m = src.mat_of(&s);
            let (r, mt) = src.rough_metal(&s);
            let to8 = |x: f32| (x.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            mr[x] = [to8(r), 128, 255, to8(mt)];
            let mut sn = src.shading_normal(&s);
            if dot(sn, nn) < 0.0 && m.two_sided {
                sn = mul(sn, -1.0);
            }
            let tri_p = [dst.pos[ia], dst.pos[ib], dst.pos[ic]];
            let tri_uv = [dst.uv[ia], dst.uv[ib], dst.uv[ic]];
            if let Some((tu, bv)) = frame(&tri_p, &tri_uv, nn) {
                let up = mul(bv, -1.0);
                let cz = dot(sn, nn);
                let d = madd(sn, nn, -cz);
                let (tt, tb, bb, dt, db) = (dot(tu, tu), dot(tu, up), dot(up, up), dot(d, tu), dot(d, up));
                let det = tt * bb - tb * tb;
                if det.abs() > 1e-12 {
                    let v = norm_or([(dt * bb - db * tb) / det, (db * tt - dt * tb) / det, cz.max(1e-3)], Z);
                    nrm[x] = [(v[0] * 127.5 + 127.5 + 0.5) as u8, (v[1] * 127.5 + 127.5 + 0.5) as u8, (v[2] * 127.5 + 127.5 + 0.5) as u8, 255];
                }
            }
        }
        (base, nrm, mr, fallback, missed)
    };
    let rows = crate::par::rows(o.size, &row);
    let (mut base, mut normal, mut mr) = (Tex::new(o.size, o.size, true), Tex::new(o.size, o.size, false), Tex::new(o.size, o.size, false));
    let (mut fallback, mut missed) = (0, 0);
    for (y, r) in rows.into_iter().enumerate() {
        base.px[y * n * 4..(y + 1) * n * 4].copy_from_slice(&r.0.concat());
        normal.px[y * n * 4..(y + 1) * n * 4].copy_from_slice(&r.1.concat());
        mr.px[y * n * 4..(y + 1) * n * 4].copy_from_slice(&r.2.concat());
        fallback += r.3;
        missed += r.4;
    }
    let covered: Vec<bool> = cells.iter().map(|c| c.is_some()).collect();
    let share = covered.iter().filter(|c| **c).count() as f32 / (n * n) as f32;
    let mut cov = covered.clone();
    dilate(&mut base, &mut cov, o.pad);
    let (mut sum, mut cnt) = ([0u64; 3], 0u64);
    for (i, c) in covered.iter().enumerate() {
        if *c {
            for k in 0..3 {
                sum[k] += base.px[i * 4 + k] as u64;
            }
            cnt += 1;
        }
    }
    let avg = sum.map(|s| (s / cnt.max(1)) as u8);
    for (i, c) in cov.iter().enumerate() {
        if !*c {
            base.px[i * 4..i * 4 + 4].copy_from_slice(&[avg[0], avg[1], avg[2], 255]);
        }
    }
    let mut cov = covered.clone();
    dilate(&mut normal, &mut cov, o.pad);
    let mut cov = covered;
    dilate(&mut mr, &mut cov, o.pad);
    Baked { base, normal, data: has_data.then_some(mr), covered: share, fallback, missed }
}
