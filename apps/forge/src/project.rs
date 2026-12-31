use crate::bake::{Texel, dilate, raster_with};
use crate::ray::Bvh;
use crate::stage::Tex;
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;

pub struct View {
    pub name: String,
    pub img: engine_assets::img::Rgba,
    pub depth: Option<(u32, u32, Vec<f32>, Vec<bool>)>,
    pub eye: V3,
    pub target: V3,
    pub up: V3,
    pub fov_y: f32,
}

pub struct Opts {
    pub size: u32,
    pub power: f32,
    pub cover: f32,
    pub tol: f32,
    pub harmonize: bool,
    pub pad: u32,
}

pub struct Out {
    pub tex: Tex,
    pub cover: Tex,
    pub covered_area: f32,
    pub gains: Vec<(String, [f32; 3])>,
    pub blended_share: f32,
    pub texels: usize,
}

pub fn depth_map(g: &engine_assets::img::Rgba, near: f32, far: f32, edge: f32) -> (u32, u32, Vec<f32>, Vec<bool>) {
    let (w, h) = (g.width as i64, g.height as i64);
    let d: Vec<f32> = g.data.chunks_exact(4).map(|c| if c[0] == 0 { 1e9 } else { near + (250.0 - c[0] as f32) / 215.0 * (far - near) }).collect();
    let at = |x: i64, y: i64| d[(y.clamp(0, h - 1) * w + x.clamp(0, w - 1)) as usize];
    let mut e0 = vec![false; d.len()];
    for y in 0..h {
        for x in 0..w {
            let (mut lo, mut hi) = (f32::INFINITY, f32::NEG_INFINITY);
            for (dx, dy) in (-1..=1).flat_map(|a| (-1..=1).map(move |b| (a, b))) {
                let v = at(x + dx, y + dy);
                (lo, hi) = (lo.min(v), hi.max(v));
            }
            e0[(y * w + x) as usize] = hi - lo > edge;
        }
    }
    let e1 = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| (-1..=1).any(|dy| (-1..=1).any(|dx| e0[((y + dy).clamp(0, h - 1) * w + (x + dx).clamp(0, w - 1)) as usize]))).collect();
    (g.width, g.height, d, e1)
}

fn bilinear(im: &engine_assets::img::Rgba, x: f32, y: f32) -> [f32; 3] {
    let (w, h) = (im.width as f32, im.height as f32);
    let (x, y) = ((x - 0.5).clamp(0.0, (w - 1.001).max(0.0)), (y - 0.5).clamp(0.0, (h - 1.001).max(0.0)));
    let (x0, y0) = (x as usize, y as usize);
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let (x1, y1) = ((x0 + 1).min(im.width as usize - 1), (y0 + 1).min(im.height as usize - 1));
    let px = |xx: usize, yy: usize, c: usize| im.data[(yy * im.width as usize + xx) * 4 + c] as f32;
    [0, 1, 2].map(|c| (px(x0, y0, c) * (1.0 - fx) + px(x1, y0, c) * fx) * (1.0 - fy) + (px(x0, y1, c) * (1.0 - fx) + px(x1, y1, c) * fx) * fy)
}

fn sample(v: &View, bvh: &Bvh, p: V3, n: V3, eps: f32, o: &Opts) -> (f32, [f32; 3]) {
    let f = norm_or(sub(v.target, v.eye), Z);
    let s = norm_or(cross(v.up, f), X);
    let u = cross(f, s);
    let fl = 1.0 / (v.fov_y.to_radians() * 0.5).tan();
    let aspect = v.img.width as f32 / v.img.height.max(1) as f32;
    let d = sub(p, v.eye);
    let z = dot(d, f);
    if z <= 1e-3 {
        return (0.0, [0.0; 3]);
    }
    let nx = fl / aspect * dot(d, s) / z * 0.5 + 0.5;
    let ny = 0.5 - 0.5 * fl * dot(d, u) / z;
    if !(nx > 0.0 && nx < 1.0 && ny > 0.0 && ny < 1.0) {
        return (0.0, [0.0; 3]);
    }
    let dist = len(d);
    let to_eye = mul(d, -1.0 / dist.max(1e-12));
    let facing = dot(n, to_eye).clamp(0.0, 1.0);
    if facing <= 0.0 {
        return (0.0, [0.0; 3]);
    }
    let visible = match &v.depth {
        Some((dw, dh, dd, edge)) => {
            let (ix, iy) = (((nx * *dw as f32) as usize).min(*dw as usize - 1), ((ny * *dh as f32) as usize).min(*dh as usize - 1));
            let k = iy * *dw as usize + ix;
            (dd[k] - z).abs() < o.tol && !edge[k]
        }
        None => !bvh.blocked(madd(p, n, eps), to_eye, 0.0, (dist - 2.0 * eps).max(0.0), &mut |_, _, _, _| true),
    };
    if !visible {
        return (0.0, [0.0; 3]);
    }
    (facing.powf(o.power), bilinear(&v.img, nx * v.img.width as f32, ny * v.img.height as f32))
}

