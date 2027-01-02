use crate::stage::{Stage, Tex};
use engine_core_base::fm;
use engine_core_mesh::v::*;

pub struct Patch {
    pub w: usize,
    pub h: usize,
    pub cell: f32,
    pub col: Vec<V3>,
}

const BANDS: usize = 5;
const SPOT: usize = 6;

#[derive(Clone)]
pub struct Trait {
    pub power: [f32; BANDS],
    pub way: [[f32; 2]; BANDS],
    pub tails: [f32; 5],
    pub spots: [[f32; SPOT]; 2],
    pub hue: V3,
    pub tint: V2,
}

fn solve(mut m: [[f64; 9]; 8]) -> Option<[f64; 8]> {
    for i in 0..8 {
        let k = (i..8).max_by(|a, b| m[*a][i].abs().total_cmp(&m[*b][i].abs()))?;
        if m[k][i].abs() < 1e-12 {
            return None;
        }
        m.swap(i, k);
        let top = m[i];
        for (j, row) in m.iter_mut().enumerate() {
            if j != i {
                let f = row[i] / top[i];
                (i..9).for_each(|q| row[q] -= f * top[q]);
            }
        }
    }
    Some(std::array::from_fn(|i| m[i][8] / m[i][i]))
}

pub fn flat(t: &Tex, corner: [V2; 4], size: V2, most: usize) -> Result<Patch, String> {
    let unit = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    let mut m = [[0f64; 9]; 8];
    for i in 0..4 {
        let ([u, v], [x, y]) = (unit[i], corner[i].map(|q| q as f64));
        m[i * 2] = [u, v, 1.0, 0.0, 0.0, 0.0, -u * x, -v * x, x];
        m[i * 2 + 1] = [0.0, 0.0, 0.0, u, v, 1.0, -u * y, -v * y, y];
    }
    let k = solve(m).ok_or("The four corners of --patch do not form an area")?;
    let side = |a: usize, b: usize| dist([corner[a][0], corner[a][1], 0.0], [corner[b][0], corner[b][1], 0.0]);
    let fine = (side(0, 1).min(side(3, 2)) / size[0]).min(side(0, 3).min(side(1, 2)) / size[1]).max(1.0);
    let cell = (1.0 / fine).max(size[0].max(size[1]) / most as f32);
    let (w, h) = ((size[0] / cell) as usize, (size[1] / cell) as usize);
    if w.min(h) < 48 {
        return Err(format!("This patch covers only {w} × {h} pixels of the photo: use a closer photo or a larger patch"));
    }
    let read = |x: f64, y: f64| {
        let (x, y) = (x.clamp(0.0, t.w as f64 - 1.001), y.clamp(0.0, t.h as f64 - 1.001));
        let (i, j, fx, fy) = (x as u32, y as u32, x.fract() as f32, y.fract() as f32);
        let g = |i: u32, j: u32| { let p = t.at(i, j); [0, 1, 2].map(|k| crate::color::to_linear(p[k])) };
        lerp(lerp(g(i, j), g(i + 1, j), fx), lerp(g(i, j + 1), g(i + 1, j + 1), fx), fy)
    };
    let col = (0..w * h).map(|i| {
        let mut c = [0.0; 3];
        for s in 0..9 {
            let (u, v) = (((i % w) as f64 + (s % 3) as f64 / 3.0 + 0.167) / w as f64, ((i / w) as f64 + (s / 3) as f64 / 3.0 + 0.167) / h as f64);
            let z = k[6] * u + k[7] * v + 1.0;
            c = add(c, read((k[0] * u + k[1] * v + k[2]) / z, (k[3] * u + k[4] * v + k[5]) / z));
        }
        mul(c, 1.0 / 9.0)
    }).collect();
    Ok(Patch { w, h, cell, col })
}

