use super::tone::{lab, rgb, smooth, unit, wave};
use std::collections::{BTreeMap, HashMap};
use engine_core_base::fm;
use engine_core_mesh::v::*;

pub struct Canvas {
    pub w: usize,
    pub h: usize,
    pub rgb: Vec<V3>,
}

pub struct Guide<'a> {
    pub color: &'a [V3],
    pub id: &'a [u32],
    pub way: &'a [[f32; 2]],
    pub tooth: &'a [f32],
    pub place: &'a [V3],
    pub grain: &'a BTreeMap<u32, f32>,
}

pub struct Layer {
    pub r: f32,
    pub long: f32,
    pub least: f32,
    pub body: f32,
    pub jitter: f32,
    pub seed: u32,
}

impl Guide<'_> {
    fn anchors(&self, w: usize, l: &Layer) -> Vec<(f32, usize, u32)> {
        let h = self.id.len() / w.max(1);
        const BANDS: u32 = 16;
        let parts = crate::par::rows(BANDS, &|b| {
            let mut own: HashMap<(u32, [i32; 3]), (f32, usize)> = HashMap::new();
            for i in (b as usize * h / BANDS as usize) * w..((b as usize + 1) * h / BANDS as usize) * w {
                let id = self.id[i];
                let Some(px) = self.grain.get(&(id & 0xff_ffff)).filter(|_| id != 0) else { continue };
                let p = mul(self.place[i], 1.0 / (px * l.r * 1.25));
                let c = p.map(|x| x.floor() as i32);
                let goal = [0, 1, 2].map(|k| c[k] as f32 + 0.15 + 0.7 * unit(c[k] * 7 + c[(k + 1) % 3] * 131, c[(k + 2) % 3] * 17 + id as i32, l.seed + k as u32));
                let d = sub(p, goal);
                let far = dot(d, d);
                if far < 0.7 && own.get(&(id, c)).is_none_or(|x| far < x.0) {
                    own.insert((id, c), (far, i));
                }
            }
            own
        });
        let mut all: HashMap<(u32, [i32; 3]), (f32, usize)> = HashMap::new();
        for (k, x) in parts.into_iter().flatten() {
            if all.get(&k).is_none_or(|y| (x.0, x.1) < (y.0, y.1)) {
                all.insert(k, x);
            }
        }
        let mut out: Vec<(f32, usize, u32)> = all.into_iter().map(|((id, c), (_, i))| {
            let k = engine_core_mesh::noise::hash3(c[0], c[1], c[2], l.seed ^ id.wrapping_mul(0x9e37_79b9)) & 0xf_ffff;
            (unit(k as i32, 3, l.seed), i, k)
        }).collect();
        out.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.2.cmp(&b.2)).then(a.1.cmp(&b.1)));
        out
    }
}

pub fn blur(src: &[V3], id: &[u32], w: usize, h: usize, r: usize) -> Vec<V3> {
    let pass = |src: &[V3], dx: usize, dy: usize| crate::par::rows(h as u32, &|y| (0..w).map(|x| {
        let i = y as usize * w + x;
        let (mut s, mut n) = ([0f32; 3], 0f32);
        let step = (r / 6).max(1);
        for k in -(r as i64 / step as i64)..=(r as i64 / step as i64) {
            let (a, b) = (x as i64 + k * (dx * step) as i64, y as i64 + k * (dy * step) as i64);
            if a < 0 || b < 0 || a >= w as i64 || b >= h as i64 {
                continue;
            }
            let j = b as usize * w + a as usize;
            let g = if id[j] == id[i] { 1.0 } else { 0.0 } * (1.0 - (k.abs() * step as i64) as f32 / (r as f32 + 1.0));
            (s, n) = (madd(s, src[j], g), n + g);
        }
        if n > 0.0 { mul(s, 1.0 / n) } else { src[i] }
    }).collect::<Vec<V3>>()).concat();
    pass(&pass(src, 1, 0), 0, 1)
}

