use engine_core_base::fm;

pub struct Packing {
    pub place: Vec<[f32; 5]>,
    pub density: f32,
    pub fill: f32,
}

struct Piece {
    pts: Vec<[f32; 2]>,
    tris: Vec<[u32; 3]>,
    w: f32,
    h: f32,
    cs: f32,
    sn: f32,
    min: [f32; 2],
    area: f32,
}

fn prepare(uv: &[[f32; 2]], tris: &[[u32; 3]]) -> Piece {
    let mut best: Option<(f32, f32, f32, [f32; 4])> = None;
    for step in 0..18 {
        let a = step as f32 * (fm::PIF / 18.0);
        let (cs, sn) = (fm::cosf(a), fm::sinf(a));
        let (mut lo, mut hi) = ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]);
        for p in uv {
            let q = [p[0] * cs - p[1] * sn, p[0] * sn + p[1] * cs];
            lo = [lo[0].min(q[0]), lo[1].min(q[1])];
            hi = [hi[0].max(q[0]), hi[1].max(q[1])];
        }
        let (w, h) = (hi[0] - lo[0], hi[1] - lo[1]);
        if w >= h && best.is_none_or(|b| w * h < b.0 - 1e-12) {
            best = Some((w * h, cs, sn, [lo[0], lo[1], w, h]));
        }
    }
    let (_, cs, sn, b) = best.unwrap_or((0.0, 1.0, 0.0, [0.0, 0.0, 1e-6, 1e-6]));
    let pts: Vec<[f32; 2]> = uv.iter().map(|p| [p[0] * cs - p[1] * sn - b[0], p[0] * sn + p[1] * cs - b[1]]).collect();
    let area = tris.iter().map(|t| {
        let (a, bb, c) = (pts[t[0] as usize], pts[t[1] as usize], pts[t[2] as usize]);
        0.5 * ((bb[0] - a[0]) * (c[1] - a[1]) - (bb[1] - a[1]) * (c[0] - a[0])).abs()
    }).sum();
    Piece { pts, tris: tris.to_vec(), w: b[2].max(1e-9), h: b[3].max(1e-9), cs, sn, min: [b[0], b[1]], area }
}

fn profile(p: &Piece, s: f32, pad: u32) -> (Vec<i32>, Vec<i32>) {
    let cols = (p.w * s).ceil() as usize + 1;
    let (mut lo, mut hi) = (vec![f32::INFINITY; cols], vec![f32::NEG_INFINITY; cols]);
    for t in &p.tris {
        let q = t.map(|v| [p.pts[v as usize][0] * s, p.pts[v as usize][1] * s]);
        let (x0, x1) = (q.iter().fold(f32::INFINITY, |m, v| m.min(v[0])), q.iter().fold(f32::NEG_INFINITY, |m, v| m.max(v[0])));
        for c in (x0.floor().max(0.0) as usize)..=(x1.floor() as usize).min(cols - 1) {
            let (l, r) = (c as f32, c as f32 + 1.0);
            for k in 0..3 {
                let (a, b) = (q[k], q[(k + 1) % 3]);
                let (a, b) = if a[0] <= b[0] { (a, b) } else { (b, a) };
                if b[0] < l || a[0] > r {
                    continue;
                }
                let at = |x: f32| if b[0] - a[0] > 1e-12 { a[1] + (b[1] - a[1]) * ((x - a[0]) / (b[0] - a[0])).clamp(0.0, 1.0) } else { a[1] };
                for y in [at(l.max(a[0])), at(r.min(b[0]))] {
                    lo[c] = lo[c].min(y);
                    hi[c] = hi[c].max(y);
                }
                if b[0] - a[0] <= 1e-12 {
                    lo[c] = lo[c].min(b[1]);
                    hi[c] = hi[c].max(b[1]);
                }
            }
        }
    }
    let pad = pad as usize;
    let n = cols + 2 * pad;
    let (mut bot, mut top) = (vec![i32::MAX; n], vec![i32::MIN; n]);
    for c in 0..cols {
        if lo[c] > hi[c] {
            continue;
        }
        for k in c..=c + 2 * pad {
            bot[k] = bot[k].min(lo[c].floor() as i32);
            top[k] = top[k].max(hi[c].ceil() as i32 + 2 * pad as i32);
        }
    }
    (bot, top)
}

fn attempt(pieces: &[Piece], order: &[usize], s: f32, res: usize, pad: u32) -> Option<Vec<[i32; 2]>> {
    let room = res as f32 - 2.0 * pad as f32;
    if !s.is_finite() || pieces.iter().any(|p| !(p.w * s < room && p.h * s <= room)) {
        return None;
    }
    let mut sky = vec![0i32; res];
    let mut out = vec![[0i32; 2]; pieces.len()];
    for &i in order {
        let (bot, top) = profile(&pieces[i], s, pad);
        let n = bot.len();
        if n > res {
            return None;
        }
        let mut best = (i32::MAX, 0usize);
        for x in 0..=res - n {
            let mut y = 0i32;
            for k in 0..n {
                if bot[k] != i32::MAX {
                    y = y.max(sky[x + k] - bot[k]);
                    if y >= best.0 {
                        break;
                    }
                }
            }
            if y < best.0 {
                best = (y, x);
            }
        }
        let (y, x) = best;
        for k in 0..n {
            if top[k] != i32::MIN {
                if y + top[k] > res as i32 {
                    return None;
                }
                sky[x + k] = y + top[k];
            }
        }
        out[i] = [x as i32, y];
    }
    Some(out)
}

pub fn pack(charts: &[(&[[f32; 2]], &[[u32; 3]])], res: u32, pad: u32) -> Packing {
    let pieces: Vec<Piece> = charts.iter().map(|(uv, t)| prepare(uv, t)).collect();
    let mut order: Vec<usize> = (0..pieces.len()).collect();
    order.sort_by(|a, b| pieces[*b].h.total_cmp(&pieces[*a].h).then(pieces[*b].w.total_cmp(&pieces[*a].w)).then(a.cmp(b)));
    let total: f32 = pieces.iter().map(|p| p.area).sum::<f32>().max(1e-12);
    let grid = res.min(1024) as usize;
    let gpad = ((pad as f32 * grid as f32 / res as f32).ceil() as u32).max(1);
    let (mut lo, mut hi) = (0f32, grid as f32 / total.sqrt());
    let mut best: Option<(f32, Vec<[i32; 2]>)> = None;
    let mut s = hi * 0.5;
    for _ in 0..12 {
        match attempt(&pieces, &order, s, grid, gpad) {
            Some(p) => {
                lo = s;
                best = Some((s, p));
                break;
            }
            None => {
                hi = s;
                s *= 0.5;
            }
        }
    }
    for _ in 0..9 {
        if best.is_none() {
            break;
        }
        let mid = 0.5 * (lo + hi);
        match attempt(&pieces, &order, mid, grid, gpad) {
            Some(p) => {
                lo = mid;
                best = Some((mid, p));
            }
            None => hi = mid,
        }
    }
    let (s, offs) = best.unwrap_or((0.0, vec![[0, 0]; pieces.len()]));
    let up = res as f32 / grid as f32;
    let place = pieces.iter().zip(&offs).map(|(p, o)| {
        let k = s * up;
        [p.cs, p.sn, (o[0] as f32 + gpad as f32) * up - p.min[0] * k, (o[1] as f32 + gpad as f32) * up - p.min[1] * k, k]
    }).collect();
    Packing { place, density: s * up, fill: total * s * s / (grid * grid) as f32 }
}
