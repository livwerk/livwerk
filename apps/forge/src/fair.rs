use crate::sheet::{Kink, Sheet};
use engine_core_mesh::v::*;

pub type P3 = [f64; 3];

pub struct Fold {
    pub from: f32,
    pub to: f32,
    pub round: Vec<f32>,
}

pub struct Line {
    pub p: Vec<V3>,
    pub fit: f32,
    pub fold: Option<Fold>,
}

#[derive(Clone)]
pub struct Off {
    pub most: f32,
    pub over: f32,
    pub at: V3,
    pub mean: f32,
}

struct Crease {
    v: f64,
    wide: f64,
    from: f64,
    to: f64,
    n: usize,
    base: usize,
}

#[derive(Clone)]
struct Dot {
    p: P3,
    u: f64,
    v: f64,
    slide: [bool; 2],
    tol: f64,
    home: [f64; 2],
    room: [f64; 2],
}

struct Net {
    nu: usize,
    nv: usize,
    size: [f64; 2],
    folds: Vec<Crease>,
    all: usize,
}

pub type Row<const N: usize = 1> = Vec<(usize, [f64; N])>;

pub fn ders(n: usize, t: f64) -> (usize, [[f64; 4]; 4]) {
    let spans = n - 3;
    let x = t.clamp(0.0, 1.0) * spans as f64;
    let s = (x as usize).min(spans - 1);
    let m = spans as f64;
    let knot: [f64; 8] = core::array::from_fn(|i| ((s + i) as i64 - 3).clamp(0, spans as i64) as f64);
    let mut low = [[0f64; 5]; 4];
    low[0][3] = 1.0;
    for p in 1..4 {
        for r in 3 - p..4 {
            let (a, b) = (knot[r + p] - knot[r], knot[r + p + 1] - knot[r + 1]);
            let left = if a > 0.0 { (x - knot[r]) / a * low[p - 1][r] } else { 0.0 };
            let right = if b > 0.0 { (knot[r + p + 1] - x) / b * low[p - 1][r + 1] } else { 0.0 };
            low[p][r] = left + right;
        }
    }
    let mut out = [[0f64; 4]; 4];
    out[0].copy_from_slice(&low[3][..4]);
    let mut scale = 1.0;
    for k in 1..4 {
        scale *= m;
        let mut d = low[3 - k];
        for p in 4 - k..4 {
            for r in 0..4 {
                let (a, b) = (knot[r + p] - knot[r], knot[r + p + 1] - knot[r + 1]);
                let left = if a > 0.0 { d[r] / a } else { 0.0 };
                let right = if b > 0.0 { d[r + 1] / b } else { 0.0 };
                d[r] = p as f64 * (left - right);
            }
        }
        out[k] = core::array::from_fn(|r| d[r] * scale);
    }
    (s, out)
}

fn tent(x: f64, k: usize) -> f64 {
    let (s, g) = (x.abs(), if x < 0.0 { -1.0 } else { 1.0 });
    if s >= 1.0 {
        return 0.0;
    }
    let r = 1.0 - s;
    match k { 0 => r * r * r, 1 => -3.0 * r * r * g, 2 => 6.0 * r, _ => -6.0 * g }
}

impl Net {
    fn new(nu: usize, nv: usize, size: [f64; 2], creases: &[(f64, f64, f64, f64)]) -> Net {
        let mut all = nu * nv;
        let folds = creases.iter().map(|&(v, wide, from, to)| {
            let n = ((((to - from) * nu as f64) * 1.1).ceil() as usize + 5).clamp(9, 26);
            let c = Crease { v, wide, from, to, n, base: all };
            all += n;
            c
        }).collect();
        Net { nu, nv, size, folds, all }
    }

