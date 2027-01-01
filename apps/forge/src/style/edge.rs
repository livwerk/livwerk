use super::gbuf::{Dot, Film};
use super::tone::wave;
use crate::args;
use engine_api::Value;
use engine_core_base::fm;
use engine_core_mesh::v::*;

pub struct Pen {
    pub width: f32,
    pub inner: f32,
    pub crease: f32,
    pub wobble: f32,
    pub light: f32,
    pub seed: u32,
}

impl Pen {
    pub fn of(v: &Value, h: usize, aa: usize, seed: u32) -> Pen {
        Pen { width: args::f(v, "width", 2.0).max(0.0) * h as f32 / 720.0 * aa as f32, inner: args::f(v, "inner", 0.6).max(0.0), crease: args::f(v, "crease", 40.0), wobble: args::f(v, "wobble", 0.25), light: args::f(v, "light", 0.6).clamp(0.0, 1.5), seed }
    }
}

pub struct Ink {
    pub a: Vec<f32>,
    pub of: Vec<u32>,
}

#[derive(Clone, Copy)]
struct Mark {
    at: u32,
    of: u32,
    deep: u32,
    kind: f32,
}

fn apart(f: &Film, a: &Dot, b: &Dot) -> bool {
    let d = sub(b.p, a.p);
    dot(d, a.n).abs().min(dot(d, b.n).abs()) > f.px(a.z.min(b.z)) / f.aa as f32 * 3.5
}

pub fn lines(f: &Film, pen: &Pen, floor: u32) -> Ink {
    let (w, h) = (f.w * f.aa, f.h * f.aa);
    let mut ink = Ink { a: vec![0.0; w * h], of: vec![u32::MAX; w * h] };
    if pen.width <= 0.0 {
        return ink;
    }
    let bend = fm::cosf(rad(pen.crease));
    let bare = |d: &Dot| d.id == 0 || d.id == floor;
    let found = crate::par::rows(h as u32, &|y| {
        let y = y as usize;
        let mut out = Vec::new();
        for x in 0..w {
            let i = y * w + x;
            let a = &f.dots[i];
            let mut best: Option<Mark> = None;
            for j in [if x + 1 < w { i + 1 } else { i }, if y + 1 < h { i + w } else { i }] {
                let b = &f.dots[j];
                if j == i || (a.hair || b.hair) && !bare(a) && !bare(b) && (a.z - b.z).abs() < f.px(a.z) * 45.0 || bare(a) && bare(b) && a.veil == b.veil {
                    continue;
                }
                let first = if bare(a) && a.veil == 0 { j } else if bare(b) && b.veil == 0 || a.z <= b.z { i } else { j };
                let (near, off) = (first, first as i64 - if first == i { j } else { i } as i64);
                let inner = near as i64 + off * 5 * f.aa as i64;
                let deep = if inner >= 0 && inner < (w * h) as i64 && f.dots[inner as usize].id == f.dots[near].id { inner as usize } else { near };
                let kind = if a.veil != b.veil {
                    0.7
                } else if bare(a) != bare(b) {
                    1.25
                } else if a.id != b.id {
                    if apart(f, a, b) { 1.0 } else { pen.inner }
                } else if apart(f, a, b) {
                    0.9
                } else if dot(a.n, b.n) < bend {
                    pen.inner * 0.8
                } else {
                    continue;
                };
                if best.is_none_or(|m| kind > m.kind) {
                    best = Some(Mark { at: i as u32, of: near as u32, deep: deep as u32, kind });
                }
            }
            out.extend(best);
        }
        out
    }).concat();
    let sum = {
        let mut s = vec![0u32; (w + 1) * (h + 1)];
        let mut on = vec![false; w * h];
        found.iter().for_each(|m| on[m.at as usize] = true);
        for y in 0..h {
            let mut row = 0;
            for x in 0..w {
                row += on[y * w + x] as u32;
                s[(y + 1) * (w + 1) + x + 1] = s[y * (w + 1) + x + 1] + row;
            }
        }
        s
    };
    let crowd = |x: usize, y: usize, r: usize| {
        let (x0, y0, x1, y1) = (x.saturating_sub(r), y.saturating_sub(r), (x + r + 1).min(w), (y + r + 1).min(h));
        let g = |x: usize, y: usize| sum[y * (w + 1) + x] as f32;
        (g(x1, y1) + g(x0, y0) - g(x1, y0) - g(x0, y1)) / ((x1 - x0) * (y1 - y0)) as f32
    };
    let (small, big) = (f.aa * 2 + 1, (pen.width * 5.0) as usize + f.aa * 4);
    for m in &found {
        let (x, y) = (m.at as usize % w, m.at as usize / w);
        if (crowd(x, y, small) * ((2 * small + 1) * (2 * small + 1)) as f32).lt(&(small as f32 * 0.95)) {
            continue;
        }
        let d = &f.dots[m.deep as usize];
        let thick = 1.0 + pen.wobble * wave(x as f32 / (34.0 * f.aa as f32), y as f32 / (34.0 * f.aa as f32), pen.seed + 5);
        let shade = 1.0 - pen.light * 0.5 * (dot(d.n, f.key) * d.lit).clamp(-0.4, 1.0);
        let calm = (1.25 - crowd(x, y, big) * 3.2).clamp(0.3, 1.0);
        let r = (pen.width * 0.5 * m.kind * thick * shade * calm).max(0.5);
        let n = r.ceil() as i64;
        for dy in -n..=n {
            for dx in -n..=n {
                let (i, j) = (x as i64 + dx, y as i64 + dy);
                if i < 0 || j < 0 || i >= w as i64 || j >= h as i64 {
                    continue;
                }
                let k = (r + 0.5 - fm::sqrtf((dx * dx + dy * dy) as f32)).clamp(0.0, 1.0);
                let q = j as usize * w + i as usize;
                if k > ink.a[q] {
                    (ink.a[q], ink.of[q]) = (k, m.of);
                }
            }
        }
    }
    ink
}
