use engine_core_mesh::v::*;
use std::f32::consts::PI;

const GRID: usize = 1024;

pub struct Piece {
    pts: Vec<V2>,
    tris: Vec<[u32; 3]>,
    group: usize,
    w: f32,
    h: f32,
    turn: V2,
    low: V2,
    area: f32,
}

type Shape = (Vec<i32>, Vec<i32>);

impl Piece {
    pub fn new(uv: &[V2], tris: &[[u32; 3]], group: usize) -> Piece {
        let spun = |a: f32| -> (Vec<V2>, V2, V2) {
            let (c, s) = (a.cos(), a.sin());
            let p: Vec<V2> = uv.iter().map(|q| [q[0] * c - q[1] * s, q[0] * s + q[1] * c]).collect();
            let lim = p.iter().fold(([f32::MAX; 2], [f32::MIN; 2]), |(l, h), q| ([l[0].min(q[0]), l[1].min(q[1])], [h[0].max(q[0]), h[1].max(q[1])]));
            (p, lim.0, lim.1)
        };
        let best = (0..36).map(|k| k as f32 * PI / 36.0).map(|a| { let (_, l, h) = spun(a); (a, h[0] - l[0], h[1] - l[1]) }).filter(|x| x.1 >= x.2).min_by(|a, b| (a.1 * a.2).total_cmp(&(b.1 * b.2))).map_or(0.0, |x| x.0);
        let (p, low, hi) = spun(best);
        let pts: Vec<V2> = p.iter().map(|q| [q[0] - low[0], q[1] - low[1]]).collect();
        let area = tris.iter().map(|t| { let q = t.map(|v| pts[v as usize]); ((q[1][0] - q[0][0]) * (q[2][1] - q[0][1]) - (q[1][1] - q[0][1]) * (q[2][0] - q[0][0])).abs() * 0.5 }).sum();
        Piece { pts, tris: tris.to_vec(), group, w: (hi[0] - low[0]).max(1e-9), h: (hi[1] - low[1]).max(1e-9), turn: [best.cos(), best.sin()], low, area }
    }

    fn shape(&self, s: f32, pad: i32, over: bool) -> Shape {
        let cols = (self.w * s).ceil() as usize + 1;
        let (mut lo, mut hi) = (vec![f32::MAX; cols], vec![f32::MIN; cols]);
        let at = |v: u32| { let q = self.pts[v as usize]; if over { [(self.w - q[0]) * s, (self.h - q[1]) * s] } else { [q[0] * s, q[1] * s] } };
        for t in &self.tris {
            let q = t.map(at);
            for k in 0..3 {
                let (a, b) = if q[k][0] <= q[(k + 1) % 3][0] { (q[k], q[(k + 1) % 3]) } else { (q[(k + 1) % 3], q[k]) };
                for c in a[0].max(0.0) as usize..=(b[0] as usize).min(cols - 1) {
                    let y = |x: f32| if b[0] - a[0] > 1e-9 { a[1] + (b[1] - a[1]) * ((x - a[0]) / (b[0] - a[0])).clamp(0.0, 1.0) } else { a[1] };
                    for v in if b[0] - a[0] > 1e-9 { [y(c as f32), y(c as f32 + 1.0)] } else { [a[1], b[1]] } {
                        (lo[c], hi[c]) = (lo[c].min(v), hi[c].max(v));
                    }
                }
            }
        }
        let n = cols + 2 * pad as usize;
        let (mut bot, mut top) = (vec![i32::MAX; n], vec![i32::MIN; n]);
        for c in (0..cols).filter(|c| lo[*c] <= hi[*c]) {
            for k in c..=c + 2 * pad as usize {
                if k < n {
                    bot[k] = bot[k].min(lo[c].floor() as i32);
                    top[k] = top[k].max(hi[c].ceil() as i32 + 2 * pad);
                }
            }
        }
        (bot, top)
    }
}