    fn rows<const N: usize>(&self, u: f64, v: f64, want: [(usize, usize); N], mut put: impl FnMut(usize, usize, f64)) {
        let ((i, a), (j, b)) = (ders(self.nu, u), ders(self.nv, v));
        for (n, (du, dv)) in want.into_iter().enumerate() {
            for p in 0..4 {
                for q in 0..4 {
                    put(n, (i + p) * self.nv + j + q, a[du][p] * b[dv][q]);
                }
            }
        }
        for c in &self.folds {
            let (x, w) = ((v - c.v) / c.wide, c.to - c.from);
            if x.abs() >= 1.0 || u < c.from || u > c.to {
                continue;
            }
            let (s, e) = ders(c.n, (u - c.from) / w);
            for (n, (du, dv)) in want.into_iter().enumerate() {
                let k = tent(x, dv) / c.wide.powi(dv as i32) / w.powi(du as i32);
                for p in 0..4 {
                    let i = s + p;
                    if c.from > 0.0 && i < 3 || c.to < 1.0 && i + 3 >= c.n {
                        continue;
                    }
                    put(n, c.base + i, e[du][p] * k);
                }
            }
        }
    }

    fn row<const N: usize>(&self, u: f64, v: f64, want: [(usize, usize); N]) -> Row<N> {
        let (mut out, mut at) = (Row::with_capacity(20), [0; N]);
        self.rows(u, v, want, |n, i, w| {
            if n == 0 {
                out.push((i, [0.0; N]));
            }
            out[at[n]].1[n] = w;
            at[n] += 1;
        });
        out
    }

    fn at<const N: usize>(&self, x: &[P3], u: f64, v: f64, want: [(usize, usize); N]) -> [P3; N] {
        let mut out = [[0f64; 3]; N];
        self.rows(u, v, want, |n, i, w| (0..3).for_each(|k| out[n][k] += x[i][k] * w));
        out
    }

    fn spot(&self, x: &[P3], u: f64, v: f64) -> P3 {
        self.at(x, u, v, [(0, 0)])[0]
    }

    fn energy(&self) -> Skyline {
        let mut m = Skyline::new(self.all);
        let gauss = [(-0.7745966692414834, 5.0 / 9.0), (0.0, 8.0 / 9.0), (0.7745966692414834, 5.0 / 9.0)];
        let stops = |n: usize, more: Vec<f64>| {
            let mut l: Vec<f64> = (0..=n - 3).map(|i| i as f64 / (n - 3) as f64).chain(more).filter(|x| (0.0..=1.0).contains(x)).collect();
            l.sort_by(f64::total_cmp);
            l.dedup_by(|a, b| *a - *b < 1e-9);
            l.windows(2).flat_map(|w| { let (c, h) = ((w[0] + w[1]) * 0.5, (w[1] - w[0]) * 0.5); gauss.map(|(x, g)| (c + h * x, h * g)) }).collect::<Vec<_>>()
        };
        let us = stops(self.nu, self.folds.iter().flat_map(|c| [c.from, c.to]).collect());
        let vs = stops(self.nv, self.folds.iter().flat_map(|c| [c.v - c.wide, c.v, c.v + c.wide]).collect());
        let [lu, lv] = self.size;
        const BEND: [(usize, usize); 7] = [(3, 0), (2, 1), (1, 2), (0, 3), (2, 0), (1, 1), (0, 2)];
        let cost: [f64; 7] = core::array::from_fn(|n| [1.0, 3.0, 3.0, 1.0, 0.02, 0.04, 0.02][n] * lu * lv / (lu.powi(BEND[n].0 as i32) * lv.powi(BEND[n].1 as i32)).powi(2));
        for (u, wu) in &us {
            for (v, wv) in &vs {
                m.add(&self.row(*u, *v, BEND), cost.map(|k| wu * wv * k));
            }
        }
        m
    }
}

#[derive(Clone)]
pub struct Skyline {
    from: Vec<usize>,
    rows: Vec<Vec<f64>>,
}

