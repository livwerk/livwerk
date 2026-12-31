use crate::ray::Bvh;
use crate::sm::Sm;
use crate::tnoise::{h01, sm};
use engine_core_mesh::noise;
use engine_core_mesh::v::*;

#[derive(Clone, Copy, PartialEq)]
pub enum Style {
    Cloth,
    Pleat,
    Hair,
}

pub struct Opts {
    pub count: f32,
    pub depth: f32,
    pub irregular: f32,
    pub skew: f32,
    pub branch: f32,
    pub start: f32,
    pub end: f32,
    pub edge: f32,
    pub closed: bool,
    pub style: Style,
    pub detail: f32,
    pub steep: f32,
    pub seed: u32,
    pub limit: usize,
    pub melt: u32,
}

const M: usize = 33;
const SPAN: usize = 8;

struct Guide {
    p: Vec<V3>,
    n: Vec<V3>,
    far: Vec<(V3, f32)>,
}

fn even(p: &[V3], n: usize) -> Vec<V3> {
    let mut s = vec![0f32];
    p.windows(2).for_each(|w| s.push(s[s.len() - 1] + dist(w[0], w[1])));
    let all = s[s.len() - 1].max(1e-9);
    let mut j = 0;
    (0..n).map(|i| {
        let t = all * i as f32 / (n - 1) as f32;
        while j + 2 < p.len() && s[j + 1] < t {
            j += 1;
        }
        lerp(p[j], p[j + 1], ((t - s[j]) / (s[j + 1] - s[j]).max(1e-9)).clamp(0.0, 1.0))
    }).collect()
}

pub struct Field {
    g: Vec<Guide>,
    closed: bool,
    pub gap: f32,
}

pub struct At {
    u: f32,
    t: f32,
    gap: f32,
    side: V3,
    fade: f32,
}

impl Field {
    pub fn new(raw: &[Vec<V3>], closed: bool, sag: f32, bvh: &Bvh, soup: &[[V3; 3]], diag: f32) -> Field {
        let mut g: Vec<Vec<V3>> = raw.iter().map(|p| {
            let c = if p.len() > 2 { crate::cmd_form::curve(p, false, 10) } else { p.clone() };
            even(&c, M).into_iter().enumerate().map(|(i, q)| { let t = i as f32 / (M - 1) as f32; [q[0], q[1] - sag * 4.0 * t * (1.0 - t), q[2]] }).collect()
        }).collect();
        let k = g.len();
        let sub_n = if k >= 12 { 1 } else { 4 };
        if k > 1 && sub_n > 1 {
            let mut dense = Vec::new();
            let segs = if closed { k } else { k - 1 };
            let at = |i: i64| if closed { i.rem_euclid(k as i64) as usize } else { i.clamp(0, k as i64 - 1) as usize };
            for s in 0..segs {
                for q in 0..sub_n {
                    let t = q as f32 / sub_n as f32;
                    let (a, b, c, d) = (&g[at(s as i64 - 1)], &g[at(s as i64)], &g[at(s as i64 + 1)], &g[at(s as i64 + 2)]);
                    let (t2, t3) = (t * t, t * t * t);
                    let w = [-0.5 * t3 + t2 - 0.5 * t, 1.5 * t3 - 2.5 * t2 + 1.0, -1.5 * t3 + 2.0 * t2 + 0.5 * t, 0.5 * t3 - 0.5 * t2];
                    dense.push((0..M).map(|i| add(add(mul(a[i], w[0]), mul(b[i], w[1])), add(mul(c[i], w[2]), mul(d[i], w[3])))).collect::<Vec<V3>>());
                }
            }
            if !closed {
                dense.push(g[k - 1].clone());
            }
            g = dense;
        }
        let g: Vec<Guide> = g.into_iter().map(|p| {
            let (mut q, mut n) = (Vec::new(), Vec::new());
            for x in p {
                let (y, m) = bvh.nearest(x, diag * 2.0).map_or((x, Y), |(t, y, _)| { let f = soup[t as usize]; (y, norm_or(cross(sub(f[1], f[0]), sub(f[2], f[0])), Y)) });
                q.push(y);
                n.push(m);
            }
            let far = (0..(M - 1).div_ceil(SPAN)).map(|k| {
                let l = &q[k * SPAN..=((k + 1) * SPAN).min(M - 1)];
                let c = mul(l.iter().fold([0.0; 3], |s, x| add(s, *x)), 1.0 / l.len() as f32);
                (c, l.iter().map(|x| dist(*x, c)).fold(0f32, f32::max))
            }).collect();
            Guide { p: q, n, far }
        }).collect();
        let (mut s, mut c) = (0.0, 0.0f32);
        for w in g.windows(2) {
            for i in 0..M {
                s += dist(w[0].p[i], w[1].p[i]);
                c += 1.0;
            }
        }
        Field { closed, gap: if c > 0.0 { s / c } else { 1.0 }, g }
    }