pub fn project(m: &Mesh, uvs: &[V2], occ: &[[V3; 3]], views: &[View], o: &Opts) -> Out {
    let n = o.size as usize;
    let cells = raster_with(m, uvs, o.size, &|_| true);
    let texels: Vec<(usize, Texel)> = cells.iter().enumerate().filter_map(|(i, c)| c.map(|c| (i, c))).collect();
    let pn: Vec<(V3, V3)> = texels.iter().map(|(_, c)| crate::bake2::at(m, *c)).collect();
    let bvh = Bvh::build(occ);
    let (lo, hi) = m.bounds();
    let eps = len(sub(hi, lo)) * 1e-4 + 1e-6;
    let k = texels.len();
    let (mut acc, mut sq, mut ws, mut wmax) = (vec![[0f32; 3]; k], vec![[0f32; 3]; k], vec![0f32; k], vec![0f32; k]);
    let mut gains = Vec::new();
    for v in views {
        let chunk = 4096usize;
        let got: Vec<(f32, [f32; 3])> = crate::par::rows(k.div_ceil(chunk) as u32, &|r| {
            let r = r as usize;
            (r * chunk..((r + 1) * chunk).min(k)).map(|i| sample(v, &bvh, pn[i].0, pn[i].1, eps, o)).collect::<Vec<_>>()
        })
        .into_iter()
        .flatten()
        .collect();
        let mut gain = [1f32; 3];
        if o.harmonize {
            let (mut num, mut den) = ([0f64; 3], [0f64; 3]);
            for i in 0..k {
                let (w, c) = got[i];
                if w > 0.1 && wmax[i] > 0.1 {
                    let ww = w.min(wmax[i]) as f64;
                    for ch in 0..3 {
                        num[ch] += (acc[i][ch] / ws[i]) as f64 * ww;
                        den[ch] += c[ch] as f64 * ww;
                    }
                }
            }
            if den.iter().all(|d| *d > 1e3) {
                gain = [0, 1, 2].map(|ch| ((num[ch] / den[ch]) as f32).clamp(0.6, 1.6));
            }
        }
        gains.push((v.name.clone(), gain));
        for i in 0..k {
            let (w, c) = got[i];
            if w <= 0.0 {
                continue;
            }
            for ch in 0..3 {
                let x = (c[ch] * gain[ch]).clamp(0.0, 255.0);
                acc[i][ch] += x * w;
                sq[i][ch] += x * x * w;
            }
            ws[i] += w;
            wmax[i] = wmax[i].max(w);
        }
    }
    let col: Vec<[f32; 3]> = (0..k).map(|i| if ws[i] > 0.0 { acc[i].map(|x| x / ws[i]) } else { [0.0; 3] }).collect();
    let fill = crate::project_fill::fill(m, &texels, &col, &wmax, o.cover);
    let (mut tex, mut cover) = (Tex::new(o.size, o.size, true), Tex::new(o.size, o.size, false));
    let mut have = vec![false; n * n];
    let mut mixed = 0usize;
    let mut per_tri: std::collections::HashMap<u32, (u32, u32)> = std::collections::HashMap::new();
    for (j, (i, c)) in texels.iter().enumerate() {
        let t = (wmax[j] / o.cover).clamp(0.0, 1.0);
        let t = t * t * (3.0 - 2.0 * t);
        let px = [0, 1, 2].map(|ch| ((fill[j][ch] * (1.0 - t) + col[j][ch] * t) + 0.5).clamp(0.0, 255.0) as u8);
        tex.px[i * 4..i * 4 + 4].copy_from_slice(&[px[0], px[1], px[2], 255]);
        let g = (wmax[j] * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
        cover.px[i * 4..i * 4 + 4].copy_from_slice(&[g, g, g, 255]);
        have[*i] = true;
        let e = per_tri.entry(c.tri).or_default();
        e.0 += 1;
        e.1 += (wmax[j] >= o.cover) as u32;
        if ws[j] - wmax[j] > 0.2 * ws[j] {
            mixed += 1;
        }
    }
    let (mut area_all, mut area_cov) = (0f64, 0f64);
    for (t, (all, got)) in &per_tri {
        let tp = m.tri_pos(*t as usize);
        let a = 0.5 * len(cross(sub(tp[1], tp[0]), sub(tp[2], tp[0]))) as f64;
        area_all += a;
        area_cov += a * *got as f64 / *all as f64;
    }
    let mut have2 = have.clone();
    dilate(&mut tex, &mut have, o.pad);
    dilate(&mut cover, &mut have2, o.pad);
    Out { tex, cover, covered_area: (area_cov / area_all.max(1e-30)) as f32, gains, blended_share: mixed as f32 / k.max(1) as f32, texels: k }
}
