use crate::cmd_pbr::Maps;
use crate::tnoise::h01;
use engine_core_mesh::v::V3;

const OVERLAP: f32 = 0.3;
const TRIES: u32 = 320;
const PROBES: usize = 3000;
const REGULAR: f32 = 0.45;

fn apart(k: &Maps, a: usize, b: usize) -> f32 {
    let d = |x: f32, y: f32| (x.max(0.0).sqrt() - y.max(0.0).sqrt()).powi(2);
    (0..3).map(|i| d(k.c[a][i], k.c[b][i])).sum::<f32>() + 0.5 * (k.h[a] - k.h[b]).powi(2)
}

fn seam(long: usize, wide: usize, cost: impl Fn(usize, usize) -> f32) -> Vec<usize> {
    let mut best: Vec<f32> = (0..wide).map(|x| cost(0, x)).collect();
    let mut from = vec![0usize; long * wide];
    for y in 1..long {
        let next = (0..wide).map(|x| {
            let at = (x.saturating_sub(1)..=(x + 1).min(wide - 1)).min_by(|a, b| best[*a].total_cmp(&best[*b])).unwrap_or(x);
            from[y * wide + x] = at;
            best[at] + cost(y, x)
        }).collect();
        best = next;
    }
    let mut x = (0..wide).min_by(|a, b| best[*a].total_cmp(&best[*b])).unwrap_or(0);
    let mut path = vec![0; long];
    for y in (0..long).rev() {
        path[y] = x;
        x = from[y * wide + x];
    }
    path
}

fn pitch(k: &Maps, down: bool) -> Option<f32> {
    let (n, m) = (k.n, k.m);
    let (long, step) = if down { (m, n) } else { (n, 1) };
    let most = long * 6 / 10;
    let scores = crate::par::rows(most as u32, &|lag| {
        let lag = lag as usize;
        let held: Vec<usize> = (0..n * m).step_by((n * m / PROBES).max(1) | 1).filter(|i| if down { i / n + lag < m } else { i % n + lag < n }).collect();
        held.iter().map(|i| apart(k, *i, i + lag * step)).sum::<f32>() / held.len().max(1) as f32
    });
    let usual = scores.iter().sum::<f32>() / most as f32;
    let dip = |from: usize, to: usize| (from.max(1)..to.min(most - 1)).filter(|i| scores[*i] <= scores[i - 1] && scores[*i] <= scores[i + 1]).min_by(|a, b| scores[*a].total_cmp(&scores[*b]));
    let first = (long / 40..most - 1).find(|i| *i > 0 && scores[*i] < usual * REGULAR && scores[*i] <= scores[i - 1] && scores[*i] <= scores[i + 1])?;
    let many = (most - 1) / first;
    Some(dip(many * first - first / 4, many * first + first / 4).map_or(first as f32, |far| far as f32 / many as f32))
}

pub fn grow(k: &mut Maps, times: [f32; 2], patch: f32, seed: u32) {
    let (n, m) = (k.n, k.m);
    let size = ((n.min(m) as f32 * patch) as usize).max(12);
    let lap = ((size as f32 * OVERLAP) as usize).max(3);
    let [w, h] = [(n as f32 * times[0], false), (m as f32 * times[1], true)].map(|(x, down)| pitch(k, down).map_or(x, |p| (x / p).round().max(1.0) * p).round() as usize);
    let count = |all: usize| ((all as f32 / (size - lap) as f32).ceil() as usize).max(2);
    let (nx, ny) = (count(w), count(h));
    const NONE: u32 = u32::MAX;
    let mut out = vec![NONE; w * h];
    for j in 0..ny {
        for i in 0..nx {
            let (x0, y0) = (i * w / nx, j * h / ny);
            let (bw, bh) = (((i + 1) * w / nx - x0 + lap).min(n), ((j + 1) * h / ny - y0 + lap).min(m));
            let at = |x: usize, y: usize| ((y0 + y) % h) * w + (x0 + x) % w;
            let held: Vec<(usize, usize, usize)> = (0..bh).flat_map(|y| (0..bw).map(move |x| (x, y))).filter_map(|(x, y)| (out[at(x, y)] != NONE).then(|| (x, y, out[at(x, y)] as usize))).collect();
            let step = (held.len() / PROBES).max(1);
            let scores = crate::par::rows(TRIES, &|t| {
                let pick = |room: usize, z: i32| (h01(t as i32, (j * nx + i) as i32, z, seed) * (room + 1) as f32) as usize;
                let (sx, sy) = (pick(n - bw, 1).min(n - bw), pick(m - bh, 2).min(m - bh));
                (held.iter().step_by(step).map(|(x, y, o)| apart(k, *o, (sy + y) * n + sx + x)).sum::<f32>(), sx, sy)
            });
            let (_, sx, sy) = scores.into_iter().min_by(|a, b| a.0.total_cmp(&b.0)).expect("at least one try");
            let cost = |x: usize, y: usize| match out[at(x, y)] { NONE => 0.0, o => apart(k, o as usize, (sy + y) * n + sx + x) };
            let (last_x, last_y) = (i + 1 == nx, j + 1 == ny);
            let left = (i > 0).then(|| seam(bh, lap, |y, x| cost(x, y)));
            let right = last_x.then(|| seam(bh, lap, |y, x| cost(bw - lap + x, y)));
            let top = (j > 0).then(|| seam(bw, lap, |x, y| cost(x, y)));
            let bottom = last_y.then(|| seam(bw, lap, |x, y| cost(x, bh - lap + y)));
            let fresh = |x: usize, y: usize| left.as_ref().is_none_or(|s| x >= s[y]) && right.as_ref().is_none_or(|s| x < bw - lap + s[y]) && top.as_ref().is_none_or(|s| y >= s[x]) && bottom.as_ref().is_none_or(|s| y < bh - lap + s[x]);
            let put: Vec<(usize, u32)> = (0..bh).flat_map(|y| (0..bw).map(move |x| (x, y))).filter(|(x, y)| out[at(*x, *y)] == NONE || fresh(*x, *y)).map(|(x, y)| (at(x, y), ((sy + y) * n + sx + x) as u32)).collect();
            put.into_iter().for_each(|(to, from)| out[to] = from);
        }
    }
    let take = |v: &[f32]| out.iter().map(|i| v[*i as usize]).collect::<Vec<f32>>();
    let c: Vec<V3> = out.iter().map(|i| k.c[*i as usize]).collect();
    (k.h, k.r, k.metal) = (take(&k.h), take(&k.r), take(&k.metal));
    (k.c, k.n, k.m) = (c, w, h);
}