impl Skyline {
    pub fn new(n: usize) -> Skyline {
        Skyline { from: (0..n).collect(), rows: vec![vec![0.0]; n] }
    }
    pub fn add<const N: usize>(&mut self, r: &Row<N>, w: [f64; N]) {
        let low = r.iter().map(|x| x.0).min().unwrap_or(0);
        for (i, a) in r {
            let (row, from) = (&mut self.rows[*i], &mut self.from[*i]);
            if low < *from {
                row.splice(0..0, std::iter::repeat_n(0.0, *from - low));
                *from = low;
            }
            for (j, b) in r.iter().filter(|x| x.0 <= *i) {
                row[j - *from] = (0..N).fold(row[j - *from], |s, n| s + a[n] * b[n] * w[n]);
            }
        }
    }
    pub fn solve(mut self, b: &mut [P3]) {
        let (n, from) = (self.rows.len(), &self.from);
        for j in 0..n {
            let (done, rest) = self.rows.split_at_mut(j + 1);
            let (q, fj) = (&mut done[j], from[j]);
            let k = j - fj;
            q[k] = (q[k] - along(&q[..k], &q[..k])).max(1e-300).sqrt();
            for (row, fi) in rest.iter_mut().zip(&from[j + 1..]).filter(|x| *x.1 <= j) {
                let lo = fj.max(*fi);
                row[j - fi] = (row[j - fi] - along(&row[lo - fi..j - fi], &q[lo - fj..k])) / q[k];
            }
        }
        for (i, (row, fi)) in self.rows.iter().zip(from).enumerate() {
            for k in 0..3 {
                let s: f64 = (*fi..i).map(|j| row[j - fi] * b[j][k]).sum();
                b[i][k] = (b[i][k] - s) / row[i - fi];
            }
        }
        for i in (0..n).rev() {
            let (row, fi) = (&self.rows[i], from[i]);
            let x = b[i].map(|v| v / row[i - fi]);
            b[i] = x;
            for j in fi..i {
                (0..3).for_each(|k| b[j][k] -= row[j - fi] * x[k]);
            }
        }
    }
}

fn along(a: &[f64], b: &[f64]) -> f64 {
    let ((x, p), (y, q)) = (a.as_chunks::<8>(), b.as_chunks::<8>());
    let rest: f64 = p.iter().zip(q).map(|(x, y)| x * y).sum();
    let lanes = x.iter().zip(y).fold([0f64; 8], |l, (x, y)| std::array::from_fn(|k| l[k] + x[k] * y[k]));
    lanes.iter().sum::<f64>() + rest
}

fn run(p: &[V3]) -> Vec<f64> {
    let mut far = vec![0f64];
    p.windows(2).for_each(|w| far.push(far[far.len() - 1] + dist(w[0], w[1]) as f64));
    let all = far[far.len() - 1].max(1e-9);
    far.iter().map(|x| x / all).collect()
}

fn sample(p: &[V3], f: &[f64], t: f64) -> V3 {
    let i = f.partition_point(|x| *x <= t).clamp(1, p.len() - 1) - 1;
    lerp(p[i], p[i + 1], ((t - f[i]) / (f[i + 1] - f[i]).max(1e-12)).clamp(0.0, 1.0) as f32)
}

fn wide(p: V3) -> P3 {
    p.map(f64::from)
}

fn foot(net: &Net, x: &[P3], d: &mut Dot, most: f64) {
    for _ in 0..3 {
        let [s, a, b] = net.at(x, d.u, d.v, [(0, 0), (1, 0), (0, 1)]);
        let r: P3 = core::array::from_fn(|k| d.p[k] - s[k]);
        let dt = |a: &P3, b: &P3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let (aa, ab, bb, ra, rb) = (dt(&a, &a), dt(&a, &b), dt(&b, &b), dt(&r, &a), dt(&r, &b));
        let det = (aa * bb - ab * ab).max(1e-18);
        let (du, dv) = match d.slide { [true, true] => ((ra * bb - rb * ab) / det, (rb * aa - ra * ab) / det), [true, false] => (ra / aa.max(1e-12), 0.0), [false, true] => (0.0, rb / bb.max(1e-12)), _ => return };
        d.u = (d.u + du.clamp(-0.05, 0.05)).clamp(d.home[0] - d.room[0], d.home[0] + d.room[0]).clamp(0.0, 1.0);
        d.v = (d.v + dv.clamp(-most, most)).clamp(d.home[1] - d.room[1], d.home[1] + d.room[1]).clamp(0.0, 1.0);
    }
}

