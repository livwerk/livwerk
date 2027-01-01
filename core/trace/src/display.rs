use crate::frame::Frame;
use crate::setup::{Camera, Display};
use crate::wnoise::ihash;
use engine_core_base::fm;
use engine_core_mesh::v::*;

fn log2(x: f32) -> f32 {
    fm::logf(x) * core::f32::consts::LOG2_E
}

fn exp2(x: f32) -> f32 {
    fm::expf(x * core::f32::consts::LN_2)
}

fn luma(c: V3) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

fn agx_curve(x: f32) -> f32 {
    let (x2, x4) = (x * x, x * x * x * x);
    15.5 * x4 * x2 - 40.14 * x4 * x + 31.96 * x4 - 6.868 * x2 * x + 0.4298 * x2 + 0.1191 * x - 0.00232
}

pub fn agx(c: V3, white: f32, contrast: f32) -> V3 {
    let inset = [[0.842_479_06, 0.042_328_242, 0.042_375_655], [0.078_433_6, 0.878_468_64, 0.078_433_6], [0.079_223_745, 0.079_166_127, 0.879_142_97]];
    let outset = [[1.196_879, -0.052_896_852, -0.052_971_636], [-0.098_020_88, 1.151_903_1, -0.098_043_45], [-0.099_029_744, -0.098_961_18, 1.151_073_7]];
    let mv = |m: &[[f32; 3]; 3], v: V3| -> V3 { [0, 1, 2].map(|r| m[0][r] * v[0] + m[1][r] * v[1] + m[2][r] * v[2]) };
    let lo = -12.473_93f32;
    let hi = log2(white.max(1.01));
    let v = mv(&inset, c.map(|x| x.max(1e-10)));
    let pivot = (log2(0.18) - lo) / (hi - lo);
    let t = v.map(|x| {
        let t = (log2(x.max(1e-10)).clamp(lo, hi) - lo) / (hi - lo);
        (pivot + (t - pivot) * (contrast / 1.25)).clamp(0.0, 1.0)
    });
    let y = mv(&outset, t.map(agx_curve));
    y.map(|x| fm::powf(x.clamp(0.0, 1.0), 2.2))
}

pub fn tone_map(lit: V3, p: &Display) -> V3 {
    let mut c = lit;
    if p.temp != 0.0 || p.tint != 0.0 {
        let g = [1.0 + 0.3 * p.temp, 1.0 - 0.15 * p.tint, 1.0 - 0.3 * p.temp];
        let k = luma(g);
        c = [c[0] * g[0] / k, c[1] * g[1] / k, c[2] * g[2] / k];
    }
    let mut y = if p.agx {
        agx(c.map(|x| (x * p.exposure).max(0.0)), p.white, p.contrast)
    } else {
        let (k, w) = (p.shoulder.clamp(0.05, 0.98), p.white.max(1.0));
        c.map(|x| {
            let x = 0.18 * fm::powf((x * p.exposure).max(0.0) / 0.18, p.contrast);
            let u = ((x - k) / (w - k)).clamp(0.0, 1.0);
            x.min(k) + (1.0 - k) * (1.0 - fm::powf(1.0 - u, (w - k) / (1.0 - k)))
        })
    };
    if p.lift > 0.0 {
        y = y.map(|v| {
            let d = 1.0 - v.clamp(0.0, 1.0);
            v + 0.2 * p.lift * d * d * d
        });
    }
    let grey = luma(y);
    y.map(|v| (grey + (v - grey) * p.saturation).clamp(0.0, 1.0))
}

pub fn meter(f: &Frame, target: f32) -> f32 {
    if target <= 0.0 || f.w == 0 || f.h == 0 {
        return 1.0;
    }
    let (mut s, mut ws) = (0f32, 0f32);
    for j in 0..64 {
        for i in 0..64 {
            let (u, v) = ((i as f32 + 0.5) / 64.0, (j as f32 + 0.5) / 64.0);
            let (x, y) = (((u * f.w as f32) as u32).min(f.w - 1), ((v * f.h as f32) as u32).min(f.h - 1));
            let l = luma(f.rgb[(y * f.w + x) as usize].map(|c| c.max(0.0)));
            let (qx, qy) = (u * 2.0 - 1.0, v * 2.0 - 1.0);
            let w = 1.0 - 0.6 * (qx * qx + qy * qy).min(1.0);
            s += log2(l.max(1e-4)) * w;
            ws += w;
        }
    }
    exp2((log2(target.max(1e-4)) - s / ws.max(1e-6)).clamp(-4.0, 4.0))
}