pub fn made(st: &Stage, like: &Patch) -> Result<Vec<Patch>, String> {
    let ids: Vec<String> = st.objs.keys().cloned().collect();
    let sc = crate::scene::RScene::quick(st, &ids);
    let (lo, hi) = st.objs.values().flat_map(|o| o.mesh.pos.iter().map(|p| o.xf.point(*p))).fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), p| (vmin(l, p), vmax(h, p)));
    let size = [like.w as f32 * like.cell, like.h as f32 * like.cell];
    let many = [0, 1].map(|k| ((hi[k] - lo[k]) / size[k] + 0.01).floor() as usize);
    if many[0] * many[1] == 0 {
        return Err(format!("The sample is {:.2} × {:.2} m, smaller than --size: make a larger upright panel in the script", hi[0] - lo[0], hi[1] - lo[1]));
    }
    Ok((0..(many[0] * many[1]).min(4)).map(|n| {
        let from = [lo[0] + (n % many[0]) as f32 * size[0], lo[1] + (n / many[0]) as f32 * size[1]];
        let col = (0..like.w * like.h).map(|i| {
            let p = [from[0] + ((i % like.w) as f32 + 0.5) * like.cell, from[1] + ((like.h - 1 - i / like.w) as f32 + 0.5) * like.cell, hi[2] + 0.1];
            sc.bvh.hit(p, [0.0, 0.0, -1.0], 0.0, 10.0).map_or([0.0; 3], |h| { let c = sc.base(&sc.surf(&h)); [c[0], c[1], c[2]] })
        }).collect();
        Patch { w: like.w, h: like.h, cell: like.cell, col }
    }).collect())
}

fn blur(a: &[f32], w: usize, h: usize, s: f32) -> Vec<f32> {
    let r = ((s * 2.6).ceil() as usize).max(1);
    let k: Vec<f32> = (0..=r).map(|i| fm::expf(-0.5 * (i as f32 / s).powi(2))).collect();
    let go = |a: &[f32], n: usize, m: usize, at: &dyn Fn(usize, usize) -> usize| {
        let mut out = vec![0f32; a.len()];
        for j in 0..m {
            for i in 0..n {
                let (mut sum, mut all) = (a[at(i, j)] * k[0], k[0]);
                for (q, k) in k.iter().enumerate().skip(1) {
                    if i >= q { sum += a[at(i - q, j)] * k; all += k; }
                    if i + q < n { sum += a[at(i + q, j)] * k; all += k; }
                }
                out[at(i, j)] = sum / all;
            }
        }
        out
    };
    let x = go(a, w, h, &|i, j| j * w + i);
    go(&x, h, w, &|i, j| i * w + j)
}

