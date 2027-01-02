use crate::fair::{P3, Row, Skyline, ders};
use crate::flat::{Flat, minus, within};
use crate::trim::{Cut, P2, Work, cut};
use engine_core_mesh::v::*;
use std::collections::{HashMap, HashSet};

pub struct Side {
    pub line: Vec<P2>,
    pub join: i32,
}

pub struct Seam {
    pub join: i32,
    pub gap: f32,
    pub turn: f32,
    pub bend: f32,
}

const N: usize = 30;

struct Well {
    lo: P2,
    size: f64,
    x: Vec<P3>,
    soft: Vec<(Vec<P2>, i32)>,
    band: f64,
}

fn near(l: &[P2], p: P2) -> (f64, P2) {
    let mut best = (f64::MAX, [1.0, 0.0]);
    for w in l.windows(2) {
        let (d, e) = (minus(w[1], w[0]), minus(p, w[0]));
        let t = ((d[0] * e[0] + d[1] * e[1]) / (d[0] * d[0] + d[1] * d[1]).max(1e-18)).clamp(0.0, 1.0);
        let r = [e[0] - d[0] * t, e[1] - d[1] * t];
        let far = r[0].hypot(r[1]);
        if far < best.0 {
            best = (far, if far > 1e-12 { [r[0] / far, r[1] / far] } else { let l = d[0].hypot(d[1]).max(1e-12); [-d[1] / l, d[0] / l] });
        }
    }
    best
}

fn ramp(t: f64, join: i32) -> f64 {
    let t = t.clamp(0.0, 1.0);
    match join { 0 => 1.0 - (1.0 - t).powi(3), 1 => t * t * (3.0 - 2.0 * t), _ => t * t * t * (10.0 - 15.0 * t + 6.0 * t * t) }
}

impl Well {
    fn row(&self, p: P2, dx: usize, dy: usize) -> Row {
        let u = [0, 1].map(|k| (p[k] - self.lo[k]) / self.size);
        let ((i, a), (j, b)) = (ders(N, u[0]), ders(N, u[1]));
        let k = self.size.powi(-((dx + dy) as i32));
        (0..4).flat_map(|r| (0..4).map(move |s| ((i + r) * N + j + s, [a[dx][r] * b[dy][s] * k]))).collect()
    }

    fn raw(&self, p: P2) -> f64 {
        self.row(p, 0, 0).iter().map(|(i, w)| self.x[*i][0] * w[0]).sum()
    }

    pub fn deep(&self, p: P2) -> f64 {
        self.soft.iter().fold(self.raw(p), |s, (l, join)| { let (d, _) = near(l, p); if d < self.band { s * ramp(d / self.band, *join) } else { s } })
    }

    fn slope(&self, p: P2) -> P2 {
        let h = 2e-5;
        [[h, 0.0], [0.0, h]].map(|d| (self.deep([p[0] + d[0], p[1] + d[1]]) - self.deep([p[0] - d[0], p[1] - d[1]])) / (2.0 * h))
    }
}

fn every(l: &[P2], step: f64) -> Vec<P2> {
    l.windows(2).flat_map(|w| { let d = minus(w[1], w[0]); let n = (d[0].hypot(d[1]) / step).ceil().max(1.0) as usize; (0..n).map(move |i| { let t = i as f64 / n as f64; [w[0][0] + d[0] * t, w[0][1] + d[1] * t] }) }).chain(l.last().copied()).collect()
}

