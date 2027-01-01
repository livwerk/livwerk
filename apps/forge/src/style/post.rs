use super::tone::{lab, rgb, smooth, unit};
use crate::args;
use engine_api::Value;
use engine_core_base::fm;
use engine_core_mesh::v::*;

pub const PASSES: [&str; 6] = ["grade", "bloom", "vignette", "grain", "paper", "halftone"];

fn luma(c: V3) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

fn each(c: &mut [V3], w: usize, f: &(dyn Fn(usize, usize, V3) -> V3 + Sync)) {
    let h = c.len() / w.max(1);
    let out = crate::par::rows(h as u32, &|y| (0..w).map(|x| f(x, y as usize, c[y as usize * w + x]).map(|v| v.clamp(0.0, 1.0))).collect::<Vec<V3>>()).concat();
    c.copy_from_slice(&out);
}

fn soften(src: &[V3], w: usize, r: usize) -> Vec<V3> {
    let h = src.len() / w.max(1);
    let pass = |src: &[V3], n: usize, m: usize| -> Vec<V3> {
        let rows = crate::par::rows(m as u32, &|y| {
            let l = &src[y as usize * n..(y as usize + 1) * n];
            let at = |i: i64| l[i.clamp(0, n as i64 - 1) as usize];
            let mut s = (-(r as i64)..=r as i64).fold([0f32; 3], |s, i| add(s, at(i)));
            (0..n as i64).map(|x| { let o = mul(s, 1.0 / (2 * r + 1) as f32); s = add(s, sub(at(x + r as i64 + 1), at(x - r as i64))); o }).collect::<Vec<V3>>()
        });
        (0..n).flat_map(|x| rows.iter().map(move |l| l[x])).collect()
    };
    let once = |v: &[V3]| pass(&pass(v, w, h), h, w);
    once(&once(src))
}

pub fn run(c: &mut [V3], w: usize, p: &Value, seed: u32) {
    let h = c.len() / w.max(1);
    let u = h as f32 / 720.0;
    let f = |k: &str, d: f32| args::f(p, k, d);
    match args::s(p, "pass", "") {
        "grade" => {
            let (con, sat, lift, temp, gamma) = (f("contrast", 1.0), f("saturation", 1.0), f("lift", 0.0), f("temp", 0.0), f("gamma", 1.0));
            let (low, high, much) = (lab(super::cel::color(p, "shadows", [0.5; 3])), lab(super::cel::color(p, "highlights", [0.5; 3])), f("split", 0.0));
            each(c, w, &|_, _, v| {
                let mut q = lab(v);
                q[0] = fm::powf(q[0].max(0.0), gamma);
                q[0] = (0.55 + (q[0] - 0.55) * con) * (1.0 - lift) + lift;
                let (a, b) = ((1.0 - q[0]).max(0.0) * much, q[0].max(0.0) * much);
                rgb([q[0], q[1] * sat + low[1] * a + high[1] * b, q[2] * sat + low[2] * a + high[2] * b + 0.03 * temp])
            });
        }
        "bloom" => {
            let (amount, at) = (f("amount", 0.2), f("at", 0.75));
            let src: Vec<V3> = c.iter().map(|v| mul(*v, smooth(at, 1.0, luma(*v)))).collect();
            let r = (f("radius", 18.0) * u).max(1.0);
            let (a, b) = (soften(&src, w, r as usize), soften(&src, w, (r * 3.2) as usize));
            for (i, v) in c.iter_mut().enumerate() {
                let g = mul(add(mul(a[i], 0.6), mul(b[i], 0.4)), amount);
                *v = [0, 1, 2].map(|k| 1.0 - (1.0 - v[k].clamp(0.0, 1.0)) * (1.0 - g[k].clamp(0.0, 1.0)));
            }
        }
        "vignette" => {
            let (amount, t) = (f("amount", 0.25), super::cel::color(p, "color", [0.0; 3]));
            each(c, w, &|x, y, v| {
                let (a, b) = ((x as f32 * 2.0 - w as f32) / w as f32, (y as f32 * 2.0 - h as f32) / h as f32);
                lerp(v, [0, 1, 2].map(|k| v[k] * t[k]), amount * smooth(0.45, 1.7, a * a + b * b))
            });
        }
        "grain" => {
            let amount = f("amount", 0.05);
            each(c, w, &|x, y, v| {
                let n = unit(x as i32, y as i32, seed + 71) + unit(x as i32, y as i32, seed + 72) - 1.0;
                v.map(|k| k + n * amount * (0.2 + 0.8 * k * (1.0 - k) * 4.0) * 0.25)
            });
        }
        "paper" => super::paint::tooth(c, w, h, f("amount", 1.0), f("size", 1.0) * u, seed + 73),
        "halftone" => {
            let (cell, much, ink) = (f("size", 7.0) * u, f("amount", 0.6), super::cel::color(p, "color", [0.05, 0.04, 0.08]));
            let (s, k) = (fm::sinf(rad(f("turn", 45.0))), fm::cosf(rad(f("turn", 45.0))));
            each(c, w, &|x, y, v| {
                let (a, b) = ((x as f32 * k + y as f32 * s) / cell, (y as f32 * k - x as f32 * s) / cell);
                let d = fm::sqrtf((a - a.floor() - 0.5).powi(2) + (b - b.floor() - 0.5).powi(2));
                let r = 0.72 * fm::sqrtf((1.0 - lab(v)[0]).clamp(0.0, 1.0));
                lerp(v, ink, much * (1.0 - smooth(r - 0.6 / cell, r + 0.6 / cell, d)))
            });
        }
        _ => {}
    }
}
