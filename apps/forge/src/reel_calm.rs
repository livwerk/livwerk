use crate::reel_clean::Held;
use engine_core_mesh::v::*;

pub struct Calm {
    pub albedo: Vec<V3>,
    pub behind: Vec<V3>,
    pub cover: Vec<f32>,
    pub whole: Vec<bool>,
}

fn around(i: usize, r: usize, w: usize, h: usize) -> impl Iterator<Item = usize> {
    let (x, y) = (i % w, i / w);
    (y.saturating_sub(r)..(y + r + 1).min(h)).flat_map(move |y| (x.saturating_sub(r)..(x + r + 1).min(w)).map(move |x| y * w + x))
}

fn aside(q: &Held, k: usize) -> f32 {
    let f = &q.fr;
    dot(f.albedo[k], [0.2126, 0.7152, 0.0722]) + (1.0 - f.alpha[k]).max(0.0)
}

fn read(q: &Held, p: V3, aspect: f32, fixed: &[bool]) -> Option<(V3, f32)> {
    let f = &q.fr;
    let (w, h) = (f.w as usize, f.h as usize);
    let (sx, sy, _) = q.cam.project(p, aspect)?;
    let (x, y) = ((sx + 1.0) * 0.5 * w as f32 - 0.5, (1.0 - sy) * 0.5 * h as f32 - 0.5);
    if x < 0.0 || y < 0.0 || x > (w - 1) as f32 || y > (h - 1) as f32 {
        return None;
    }
    let (x0, y0) = (x as usize, y as usize);
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    if around(y0 * w + x0, 2, w, h).any(|k| f.id[k] != 0 && !fixed[f.id[k] as usize - 1]) {
        return None;
    }
    let (mut c, mut t) = ([0f32; 3], 0f32);
    for (i, j, k) in [(0, 0, (1.0 - fx) * (1.0 - fy)), (1, 0, fx * (1.0 - fy)), (0, 1, (1.0 - fx) * fy), (1, 1, fx * fy)] {
        let at = (y0 + j).min(h - 1) * w + (x0 + i).min(w - 1);
        (c, t) = (madd(c, f.rgb[at], k), t + aside(q, at) * k);
    }
    Some((c, t))
}

pub fn calm(l: &[&Held], mid: usize) -> Option<Calm> {
    let me = l[mid];
    let fixed = me.fixed.as_ref().filter(|_| l.len() > 1)?;
    let f = &me.fr;
    let (w, h) = (f.w as usize, f.h as usize);
    let aspect = w as f32 / h as f32;
    let one = |i: usize| -> Option<(V3, f32)> {
        let (lo, hi) = around(i, 1, w, h).fold((1f32, 0f32), |(l, h), k| (l.min(f.alpha[k]), h.max(f.alpha[k])));
        if lo >= 1.0 || hi <= 0.0 || around(i, 2, w, h).any(|k| f.id[k] != 0 && !fixed[f.id[k] as usize - 1]) {
            return None;
        }
        let (mut far, mut hits, mut m1, mut m2, mut n) = (0f32, 0f32, [0f32; 3], [0f32; 3], 0f32);
        for k in around(i, 2, w, h) {
            if f.id[k] != 0 {
                (far, hits) = (far + f.depth[k], hits + 1.0);
            }
            let c = f.rgb[k];
            (m1, m2, n) = (add(m1, c), add(m2, [c[0] * c[0], c[1] * c[1], c[2] * c[2]]), n + 1.0);
        }
        if hits == 0.0 {
            return None;
        }
        let mean = mul(m1, 1.0 / n);
        let dev = [0, 1, 2].map(|k| (m2[k] / n - mean[k] * mean[k]).max(0.0).sqrt() * 1.6 + 0.02 * mean[k]);
        let (o, d) = me.cam.ray(((i % w) as f32 + 0.5) / w as f32 * 2.0 - 1.0, 1.0 - ((i / w) as f32 + 0.5) / h as f32 * 2.0, aspect);
        let p = madd(o, d, if f.id[i] != 0 { f.depth[i] } else { far / hits });
        let (mut sum, mut tone, mut all) = (f.rgb[i], aside(me, i), 1f32);
        for (j, q) in l.iter().enumerate().filter(|(j, _)| *j != mid) {
            if let Some((c, t)) = read(q, p, aspect, fixed) {
                let k = if j.abs_diff(mid) == 1 { 0.95 } else { 0.75 };
                (sum, tone, all) = (madd(sum, [0, 1, 2].map(|k| c[k].clamp(mean[k] - dev[k], mean[k] + dev[k])), k), tone + t * k, all + k);
            }
        }
        Some((mul(sum, 1.0 / all), tone / all))
    };
    let rows = engine_core_trace::par::rows(f.h, 0, &|y| (y as usize * w..(y as usize + 1) * w).map(|i| match one(i) {
        Some((c, t)) => ([0.0; 3], c, 1.0 - t, true),
        None => (f.albedo[i], me.behind[i], f.alpha[i], false),
    }).collect::<Vec<(V3, V3, f32, bool)>>());
    let mut out = Calm { albedo: Vec::with_capacity(w * h), behind: Vec::with_capacity(w * h), cover: Vec::with_capacity(w * h), whole: Vec::with_capacity(w * h) };
    for (a, b, c, d) in rows.into_iter().flatten() {
        out.albedo.push(a);
        out.behind.push(b);
        out.cover.push(c);
        out.whole.push(d);
    }
    Some(out)
}