    pub fn units(&self) -> f32 {
        if self.closed { self.g.len() as f32 } else { (self.g.len() - 1) as f32 }
    }

    fn near(&self, k: usize, q: V3, lim: f32) -> Option<(f32, f32, V3, V3)> {
        let g = &self.g[k];
        let mut best: Option<(f32, f32, V3, V3)> = None;
        let mut b = lim;
        for (j, (c, s)) in g.far.iter().enumerate() {
            if dist(q, *c) - s >= b {
                continue;
            }
            for i in j * SPAN..((j + 1) * SPAN).min(M - 1) {
                let e = sub(g.p[i + 1], g.p[i]);
                let t = (dot(sub(q, g.p[i]), e) / dot(e, e).max(1e-20)).clamp(0.0, 1.0);
                let c = madd(g.p[i], e, t);
                let d = dist(q, c);
                if d < b {
                    b = d;
                    best = Some((d, (i as f32 + t) / (M - 1) as f32, c, g.n[i]));
                }
            }
        }
        best
    }

    pub fn at(&self, q: V3, n: V3, edge: f32) -> Option<At> {
        let k = self.g.len();
        let mut b: Option<(usize, (f32, f32, V3, V3))> = None;
        for i in 0..k {
            if let Some(h) = self.near(i, q, b.map_or(self.gap * 3.0 + edge, |x| x.1.0)) {
                b = Some((i, h));
            }
        }
        let (j, h) = b?;
        if dot(h.3, n) < -0.15 {
            return None;
        }
        let side = |i: i64| -> Option<usize> { if self.closed { Some(i.rem_euclid(k as i64) as usize) } else if i >= 0 && (i as usize) < k { Some(i as usize) } else { None } };
        let nb = |i: i64| side(i).and_then(|i| self.near(i, q, f32::INFINITY));
        let lam = |a: V3, b: V3| { let e = sub(b, a); (dot(sub(q, a), e) / dot(e, e).max(1e-20), len(e), norm_or(e, X)) };
        let (r, l) = (nb(j as i64 + 1), nb(j as i64 - 1));
        let (mut u, mut t, mut gap, mut dir, mut out) = (j as f32, h.1, self.gap, X, 0.0f32);
        let (rl, ll) = (r.map(|x| lam(h.2, x.2)), l.map(|x| lam(h.2, x.2)));
        match (rl, ll) {
            (Some(a), b) if a.0 >= 0.0 && b.is_none_or(|b| a.0 >= b.0 || b.0 < 0.0) => { let k = a.0.min(1.0); (u, t, gap, dir) = (u + k, h.1 + (r.map_or(h.1, |x| x.1) - h.1) * k, a.1, a.2) }
            (a, Some(b)) if b.0 >= 0.0 => { let k = b.0.min(1.0); (u, t, gap, dir) = (u - k, h.1 + (l.map_or(h.1, |x| x.1) - h.1) * k, b.1, mul(b.2, -1.0)); let _ = a; }
            (Some(a), None) => { (u, gap, dir) = (u + a.0, a.1, a.2); out = -a.0 * a.1; }
            (None, Some(b)) => { (u, gap, dir) = (u - b.0, b.1, mul(b.2, -1.0)); out = -b.0 * b.1; }
            (Some(a), Some(_)) => (gap, dir) = (a.1, a.2),
            _ => {}
        }
        let g = &self.g[j];
        let mut over = 0.0f32;
        if h.1 <= 0.0 { over = dot(sub(g.p[0], q), norm(sub(g.p[1], g.p[0]))) }
        if h.1 >= 1.0 { over = dot(sub(q, g.p[M - 1]), norm(sub(g.p[M - 1], g.p[M - 2]))) }
        let fade = (1.0 - sm(0.0, edge, out.max(0.0))) * (1.0 - sm(edge * 0.2, edge * 1.6, over.max(0.0)));
        (fade > 0.0).then_some(At { u, t, gap, side: dir, fade })
    }
}