struct Mark {
    path: Vec<[f32; 2]>,
    color: V3,
    own: u32,
    k: u32,
    lo: [f32; 2],
    hi: [f32; 2],
}

struct Band<'a> {
    w: usize,
    h: usize,
    from: usize,
    rgb: &'a mut [V3],
}

impl Band<'_> {
    fn stroke(&mut self, g: &Guide, l: &Layer, m: &Mark) {
        let (r, own, k, path) = (l.r, m.own, m.k, &m.path);
        let upto = self.from + self.rgb.len() / self.w;
        let (x0, x1) = ((m.lo[0] - r).max(0.0) as usize, ((m.hi[0] + r + 1.0).max(0.0) as usize).min(self.w));
        let (y0, y1) = (((m.lo[1] - r).max(0.0) as usize).max(self.from), ((m.hi[1] + r + 1.0).max(0.0) as usize).min(upto));
        let all = (path.len() - 1).max(1) as f32;
        let base = m.color;
        let spill = (r * 0.3).min(self.h as f32 / 300.0) + 0.6;
        for y in y0..y1 {
            for x in x0..x1 {
                let p = [x as f32 + 0.5, y as f32 + 0.5];
                let (mut best, mut side, mut run) = (r * r, 0f32, -1f32);
                for (i, s) in path.windows(2).enumerate() {
                    let d = [s[1][0] - s[0][0], s[1][1] - s[0][1]];
                    let q = [p[0] - s[0][0], p[1] - s[0][1]];
                    let m = (d[0] * d[0] + d[1] * d[1]).max(1e-6);
                    let t = ((q[0] * d[0] + q[1] * d[1]) / m).clamp(0.0, 1.0);
                    let e = [q[0] - d[0] * t, q[1] - d[1] * t];
                    let far = e[0] * e[0] + e[1] * e[1];
                    if far < best {
                        (best, side, run) = (far, (d[0] * q[1] - d[1] * q[0]) / fm::sqrtf(m), (i as f32 + t) / all);
                    }
                }
                if run < 0.0 {
                    continue;
                }
                let i = y * self.w + x;
                if g.id[i] != own {
                    let (a, b) = (((p[0] - spill) as usize).min(self.w - 1), ((p[0] + spill) as usize).min(self.w - 1));
                    let (c, d) = (((p[1] - spill) as usize).min(self.h - 1), ((p[1] + spill) as usize).min(self.h - 1));
                    if ![y * self.w + a, y * self.w + b, c * self.w + x, d * self.w + x].iter().any(|j| g.id[*j] == own) {
                        continue;
                    }
                }
                let u = side / r;
                let hair = wave(u * 5.5 + k as f32 * 1.7, run * 1.6 + k as f32, l.seed + 7) * 0.6 + wave(u * 13.0 + k as f32, run * 3.0, l.seed + 8) * 0.4;
                let edge = 1.0 - smooth(0.72 + 0.22 * hair, 1.0, fm::sqrtf(best) / r);
                let ends = smooth(0.0, 0.1, run) * (1.0 - smooth(0.62 + 0.3 * hair, 1.0, run));
                let dry = smooth(-0.75, 0.15, g.tooth[i] * 1.2 + hair * 0.8 + 1.0 - 1.35 * smooth(0.3, 1.0, run));
                let a = (edge * ends * (0.35 + 0.65 * dry) * l.body).clamp(0.0, 1.0);
                if a > 0.004 {
                    let j = i - self.from * self.w;
                    self.rgb[j] = lerp(self.rgb[j], rgb([base[0] * (1.0 + 0.055 * hair), base[1], base[2]]), a);
                }
            }
        }
    }
}

