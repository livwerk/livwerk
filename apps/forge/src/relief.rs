use crate::bake::{dilate, raster_with};
use crate::stage::Tex;
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;

pub struct Opts {
    pub radius: u32,
    pub strength: f32,
    pub invert: bool,
    pub pad: u32,
}

pub struct Out {
    pub normal: Tex,
    pub height: Tex,
    pub texels: usize,
    pub mean_tilt: f32,
}

fn masked_box(v: &[f32], mask: &[bool], w: usize, h: usize, r: usize) -> Vec<f32> {
    let mut tmp = vec![0f32; w * h];
    let mut cnt = vec![0f32; w * h];
    for y in 0..h {
        let (mut s, mut c) = (vec![0f64; w + 1], vec![0f64; w + 1]);
        for x in 0..w {
            let i = y * w + x;
            s[x + 1] = s[x] + if mask[i] { v[i] as f64 } else { 0.0 };
            c[x + 1] = c[x] + mask[i] as u8 as f64;
        }
        for x in 0..w {
            let (a, b) = (x.saturating_sub(r), (x + r + 1).min(w));
            tmp[y * w + x] = (s[b] - s[a]) as f32;
            cnt[y * w + x] = (c[b] - c[a]) as f32;
        }
    }
    let mut out = vec![0f32; w * h];
    for x in 0..w {
        let (mut s, mut c) = (vec![0f64; h + 1], vec![0f64; h + 1]);
        for y in 0..h {
            s[y + 1] = s[y] + tmp[y * w + x] as f64;
            c[y + 1] = c[y] + cnt[y * w + x] as f64;
        }
        for y in 0..h {
            let (a, b) = (y.saturating_sub(r), (y + r + 1).min(h));
            let n = c[b] - c[a];
            out[y * w + x] = if n > 0.0 { ((s[b] - s[a]) / n) as f32 } else { 0.0 };
        }
    }
    out
}

pub fn relief(m: &Mesh, uvs: &[V2], base: &Tex, o: &Opts) -> Out {
    let (w, h) = (base.w as usize, base.h as usize);
    let cells = raster_with(m, uvs, base.w, &|_| true);
    let inside: Vec<bool> = cells.iter().map(|c| c.is_some()).collect();
    let lum: Vec<f32> = (0..w * h).map(|i| (0.299 * base.px[i * 4] as f32 + 0.587 * base.px[i * 4 + 1] as f32 + 0.114 * base.px[i * 4 + 2] as f32) / 255.0).collect();
    let r = o.radius.max(1) as usize;
    let low = masked_box(&masked_box(&lum, &inside, w, h, r), &inside, w, h, r);
    let sign = if o.invert { -1.0 } else { 1.0 };
    let raw: Vec<f32> = (0..w * h).map(|i| if inside[i] { (lum[i] - low[i]) * sign } else { 0.0 }).collect();
    let hgt = masked_box(&raw, &inside, w, h, 1);
    let at = |x: isize, y: isize| -> Option<f32> {
        if x < 0 || y < 0 || x >= w as isize || y >= h as isize {
            return None;
        }
        let i = y as usize * w + x as usize;
        inside[i].then(|| hgt[i])
    };
    let slope = |c: f32, lo: Option<f32>, hi: Option<f32>| match (lo, hi) {
        (Some(a), Some(b)) => (b - a) * 0.5,
        (None, Some(b)) => b - c,
        (Some(a), None) => c - a,
        (None, None) => 0.0,
    };
    let (mut normal, mut height) = (Tex::new(base.w, base.h, false), Tex::new(base.w, base.h, false));
    let mut have = vec![false; w * h];
    let (mut tilt, mut k) = (0f64, 0usize);
    for y in 0..h as isize {
        for x in 0..w as isize {
            let i = y as usize * w + x as usize;
            if !inside[i] {
                continue;
            }
            let c = hgt[i];
            let (du, dv) = (slope(c, at(x - 1, y), at(x + 1, y)), slope(c, at(x, y - 1), at(x, y + 1)));
            let n = norm_or([-o.strength * du * 8.0, o.strength * dv * 8.0, 1.0], Z);
            let enc = |x: f32| ((x * 0.5 + 0.5) * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
            normal.px[i * 4..i * 4 + 4].copy_from_slice(&[enc(n[0]), enc(n[1]), enc(n[2]), 255]);
            let g = ((0.5 + c * 2.0) * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
            height.px[i * 4..i * 4 + 4].copy_from_slice(&[g, g, g, 255]);
            have[i] = true;
            tilt += (1.0 - n[2]) as f64;
            k += 1;
        }
    }
    let mut have2 = have.clone();
    dilate(&mut normal, &mut have, o.pad);
    dilate(&mut height, &mut have2, o.pad);
    Out { normal, height, texels: k, mean_tilt: (tilt / k.max(1) as f64) as f32 }
}