pub fn fair(lines: &[Line], guides: &[Line]) -> Result<(Sheet, Off), String> {
    let runs: Vec<Vec<f64>> = lines.iter().map(|l| run(&l.p)).collect();
    let same = lines.iter().all(|l| l.p.len() == lines[0].p.len());
    let gaps: Vec<f64> = lines.windows(2).zip(runs.windows(2)).map(|(l, r)| (0..=24).map(|i| { let t = i as f64 / 24.0; dist(sample(&l[0].p, &r[0], t), sample(&l[1].p, &r[1], t)) as f64 }).sum::<f64>() / 25.0).collect();
    if let Some(i) = gaps.iter().position(|g| *g < 1e-6) {
        return Err(format!("Lines {} and {} coincide", i + 1, i + 2));
    }
    let lv: f64 = gaps.iter().sum();
    let vs: Vec<f64> = gaps.iter().scan(0.0, |s, g| { *s += g; Some(*s / lv) }).collect::<Vec<_>>().into_iter().fold(vec![0.0], |mut l, x| { l.push(x); l });
    let lu = lines.iter().map(|l| l.p.windows(2).map(|w| dist(w[0], w[1]) as f64).sum::<f64>()).sum::<f64>() / lines.len() as f64;
    let last = lines.len() - 1;
    let cols: Option<Vec<f64>> = same.then(|| (0..lines[0].p.len()).map(|i| runs.iter().map(|r| r[i]).sum::<f64>() / runs.len() as f64).collect());
    let mut dots = Vec::new();
    for (k, l) in lines.iter().enumerate() {
        let u = cols.as_ref().unwrap_or(&runs[k]);
        let n = l.p.len();
        let gap = |l: &[f64], i: usize| (if i > 0 { l[i] - l[i - 1] } else { 1.0 }).min(if i + 1 < l.len() { l[i + 1] - l[i] } else { 1.0 }) * 0.45;
        dots.extend(l.p.iter().enumerate().map(|(i, p)| { let v = vs[k].min(1.0); Dot { p: wide(*p), u: u[i], v, slide: [i > 0 && i + 1 < n, k > 0 && k < last && l.fold.is_none()], tol: (l.fit as f64).max(1e-6), home: [u[i], v], room: [gap(u, i), gap(&vs, k)] } }));
    }
    let near = |k: usize| (if k > 0 { vs[k] - vs[k - 1] } else { 1.0 }).min(if k < last { vs[k + 1] - vs[k] } else { 1.0 });
    let creases: Vec<(f64, f64, f64, f64)> = lines.iter().enumerate().filter_map(|(k, l)| l.fold.as_ref().map(|f| (vs[k], near(k) * 1.6, (f.from as f64).clamp(0.0, 0.95), (f.to as f64).clamp(0.05, 1.0)))).collect();
    let most = lines.iter().map(|l| l.p.len()).max().unwrap_or(2);
    let mut size = (((most as f64) * 0.8) as usize + 3, last + 4);
    size = (size.0.clamp(8, 30), size.1.clamp(6, 26));
    let mut best: Option<(f64, Net, Vec<P3>)> = None;
    for _ in 0..3 {
        let net = Net::new(size.0, size.1, [lu, lv], &creases);
        let (ratio, x, ends) = settle(&net, &dots, guides, vs.windows(2).map(|w| w[1] - w[0]).fold(1.0, f64::min) * 0.25);
        if best.as_ref().is_none_or(|b| ratio < b.0) {
            best = Some((ratio, net, x));
            dots.iter_mut().zip(ends).for_each(|(d, e)| (d.u, d.v) = e);
        }
        if ratio <= 1.0 {
            break;
        }
        size = ((size.0 * 3 / 2).min(44), (size.1 * 3 / 2).min(34));
    }
    let (_, net, x) = best.filter(|b| b.0.is_finite() && !b.2.is_empty()).ok_or_else(|| format!("Cannot compute the surface: {}", gaps.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).map_or(String::new(), |(i, g)| format!("Lines {} and {} are {:.0} mm apart. Add lines between them or loosen fit", i + 1, i + 2, g * 1000.0))))?;
    let off = told(&net, &x, &dots);
    Ok((sheet(&net, &x, lines), off))
}