fn spots(a: &[f32], w: usize, h: usize, cell: f32, cut: f32) -> [f32; SPOT] {
    let mut seen = vec![false; w * h];
    let (mut list, mut area) = (Vec::<(f32, V2, f32)>::new(), 0usize);
    for s in 0..w * h {
        if seen[s] || a[s] < cut {
            continue;
        }
        let (mut open, mut own) = (vec![s], Vec::new());
        seen[s] = true;
        while let Some(i) = open.pop() {
            own.push(i);
            let (x, y) = (i % w, i / w);
            for (ok, j) in [(x > 0, i.wrapping_sub(1)), (x + 1 < w, i + 1), (y > 0, i.wrapping_sub(w)), (y + 1 < h, i + w)] {
                if ok && !seen[j] && a[j] >= cut {
                    seen[j] = true;
                    open.push(j);
                }
            }
        }
        area += own.len();
        if own.len() < 2 {
            continue;
        }
        let n = own.len() as f32;
        let mid = own.iter().fold([0f32; 2], |m, i| [m[0] + (i % w) as f32 / n, m[1] + (i / w) as f32 / n]);
        let (mut xx, mut yy, mut xy) = (0f32, 0f32, 0f32);
        own.iter().for_each(|i| { let (x, y) = ((i % w) as f32 - mid[0], (i / w) as f32 - mid[1]); xx += x * x / n; yy += y * y / n; xy += x * y / n; });
        let (t, d) = ((xx + yy) * 0.5, fm::sqrtf(((xx - yy) * 0.5).powi(2) + xy * xy));
        list.push((fm::sqrtf(n * 1.273) * cell, mid, fm::sqrtf((t + d + 0.08) / (t - d + 0.08).max(0.02))));
    }
    if list.is_empty() {
        return [area as f32 / (w * h) as f32, 0.0, 0.0, 0.0, 1.0, 1.0];
    }
    let mut far = 0f32;
    let some: Vec<&(f32, V2, f32)> = list.iter().step_by(list.len().div_ceil(400)).collect();
    some.iter().for_each(|p| far += list.iter().map(|q| (p.1[0] - q.1[0]).powi(2) + (p.1[1] - q.1[1]).powi(2)).filter(|d| *d > 0.01).fold(f32::MAX, f32::min).min((w * w) as f32).sqrt() / some.len() as f32);
    let even = 0.5 * fm::sqrtf((w * h) as f32 / list.len() as f32);
    let long = list.iter().map(|x| x.2).sum::<f32>() / list.len() as f32;
    list.sort_by(|a, b| a.0.total_cmp(&b.0));
    let at = |k: f32| list[((list.len() - 1) as f32 * k) as usize].0;
    [area as f32 / (w * h) as f32, list.len() as f32 / ((w * h) as f32 * cell * cell), at(0.5), at(0.95), long, far / even]
}

pub fn traits(p: &Patch) -> Trait {
    let (w, h) = (p.w, p.h);
    let lum: Vec<f32> = p.col.iter().map(|c| fm::logf((0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]).max(0.002))).collect();
    let slow = blur(&lum, w, h, w.min(h) as f32 * 0.22);
    let mut a: Vec<f32> = lum.iter().zip(&slow).map(|(a, b)| a - b).collect();
    let mut order = a.clone();
    order.sort_by(f32::total_cmp);
    let at = |k: f32| order[((order.len() - 1) as f32 * k) as usize];
    let (lo, hi) = (at(0.001), at(0.999));
    a.iter_mut().for_each(|x| *x = x.clamp(lo, hi));
    let tails = [0.02, 0.15, 0.5, 0.85, 0.98].map(at);
    let (mut power, mut way) = ([0f32; BANDS], [[0f32; 2]; BANDS]);
    let mut was = a.clone();
    for k in 0..BANDS {
        let s = 0.9 * (w.min(h) as f32 / 9.0).powf(k as f32 / (BANDS - 1) as f32);
        let now = blur(&a, w, h, s);
        let d: Vec<f32> = was.iter().zip(&now).map(|(x, y)| x - y).collect();
        power[k] = fm::sqrtf(d.iter().map(|x| x * x).sum::<f32>() / d.len() as f32);
        let (mut c2, mut s2, mut all) = (0f64, 0f64, 1e-12f64);
        for y in 1..h - 1 {
            for x in 1..w - 1 {
                let i = y * w + x;
                let (gx, gy) = ((d[i + 1] - d[i - 1]) as f64, (d[i + w] - d[i - w]) as f64);
                (c2, s2, all) = (c2 + gx * gx - gy * gy, s2 + 2.0 * gx * gy, all + gx * gx + gy * gy);
            }
        }
        way[k] = [(c2 / all) as f32, (s2 / all) as f32];
        was = now;
    }
    let dev = fm::sqrtf(a.iter().map(|x| x * x).sum::<f32>() / a.len() as f32).max(0.01);
    let fine = blur(&a, w, h, 0.7);
    let spots = [-1.0f32, 1.0].map(|s| spots(&fine.iter().map(|x| x * s).collect::<Vec<_>>(), w, h, p.cell, dev * 1.7));
    let labs: Vec<V3> = p.col.iter().map(|c| crate::fit_img::lab(*c)).collect();
    let n = labs.len() as f32;
    let hue = labs.iter().fold([0f32; 3], |m, c| madd(m, *c, 1.0 / n));
    let var = labs.iter().map(|c| (c[0] - hue[0]).powi(2)).sum::<f32>().max(1e-6);
    let tint = [1, 2].map(|k| labs.iter().map(|c| (c[0] - hue[0]) * (c[k] - hue[k])).sum::<f32>() / var);
    Trait { power, way, tails, spots, hue, tint }
}

