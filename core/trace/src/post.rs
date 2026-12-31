use crate::frame::Frame;
use engine_core_base::fm;
use engine_core_mesh::v::*;

fn lum(c: V3) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

pub fn denoise(f: &mut Frame, strength: f32, threads: usize) {
    let (w, h) = (f.w as usize, f.h as usize);
    let alb: Vec<V3> = f.albedo.iter().map(|a| a.map(|x| x.max(0.02))).collect();
    let mut irr: Vec<V3> = f.rgb.iter().zip(&alb).map(|(c, a)| [c[0] / a[0], c[1] / a[1], c[2] / a[2]]).collect();
    const K: [f32; 5] = [1.0 / 16.0, 0.25, 0.375, 0.25, 1.0 / 16.0];
    for pass in 0..5 {
        let step = 1usize << pass;
        let src = irr.clone();
        let rows = crate::par::rows(h as u32, threads, &|y| {
            let y = y as usize;
            (0..w).map(|x| {
                let i = y * w + x;
                let (cp, np, dp, idp) = (src[i], f.normal[i], f.depth[i], f.id[i]);
                let lp = lum(cp);
                let (mut sum, mut wsum) = ([0f32; 3], 0f32);
                for (ky, wy) in K.iter().enumerate() {
                    for (kx, wx) in K.iter().enumerate() {
                        let (xx, yy) = (x as i64 + (kx as i64 - 2) * step as i64, y as i64 + (ky as i64 - 2) * step as i64);
                        if xx < 0 || yy < 0 || xx >= w as i64 || yy >= h as i64 {
                            continue;
                        }
                        let j = yy as usize * w + xx as usize;
                        if f.id[j] != idp {
                            continue;
                        }
                        let mut wn = dot(np, f.normal[j]).max(0.0);
                        for _ in 0..5 {
                            wn *= wn;
                        }
                        let wd = fm::expf(-(dp - f.depth[j]).abs() / (0.02 * dp.abs() * step as f32 + 1e-4));
                        let lq = lum(src[j]);
                        let wc = fm::expf(-(lp - lq).abs() / (strength * (0.5 * (lp + lq)) / (1 << pass) as f32 + 1e-3));
                        let k = wx * wy * wn * wd * wc;
                        sum = madd(sum, src[j], k);
                        wsum += k;
                    }
                }
                if wsum > 1e-12 { mul(sum, 1.0 / wsum) } else { cp }
            }).collect::<Vec<V3>>()
        });
        irr = rows.into_iter().flatten().collect();
    }
    for i in 0..w * h {
        if f.alpha[i] > 0.0 {
            f.rgb[i] = [irr[i][0] * alb[i][0], irr[i][1] * alb[i][1], irr[i][2] * alb[i][2]];
        }
    }
}