fn ridge(d: f32, skew: f32, steep: f32, soft: f32) -> f32 {
    let w = if d < 0.0 { 0.42 * (1.0 - 0.45 * skew) } else { 0.42 * (1.0 + 0.55 * skew) };
    let x = d.abs() / w;
    let x = (x * x + soft * soft).sqrt() - soft;
    if x > 3.0 { 0.0 } else { (-x.powf(steep) * 1.35).exp() }
}

pub fn height(f: &Field, a: &At, o: &Opts) -> (f32, f32, f32) {
    let n = if f.closed { o.count.round().max(3.0) } else { o.count.max(1.0) };
    let w = a.gap * f.units() / n;
    let depth = o.depth.min(w * 0.62);
    let base = a.u / f.units() * n;
    let c = |k: f32| -> V3 {
        if f.closed {
            let a = base / n * std::f32::consts::TAU;
            [a.cos() * n * k / std::f32::consts::TAU, a.sin() * n * k / std::f32::consts::TAU, 0.0]
        } else {
            [base * k, 0.37, 0.0]
        }
    };
    let flow = |k: f32, l: f32, s: u32| { let q = c(k); noise::fbm([q[0], q[1], a.t * l + s as f32 * 1.7], 2, 2.0, 0.45, o.seed + s) };
    let warp = flow(0.55, 1.5, 3) * 1.5 + flow(1.4, 2.6, 4) * 0.45;
    let x = base + warp * o.irregular * if o.style == Style::Hair { 0.8 } else { 1.0 };
    let env = (o.start + (1.0 - o.start) * sm(0.0, 0.4, a.t)) * (1.0 - o.end * sm(0.7, 1.0, a.t));
    let wrap = |k: i32| if f.closed { k.rem_euclid(n as i32) } else { k };
    if o.style == Style::Hair {
        let one = |m: f32, s: i32| { let y = x * m; let k = y.floor(); let d = y - k - 0.5; (1.0 - (d.abs() * 2.0).powf(1.7)) * (0.55 + 0.45 * h01(wrap(k as i32), s, 1, o.seed)) };
        let h = 0.62 * one(1.0, 1) + 0.38 * one(3.0, 2);
        return ((h - 0.45) * depth * env, 0.0, w);
    }
    let k0 = x.floor() as i32;
    let mut sum = 0f32;
    let soft = (1.9 * (w / 12.0).max(o.detail) / w.max(1e-9)).clamp(0.10, 0.55);
    let v = o.irregular;
    for k in k0 - 2..=k0 + 2 {
        let kk = wrap(k);
        let r = |s: i32| h01(kk, s, 5, o.seed);
        let amp = 1.0 - v * 0.55 * r(1);
        let born = v * 0.45 * r(2) * r(2);
        let dies = 1.0 - v * 0.5 * r(3) * r(3);
        let life = if o.style == Style::Pleat { 1.0 } else { (born <= 0.02) as u8 as f32 * sm(-0.1, 0.02, a.t - born) + (born > 0.02) as u8 as f32 * sm(born, born + 0.22, a.t) } * (1.0 - sm(dies, dies + 0.2, a.t) * (dies < 0.97) as u8 as f32);
        let mut c = k as f32 + 0.5 + (r(4) - 0.5) * 0.35 * v;
        if r(5) < o.branch * 0.45 {
            c += sm(0.35 + 0.4 * r(6), 1.0, a.t) * if r(7) < 0.5 { 0.85 } else { -0.85 };
        }
        sum += (amp * life * ridge(x - c, o.skew, o.steep, soft)).powi(4);
        if r(8) < o.branch {
            let b = 0.15 + 0.55 * r(9);
            let c2 = c + 0.52 * sm(b, 1.0, a.t) * if r(10) < 0.5 { 1.0 } else { -1.0 };
            sum += (0.72 * amp * life * sm(b, b + 0.18, a.t) * ridge(x - c2, o.skew, o.steep * 1.05, soft)).powi(4);
        }
    }
    let r = sum.sqrt().sqrt();
    let swell = 1.0 + 0.55 * v * flow(0.8, 2.2, 9);
    ((r - 0.36) * depth * env * swell, r * r * depth * env * 0.45 * o.skew * swell, w)
}