fn told(net: &Net, x: &[P3], dots: &[Dot]) -> Off {
    let mut o = Off { most: 0.0, over: 0.0, at: [0.0; 3], mean: 0.0 };
    for d in dots {
        let s = net.spot(x, d.u, d.v);
        let e = (0..3).map(|k| (s[k] - d.p[k]).powi(2)).sum::<f64>().sqrt();
        o.mean += (e / dots.len() as f64) as f32;
        if (e / d.tol) as f32 > o.over {
            (o.over, o.most, o.at) = ((e / d.tol) as f32, e as f32, d.p.map(|v| v as f32));
        }
    }
    o
}

fn settle(net: &Net, start: &[Dot], guides: &[Line], step: f64) -> (f64, Vec<P3>, Vec<(f64, f64)>) {
    let mut dots: Vec<Dot> = start.to_vec();
    let (lo, hi) = start.iter().fold(([f64::MAX; 3], [f64::MIN; 3]), |(l, h), d| (core::array::from_fn(|k| l[k].min(d.p[k])), core::array::from_fn(|k| h[k].max(d.p[k]))));
    let wide_of = (0..3).map(|k| hi[k] - lo[k]).fold(0.0, f64::max);
    let sane = |b: &[P3]| b[..net.nu * net.nv].iter().all(|p| (0..3).all(|k| p[k] > lo[k] - wide_of && p[k] < hi[k] + wide_of));
    let own = dots.len();
    let stiff = net.energy();
    let mean = |m: &Skyline| m.rows.iter().map(|r| r[r.len() - 1]).sum::<f64>() / net.all as f64;
    let mut w = vec![0f64; own];
    let mut data = Skyline::new(net.all);
    dots.iter().for_each(|d| data.add(&net.row(d.u, d.v, [(0, 0)]), [1.0]));
    let first = mean(&stiff) / mean(&data).max(1e-12);
    w.fill(first);
    let mut idle = 0;
    let mut best: Option<(bool, f64, f64, Vec<P3>, Vec<(f64, f64)>)> = None;
    for turn in 0..60 {
        let mut a = stiff.clone();
        let mut b = vec![[0f64; 3]; net.all];
        for i in 0..net.all {
            a.add(&vec![(i, [1.0])], [1e-9]);
        }
        for (d, w) in dots.iter().zip(&w) {
            let r = net.row(d.u, d.v, [(0, 0)]);
            r.iter().for_each(|(i, k)| (0..3).for_each(|c| b[*i][c] += k[0] * d.p[c] * w));
            a.add(&r, [*w]);
        }
        a.solve(&mut b);
        if !sane(&b) {
            if best.is_some() || turn > 12 {
                break;
            }
            w.iter_mut().for_each(|w| *w = (*w).max(first) * 3.0);
            continue;
        }
        if turn == 6 && !guides.is_empty() {
            let grid: Vec<(f64, f64, P3)> = (0..=60).flat_map(|i| (0..=40).map(move |j| (i as f64 / 60.0, j as f64 / 40.0))).map(|(u, v)| (u, v, net.spot(&b, u, v))).collect();
            for g in guides {
                for p in &g.p {
                    let p = wide(*p);
                    let far = |q: &P3| (0..3).map(|k| (q[k] - p[k]).powi(2)).sum::<f64>();
                    if let Some(q) = grid.iter().min_by(|a, b| far(&a.2).total_cmp(&far(&b.2))) {
                        dots.push(Dot { p, u: q.0, v: q.1, slide: [true; 2], tol: g.fit as f64, home: [q.0, q.1], room: [0.06, 0.06] });
                        w.push(w.iter().sum::<f64>() / w.len() as f64);
                    }
                }
            }
        }
        if turn > 2 && turn % 2 == 1 {
            dots.iter_mut().for_each(|d| foot(net, &b, d, step));
        }
        let e: Vec<f64> = dots.iter().map(|d| { let s = net.spot(&b, d.u, d.v); (0..3).map(|k| (s[k] - d.p[k]).powi(2)).sum::<f64>().sqrt() / d.tol }).collect();
        let most = e.iter().copied().fold(0.0, f64::max);
        let load = w.iter().sum::<f64>();
        let ok = most <= 1.0;
        let better = turn > 8 && best.as_ref().is_none_or(|q| if ok != q.0 { ok } else if ok { load < q.2 * 0.99 } else { most < q.1 * 0.97 });
        idle = if better || turn <= 8 { 0 } else { idle + 1 };
        if idle > 14 {
            break;
        }
        if better {
            best = Some((ok, most, load, b.clone(), dots[..own].iter().map(|d| (d.u, d.v)).collect()));
        }
        let cap = w.iter().copied().fold(0.0, f64::max) * 1e-7;
        w.iter_mut().zip(&e).for_each(|(w, e)| *w = (*w * (e / 0.88).clamp(0.3, 4.0)).max(cap).min(first * 1e9));
    }
    match best {
        Some((_, most, _, x, ends)) => (most, x, ends),
        None => (f64::INFINITY, Vec::new(), start.iter().map(|d| (d.u, d.v)).collect()),
    }
}