fn blur(src: &[V3], w: usize, h: usize, sigma: f32) -> Vec<V3> {
    let rad = (fm::sqrtf(sigma * sigma + 1.0) as usize).max(1);
    let mut buf = src.to_vec();
    for _ in 0..3 {
        for pass in 0..2 {
            let mut next = vec![[0f32; 3]; w * h];
            let (len_a, len_b) = if pass == 0 { (w, h) } else { (h, w) };
            for b in 0..len_b {
                let at = |a: usize| if pass == 0 { b * w + a } else { a * w + b };
                let (mut sum, mut cnt) = ([0f32; 3], 0f32);
                for a in 0..rad.min(len_a) {
                    sum = add(sum, buf[at(a)]);
                    cnt += 1.0;
                }
                for a in 0..len_a {
                    if a + rad < len_a {
                        sum = add(sum, buf[at(a + rad)]);
                        cnt += 1.0;
                    }
                    if a > rad {
                        sum = sub(sum, buf[at(a - rad - 1)]);
                        cnt -= 1.0;
                    }
                    next[at(a)] = mul(sum, 1.0 / cnt.max(1.0));
                }
            }
            buf = next;
        }
    }
    buf
}

fn glow(f: &Frame, p: &Display, cam: &Camera) -> Vec<V3> {
    let (w, h) = (f.w as usize, f.h as usize);
    let src: Vec<V3> = (0..w * h).map(|i| if f.alpha[i] > 0.0 { f.rgb[i].map(|c| (c * p.exposure - p.glow_at).max(0.0)) } else { [0.0; 3] }).collect();
    let levels: Vec<Vec<V3>> = crate::par::rows(9, 0, &|k| blur(&src, w, h, (1u32 << k) as f32));
    let px_per_m = |depth: f32| match cam.ortho {
        Some(hh) => h as f32 / (2.0 * hh),
        None => h as f32 / (2.0 * depth.max(1e-3) * cam.tan_half),
    };
    (0..w * h)
        .map(|i| {
            if f.alpha[i] <= 0.0 {
                return [0.0; 3];
            }
            let r = p.glow_mm * 0.001 * px_per_m(f.depth[i]);
            if r < 1.0 {
                return [0.0; 3];
            }
            let s = log2((0.38 * r).max(1.0)).min(8.0);
            let (k, t) = (fm::floorf(s) as usize, s - fm::floorf(s));
            let a = levels[k][i];
            let b = levels[(k + 1).min(8)][i];
            mul(lerp(a, b, t), 1.0 / p.exposure.max(1e-3))
        })
        .collect()
}

fn grain(x: u32, y: u32, c: V3, amount: f32) -> f32 {
    let n = ihash(x as i32, y as i32, 17) + ihash(x as i32, y as i32, 91) - 1.0;
    let l = luma(c).clamp(0.0, 1.0);
    0.12 * amount * n * (0.25 + 3.0 * l * (1.0 - l))
}

pub fn present(f: &Frame, p: &Display, cam: &Camera, auto: f32) -> Vec<V3> {
    let (w, h) = (f.w as usize, f.h as usize);
    let mut lit: Vec<V3> = f.rgb.iter().map(|c| mul(*c, auto)).collect();
    if p.glow > 0.0 {
        let scaled = Frame { w: f.w, h: f.h, rgb: lit.clone(), alpha: f.alpha.clone(), albedo: Vec::new(), normal: Vec::new(), depth: f.depth.clone(), id: Vec::new(), spot: Vec::new(), pure: Vec::new() };
        for (c, g) in lit.iter_mut().zip(glow(&scaled, p, cam)) {
            *c = madd(*c, g, p.glow);
        }
    }
    let m = w.min(h) as f32;
    let rows = crate::par::rows(h as u32, 0, &|y| {
        (0..w).map(|x| {
            let i = y as usize * w + x;
            let x = x as u32;
            let mut c = lit[i];
            if p.vignette > 0.0 {
                let (qx, qy) = (((x as f32 + 0.5) * 2.0 - w as f32) / m, ((y as f32 + 0.5) * 2.0 - h as f32) / m);
                c = mul(c, 1.0 - p.vignette * crate::dirs::smooth(0.33, 1.6, fm::sqrtf(qx * qx + qy * qy)));
            }
            let mut out = tone_map(c, p);
            if p.grain > 0.0 {
                let g = grain(x, y, out, p.grain);
                out = out.map(|v| (v + g).clamp(0.0, 1.0));
            }
            out
        }).collect::<Vec<V3>>()
    });
    rows.into_iter().flatten().collect()
}