pub fn mean(l: &[Trait]) -> Trait {
    let n = l.len() as f32;
    let m = |f: &dyn Fn(&Trait) -> f32| l.iter().map(f).sum::<f32>() / n;
    Trait {
        power: std::array::from_fn(|k| m(&|t| t.power[k])),
        way: std::array::from_fn(|k| [0, 1].map(|j| m(&|t| t.way[k][j]))),
        tails: std::array::from_fn(|k| m(&|t| t.tails[k])),
        spots: std::array::from_fn(|k| std::array::from_fn(|j| m(&|t| t.spots[k][j]))),
        hue: std::array::from_fn(|k| m(&|t| t.hue[k])),
        tint: std::array::from_fn(|k| m(&|t| t.tint[k])),
    }
}

pub fn parts(a: &Trait, b: &Trait) -> [(&'static str, f32); 5] {
    let ratio = |x: f32, y: f32, e: f32| fm::logf((x + e) / (y + e)).abs();
    let soft = |x: f32| x / (1.0 + 0.25 * x);
    let wide = (b.tails[4] - b.tails[0]).max(0.02);
    let light: f32 = b.power.iter().sum::<f32>().max(1e-4);
    [
        ("contrast", (0..BANDS).map(|k| soft(ratio(a.power[k], b.power[k], 0.004) / 0.35)).sum::<f32>() / BANDS as f32),
        ("direction", (0..BANDS).map(|k| { let d = [0, 1].map(|j| a.way[k][j] - b.way[k][j]); fm::sqrtf(d[0] * d[0] + d[1] * d[1]) / 0.25 * b.power[k] / light }).sum::<f32>()),
        ("brightness", (0..5).map(|k| (a.tails[k] - b.tails[k]).abs() / (0.12 * wide)).sum::<f32>() / 5.0),
        ("spots", (0..2).map(|s| { let (p, q) = (&a.spots[s], &b.spots[s]); soft(ratio(p[0], q[0], 0.004) / 0.5) + 0.6 * soft(ratio(p[1], q[1], 20.0) / 0.6) + soft(ratio(p[2], q[2], 0.001) / 0.35) + soft(ratio(p[3], q[3], 0.002) / 0.4) + soft(ratio(p[4], q[4], 0.2) / 0.3) + soft(ratio(p[5], q[5], 0.1) / 0.3) }).sum::<f32>() / 11.0),
        ("color", (0..3).map(|k| (a.hue[k] - b.hue[k]).abs() / [0.03, 0.006, 0.01][k]).sum::<f32>() / 3.0 * 0.6 + (0..2).map(|k| (a.tint[k] - b.tint[k]).abs() / 0.08).sum::<f32>() * 0.2),
    ]
}

pub fn far(a: &Trait, b: &Trait) -> f64 {
    parts(a, b).iter().map(|x| x.1 as f64).sum::<f64>() / 5.0
}

pub fn shown(p: &Patch) -> Tex {
    let k = (520 / p.w.max(p.h)).max(1);
    let mut t = Tex::new((p.w * k) as u32, (p.h * k) as u32, true);
    for y in 0..p.h * k {
        for x in 0..p.w * k {
            let c = p.col[y / k * p.w + x / k];
            t.put(x as u32, y as u32, [crate::color::to_byte(c[0]), crate::color::to_byte(c[1]), crate::color::to_byte(c[2]), 255]);
        }
    }
    t
}