fn attempt(pieces: &[Piece], order: &[usize], s: f32, pad: i32, apart: i32, tall: i32) -> Option<Vec<([i32; 2], bool)>> {
    let room = GRID as f32 - 2.0 * pad as f32 - 1.0;
    if !s.is_finite() || pieces.iter().any(|p| p.w * s >= room || p.h * s >= room) {
        return None;
    }
    let mut sky = vec![0i32; GRID];
    let mut out = vec![([0i32; 2], false); pieces.len()];
    let mut now = order.first().map_or(0, |i| pieces[*i].group);
    for i in order {
        if pieces[*i].group != now {
            now = pieces[*i].group;
            let old = sky.clone();
            for (x, y) in sky.iter_mut().enumerate() {
                let near = &old[x.saturating_sub(apart as usize)..(x + apart as usize + 1).min(GRID)];
                *y = near.iter().copied().max().filter(|m| *m > 0).map_or(0, |m| m.min(*y + apart * 3).max(*y) + apart);
            }
        }
        let mut best: Option<((i64, usize), i32, bool, Shape)> = None;
        for over in [false, true] {
            let (bot, top) = pieces[*i].shape(s, pad, over);
            let n = bot.len();
            if n > GRID {
                return None;
            }
            let high = top.iter().copied().max().unwrap_or(0);
            let mut found: Option<((i64, usize), i32)> = None;
            for x in 0..=GRID - n {
                let most = found.map_or(i64::MAX, |f| f.0.0);
                let mut y = 0i32;
                for k in 0..n {
                    if bot[k] != i32::MAX {
                        y = y.max(sky[x + k] - bot[k]);
                        if (y + high) as i64 * 4096 >= most {
                            break;
                        }
                    }
                }
                if (y + high) as i64 * 4096 >= most {
                    continue;
                }
                let waste: i64 = (0..n).filter(|k| bot[*k] != i32::MAX).map(|k| (y + bot[k] - sky[x + k]) as i64).sum::<i64>() / n as i64;
                let cost = ((y + high) as i64 * 4096 + waste.min(4095), x);
                if found.is_none_or(|f| cost < f.0) {
                    found = Some((cost, y));
                }
            }
            if let Some((cost, y)) = found && best.as_ref().is_none_or(|b| cost < b.0) {
                best = Some((cost, y, over, (bot, top)));
            }
        }
        let ((_, x), y, over, (_, top)) = best?;
        for (k, t) in top.iter().enumerate().filter(|t| *t.1 != i32::MIN) {
            if y + t > tall {
                return None;
            }
            sky[x + k] = sky[x + k].max(y + t);
        }
        out[*i] = ([x as i32, y], over);
    }
    Some(out)
}

pub fn place(pieces: &[Piece], size: u32, tall: u32, pad: u32) -> Option<(Vec<[f32; 4]>, f32)> {
    let mut order: Vec<usize> = (0..pieces.len()).collect();
    order.sort_by(|a, b| pieces[*a].group.cmp(&pieces[*b].group).then(pieces[*b].h.total_cmp(&pieces[*a].h)).then(a.cmp(b)));
    let up = size as f32 / GRID as f32;
    let pad = ((pad as f32 / up).ceil() as i32).max(1);
    let tall = (tall as f32 / up) as i32;
    let total: f32 = pieces.iter().map(|p| p.area).sum::<f32>().max(1e-12);
    let mut hi = GRID as f32 / total.sqrt();
    let mut lo = hi * 0.5;
    let mut best = None;
    for _ in 0..12 {
        best = attempt(pieces, &order, lo, pad, pad * 4, tall);
        if best.is_some() {
            break;
        }
        (hi, lo) = (lo, lo * 0.5);
    }
    let mut best = best?;
    for _ in 0..8 {
        let mid = 0.5 * (lo + hi);
        match attempt(pieces, &order, mid, pad, pad * 4, tall) {
            Some(x) => (lo, best) = (mid, x),
            None => hi = mid,
        }
    }
    let spots = pieces.iter().zip(&best).map(|(p, (at, over))| {
        let k = lo * up;
        let o = [0, 1].map(|i| (at[i] + pad) as f32 * up);
        if *over { [-p.turn[0], -p.turn[1], o[0] + (p.w + p.low[0]) * k, o[1] + (p.h + p.low[1]) * k] } else { [p.turn[0], p.turn[1], o[0] - p.low[0] * k, o[1] - p.low[1] * k] }
    }).collect();
    Some((spots, lo * up))
}