fn level(m: &mut Sm, tris: &[u32], ws: &crate::vox::FastMap<u32, f32>, high: &[f32], sigma: f32, times: u32) {
    for _ in 0..times {
        let mut sum = vec![([0f32; 3], 0f32); m.pos.len()];
        for &t in tris {
            let tri = m.tris[t as usize];
            for k in 0..3 {
                let (a, b) = (tri[k] as usize, tri[(k + 1) % 3] as usize);
                let d = (high[a] - high[b]) / sigma.max(1e-9);
                let w = (-d * d).exp();
                sum[a] = (madd(sum[a].0, m.pos[b], w), sum[a].1 + w);
            }
        }
        for (v, k) in ws {
            let (s, w) = sum[*v as usize];
            if w > 0.05 {
                let e = sub(mul(s, 1.0 / w), m.pos[*v as usize]);
                m.pos[*v as usize] = madd(m.pos[*v as usize], e, k * (w / 2.0).min(1.0));
            }
        }
    }
}

pub fn apply(m: &mut Sm, f: &Field, o: &Opts) -> usize {
    let units = f.units() / if f.closed { o.count.round().max(3.0) } else { o.count.max(1.0) };
    for _ in 0..24 {
        let nrm = m.normals();
        let n = m.split(
            &|m, _, a, b| {
                let (pa, pb) = (m.pos[a as usize], m.pos[b as usize]);
                let l = dist(pa, pb);
                l > o.detail * 1.35 && f.at(lerp(pa, pb, 0.5), nrm[a as usize], o.edge).is_some_and(|x| l > (x.gap * units / if o.style == Style::Hair { 16.0 } else { 12.0 }).max(o.detail) * 1.35)
            },
            &|_, _| true,
            o.limit,
        );
        let all: Vec<u32> = (0..m.tris.len() as u32).collect();
        m.flips(&all, 35.0);
        if n == 0 {
            break;
        }
    }
    let nrm = {
        let mut n = m.normals();
        for _ in 0..3 {
            let mut s = n.clone();
            m.tris.iter().for_each(|t| (0..3).for_each(|k| s[t[k] as usize] = add(s[t[k] as usize], n[t[(k + 1) % 3] as usize])));
            n = s.into_iter().map(|x| norm_or(x, Y)).collect();
        }
        n
    };
    let this = &*m;
    let out: Vec<Option<(V3, f32)>> = crate::par::rows(this.pos.len().div_ceil(1024) as u32, &|r| {
        (r as usize * 1024..((r as usize + 1) * 1024).min(this.pos.len())).map(|v| {
            let (p, n) = (this.pos[v], nrm[v]);
            let k = 1.0 - this.mask[v];
            let a = f.at(p, n, o.edge)?;
            let (h, lean, _) = height(f, &a, o);
            let s = sub(a.side, mul(n, dot(a.side, n)));
            (k > 0.0).then(|| (madd(madd(p, n, h * a.fade * k), norm_or(s, [0.0; 3]), lean * a.fade * k), h * a.fade * k))
        }).collect::<Vec<_>>()
    }).into_iter().flatten().collect();
    let mut ws: crate::vox::FastMap<u32, f32> = Default::default();
    let mut high = vec![0f32; m.pos.len()];
    for (v, p) in out.into_iter().enumerate() {
        if let Some((p, h)) = p {
            (m.pos[v], high[v]) = (p, h);
            ws.insert(v as u32, 0.5 * (1.0 - m.mask[v]));
        }
    }
    let tris: Vec<u32> = (0..m.tris.len() as u32).filter(|t| m.tris[*t as usize].iter().any(|v| ws.contains_key(v))).collect();
    m.flips(&tris, 40.0);
    level(m, &tris, &ws, &high, o.depth * 0.09, 8);
    m.flips(&tris, 40.0);
    crate::stroke::smooth(m, &tris, &ws, 3, true);
    crate::stroke::smooth(m, &tris, &ws, o.melt, false);
    ws.len()
}