fn sheet(net: &Net, x: &[P3], lines: &[Line]) -> Sheet {
    let small = |p: &P3| p.map(|v| v as f32);
    let kinks = net.folds.iter().zip(lines.iter().filter_map(|l| l.fold.as_ref())).map(|(c, f)| {
        let coef: Vec<V3> = (0..c.n).map(|i| if c.from > 0.0 && i < 3 || c.to < 1.0 && i + 3 >= c.n { [0.0; 3] } else { small(&x[c.base + i]) }).collect();
        let soft = (0..=32).map(|i| {
            let (t, h) = (i as f64 / 32.0, 1e-3);
            let u = c.from + (c.to - c.from) * t;
            let [l, r] = [(c.v - h * c.wide).max(0.0), (c.v + h * c.wide).min(1.0)].map(|v| net.at(x, u, v, [(0, 1)])[0]);
            let size = |p: &P3| (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt().max(1e-9);
            let cos = (0..3).map(|k| l[k] * r[k]).sum::<f64>() / (size(&l) * size(&r));
            let half = (cos.clamp(-1.0, 1.0).acos() * 0.5).tan();
            let round = crate::cmd_curvy::along_list(&f.round, t as f32) as f64;
            (round * half / (c.wide * (size(&l) + size(&r)) * 0.5)).clamp(1e-3, 0.35) as f32
        }).collect();
        Kink { v: c.v as f32, wide: c.wide as f32, from: c.from as f32, to: c.to as f32, coef, soft }
    }).collect();
    Sheet { net: (0..net.nv).map(|j| (0..net.nu).map(|i| small(&x[i * net.nv + j])).collect()).collect(), load: vec![vec![1.0; net.nu]; net.nv], shut: [false; 2], kinks }
}