fn dig(ring: &[P2], sides: &[Side], depth: &[[f64; 3]]) -> Well {
    let (lo, hi) = ring.iter().fold(([f64::MAX; 2], [f64::MIN; 2]), |(l, h), p| ([l[0].min(p[0]), l[1].min(p[1])], [h[0].max(p[0]), h[1].max(p[1])]));
    let size = (hi[0] - lo[0]).max(hi[1] - lo[1]).max(1e-6) * 1.02;
    let mut w = Well { lo: [lo[0] - size * 0.01, lo[1] - size * 0.01], size, x: Vec::new(), soft: sides.iter().filter(|s| s.join >= 0).map(|s| (s.line.clone(), s.join)).collect(), band: size * 0.04 };
    let mut m = Skyline::new(N * N);
    let cells = (N - 3) * 2;
    let scale = size.powi(4);
    for i in 0..cells {
        for j in 0..cells {
            let p = [w.lo[0] + size * (i as f64 + 0.5) / cells as f64, w.lo[1] + size * (j as f64 + 0.5) / cells as f64];
            let own = if within(std::slice::from_ref(&ring.to_vec()), p) { 1.0 } else { 1e-3 };
            for (dx, dy, k) in [(3, 0, 1.0), (2, 1, 3.0), (1, 2, 3.0), (0, 3, 1.0)] {
                m.add(&w.row(p, dx, dy), [own * k * scale / (cells * cells) as f64]);
            }
        }
    }
    (0..N * N).for_each(|i| m.add(&vec![(i, [1.0])], [1e-9]));
    let (step, hold) = (size / 90.0, 1e7 / size / size);
    for s in sides.iter().filter(|s| s.join >= 0) {
        for p in every(&s.line, step) {
            m.add(&w.row(p, 0, 0), [hold]);
            if s.join >= 1 {
                [(1, 0), (0, 1)].iter().for_each(|(a, b)| m.add(&w.row(p, *a, *b), [hold * size * size * 0.1]));
            }
            if s.join >= 2 {
                [(2, 0), (1, 1), (0, 2)].iter().for_each(|(a, b)| m.add(&w.row(p, *a, *b), [hold * size.powi(4) * 0.01]));
            }
        }
    }
    let loose = 1e4 / size / size;
    let mut b = vec![[0f64; 3]; N * N];
    for d in depth {
        let r = w.row([d[0], d[1]], 0, 0);
        r.iter().for_each(|(i, k)| b[*i][0] += k[0] * d[2] * loose);
        m.add(&r, [loose]);
    }
    m.solve(&mut b);
    w.x = b;
    let (top, low) = depth.iter().fold((0.0, 1e-12), |(t, l), d| { let g = w.raw([d[0], d[1]]); (t + g * d[2], l + g * g) });
    w.x.iter_mut().for_each(|x| x[0] *= top / low);
    w
}

fn finer(w: &mut Work, inside: &mut Vec<bool>, rim: &mut HashSet<(u32, u32)>, step: f32) {
    for _ in 0..7 {
        let mut mids: HashMap<(u32, u32), u32> = HashMap::new();
        let key = |a: u32, b: u32| (a.min(b), a.max(b));
        let long: Vec<(u32, u32)> = w.tris.iter().zip(inside.iter()).filter(|x| *x.1).flat_map(|(t, _)| (0..3).map(|k| key(t[k], t[(k + 1) % 3]))).filter(|e| dist(w.p[e.0 as usize], w.p[e.1 as usize]) > step).collect();
        if long.is_empty() {
            break;
        }
        for e in long {
            if mids.contains_key(&e) {
                continue;
            }
            let (a, b) = (e.0 as usize, e.1 as usize);
            let d = sub(w.p[b], w.p[a]);
            let lift = mul(sub(mul(w.n[a], dot(d, w.n[a])), mul(w.n[b], dot(d, w.n[b]))), 0.125);
            let own = rim.remove(&e);
            let v = crate::trim::blend(w, &[(e.0, 0.5), (e.1, 0.5)]);
            w.p[v as usize] = add(w.p[v as usize], lift);
            mids.insert(e, v);
            if own {
                rim.extend([key(e.0, v), key(e.1, v)]);
            }
        }
        let (was, had) = (std::mem::take(&mut w.tris), std::mem::take(inside));
        for (t, own) in was.into_iter().zip(had) {
            let m = [0, 1, 2].map(|k| mids.get(&key(t[k], t[(k + 1) % 3])).copied());
            let mut put = |l: &[[u32; 3]]| l.iter().for_each(|t| { w.tris.push(*t); inside.push(own) });
            match m.iter().flatten().count() {
                0 => put(&[t]),
                3 => { let [a, b, c] = m.map(|x| x.unwrap_or(0)); put(&[[t[0], a, c], [a, t[1], b], [c, b, t[2]], [a, b, c]]) }
                1 => { let k = m.iter().position(Option::is_some).unwrap_or(0); let (v, r) = (m[k].unwrap_or(0), [t[k], t[(k + 1) % 3], t[(k + 2) % 3]]); put(&[[r[0], v, r[2]], [v, r[1], r[2]]]) }
                _ => { let k = m.iter().position(Option::is_none).unwrap_or(0); let r = [t[k], t[(k + 1) % 3], t[(k + 2) % 3]]; let (b, c) = (m[(k + 1) % 3].unwrap_or(0), m[(k + 2) % 3].unwrap_or(0)); put(&[[r[0], r[1], b], [r[0], b, c], [c, b, r[2]]]) }
            }
        }
    }
}