impl Canvas {
    fn mark(&self, g: &Guide, l: &Layer, soft: &[V3], (at, k): (usize, u32)) -> Option<Mark> {
        let own = g.id[at];
        let first = lab(soft[at]);
        let (mut p, mut last) = ([(at % self.w) as f32 + 0.5, (at / self.w) as f32 + 0.5], [0f32; 2]);
        let flip = if unit(k as i32, 5, l.seed) < 0.5 { -1.0 } else { 1.0 };
        let mut path = vec![p];
        let many = (l.long * (0.6 + 0.8 * unit(k as i32, 6, l.seed))) as usize;
        let lean = 0.3 * (unit(k as i32, 9, l.seed) - 0.5);
        for n in 0..many.max(2) {
            let i = (p[1] as usize).min(self.h - 1) * self.w + (p[0] as usize).min(self.w - 1);
            let mut d = g.way[i];
            d = [d[0] - d[1] * lean, d[1] + d[0] * lean];
            let m = fm::sqrtf(d[0] * d[0] + d[1] * d[1]).max(1e-5);
            d = [d[0] / m * flip, d[1] / m * flip];
            if n > 0 && d[0] * last[0] + d[1] * last[1] < 0.0 {
                d = [-d[0], -d[1]];
            }
            if n > 0 {
                d = [d[0] * 0.6 + last[0] * 0.4, d[1] * 0.6 + last[1] * 0.4];
            }
            last = d;
            let q = [p[0] + d[0] * l.r, p[1] + d[1] * l.r];
            if q[0] < 0.0 || q[1] < 0.0 || q[0] >= self.w as f32 || q[1] >= self.h as f32 {
                break;
            }
            let j = q[1] as usize * self.w + q[0] as usize;
            if n > 0 && (g.id[j] != own || len(sub(lab(soft[j]), first)) > 0.07) {
                break;
            }
            p = q;
            path.push(p);
        }
        if path.len() < 2 {
            return None;
        }
        let r = |j: i32| unit(k as i32, j, l.seed + 20) - 0.5;
        let color = [first[0] + l.jitter * r(1), first[1] + 0.5 * l.jitter * r(2), first[2] + 0.5 * l.jitter * r(3)];
        let (lo, hi) = path.iter().fold(([f32::MAX; 2], [f32::MIN; 2]), |(a, b), p| ([a[0].min(p[0]), a[1].min(p[1])], [b[0].max(p[0]), b[1].max(p[1])]));
        Some(Mark { path, color, own, k, lo, hi })
    }

    pub fn paint(&mut self, g: &Guide, l: &Layer) {
        let soft = blur(g.color, g.id, self.w, self.h, (l.r * 0.8).max(1.0) as usize);
        let list: Vec<(usize, u32)> = g.anchors(self.w, l).into_iter().filter(|(_, at, k)| len(sub(lab(soft[*at]), lab(self.rgb[*at]))) > l.least * (0.6 + 0.8 * unit(*k as i32, 4, l.seed))).map(|x| (x.1, x.2)).collect();
        let marks: Vec<Mark> = crate::par::rows(list.len().div_ceil(256) as u32, &|b| list[b as usize * 256..(b as usize * 256 + 256).min(list.len())].iter().filter_map(|x| self.mark(g, l, &soft, *x)).collect::<Vec<_>>()).into_iter().flatten().collect();
        let (w, h) = (self.w, self.h);
        let rows = h.div_ceil(48).max(8);
        let bands = self.rgb.chunks(rows * w).map(<[V3]>::to_vec).collect::<Vec<_>>();
        self.rgb = crate::par::rows(bands.len() as u32, &|b| {
            let mut own = bands[b as usize].clone();
            let from = b as usize * rows;
            let (top, low) = (from as f32, (from + own.len() / w) as f32);
            let mut band = Band { w, h, from, rgb: &mut own };
            marks.iter().filter(|m| m.lo[1] - l.r <= low && m.hi[1] + l.r + 1.0 >= top).for_each(|m| band.stroke(g, l, m));
            own
        }).concat();
    }
}