pub fn dent(w: &mut Work, axes: [V3; 3], sides: &[Side], depth: &[[f64; 3]]) -> Result<Vec<Seam>, String> {
    let ring: Vec<P2> = sides.iter().flat_map(|s| s.line[..s.line.len() - 1].to_vec()).collect();
    let made = cut(w, &Cut { axes, rings: vec![ring.clone()], inside: true, gap: 0.0, round: 0.0, through: false, all: true }, 0);
    if made == 0 {
        return Err("The dent outline does not enclose the surface. Check from and the position of the line".into());
    }
    let flat = Flat::new(w, &axes, false);
    let mut inside = vec![false; w.tris.len()];
    let rings = [ring.clone()];
    flat.faces.iter().for_each(|t| { let q = w.tris[*t as usize].map(|i| flat.q[i as usize]); inside[*t as usize] = within(&rings, [0, 1].map(|k| (q[0][k] + q[1][k] + q[2][k]) / 3.0)) });
    let mut rim: HashSet<(u32, u32)> = w.marks.keys().map(|e| (e.0.min(e.1), e.0.max(e.1))).collect();
    w.marks.clear();
    let well = dig(&ring, sides, depth);
    finer(w, &mut inside, &mut rim, (well.size as f32 / 70.0).clamp(0.002, 0.02));
    let q = |p: V3| -> P2 { [0, 1].map(|k| (0..3).map(|c| p[c] as f64 * axes[k][c] as f64).sum()) };
    let on: HashSet<u32> = rim.iter().flat_map(|e| [e.0, e.1]).collect();
    let whose = |p: P2| sides.iter().map(|s| near(&s.line, p).0).enumerate().filter(|x| x.1 < 1e-5).map(|x| x.0).collect::<Vec<_>>();
    let mut own: HashMap<u32, u32> = HashMap::new();
    let mut seams: Vec<Seam> = sides.iter().map(|s| Seam { join: s.join, gap: 0.0, turn: 0.0, bend: 0.0 }).collect();
    for (t, _) in inside.iter().enumerate().filter(|x| *x.1) {
        for k in 0..3 {
            let v = w.tris[t][k];
            let id = match own.get(&v) {
                Some(i) => *i,
                None => {
                    let (p, n) = (w.p[v as usize], w.n[v as usize]);
                    let at = q(p);
                    let hit = if on.contains(&v) { whose(at) } else { Vec::new() };
                    let shut = hit.iter().map(|i| sides[*i].join).max();
                    let (deep, slope) = (if shut.is_some_and(|j| j >= 0) { 0.0 } else { well.deep(at) }, if shut.is_some_and(|j| j >= 1) { [0.0; 2] } else { well.slope(at) });
                    let up = dot(n, axes[2]).max(0.02);
                    let m = norm_or(add(mul(n, 1.0 / up), add(mul(axes[0], slope[0] as f32), mul(axes[1], slope[1] as f32))), n);
                    let to = madd(p, axes[2], -deep as f32);
                    for i in hit.iter().filter(|i| sides[**i].join >= 0) {
                        let s = &mut seams[*i];
                        let (_, side) = near(&sides[*i].line, at);
                        let h = 1e-3;
                        let line = [side, [-side[0], -side[1]]].into_iter().map(|d| [1.0, 2.0].map(|k| well.deep([at[0] + d[0] * h * k, at[1] + d[1] * h * k]))).max_by(|a, b| a[1].abs().total_cmp(&b[1].abs())).unwrap_or([0.0; 2]);
                        s.gap = s.gap.max(dist(p, to) * 1000.0);
                        s.turn = s.turn.max(((line[0] / h).abs() as f32 * up).atan().to_degrees());
                        s.bend = s.bend.max((((line[1] - 2.0 * line[0]) / (h * h)).abs() * up as f64) as f32);
                    }
                    let i = if on.contains(&v) && shut.is_none_or(|j| j < 1) { crate::trim::blend(w, &[(v, 1.0)]) } else { v };
                    (w.p[i as usize], w.n[i as usize]) = (to, m);
                    own.insert(v, i);
                    i
                }
            };
            w.tris[t][k] = id;
        }
    }
    Ok(seams)
}
