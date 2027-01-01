use super::tone::{lab, rgb, smooth, unit, wave};
use engine_core_base::fm;
use engine_core_mesh::v::*;

pub struct Canvas {
    pub w: usize,
    pub h: usize,
    pub rgb: Vec<V3>,
    pub wet: Vec<f32>,
}

pub struct Guide<'a> {
    pub color: &'a [V3],
    pub id: &'a [u32],
    pub way: &'a [[f32; 2]],
    pub tooth: &'a [f32],
}

pub struct Layer {
    pub r: f32,
    pub long: f32,
    pub least: f32,
    pub body: f32,
    pub jitter: f32,
    pub seed: u32,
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

impl Canvas {
    fn stroke(&mut self, g: &Guide, l: &Layer, path: &[[f32; 2]], color: V3, own: u32, k: u32) {
        let (lo, hi) = path.iter().fold(([f32::MAX; 2], [f32::MIN; 2]), |(a, b), p| ([a[0].min(p[0]), a[1].min(p[1])], [b[0].max(p[0]), b[1].max(p[1])]));
        let r = l.r;
        let (x0, x1) = ((lo[0] - r).max(0.0) as usize, ((hi[0] + r + 1.0).max(0.0) as usize).min(self.w));
        let (y0, y1) = ((lo[1] - r).max(0.0) as usize, ((hi[1] + r + 1.0).max(0.0) as usize).min(self.h));
        let all = (path.len() - 1).max(1) as f32;
        let base = lab(color);
        let spill = (r * 0.3).min(self.h as f32 / 300.0) + 0.6;
        for y in y0..y1 {
            for x in x0..x1 {
                let p = [x as f32 + 0.5, y as f32 + 0.5];
                let (mut best, mut side, mut run) = (f32::MAX, 0f32, 0f32);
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
                let far = fm::sqrtf(best);
                if far > r {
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
                let edge = 1.0 - smooth(0.72 + 0.22 * hair, 1.0, far / r);
                let ends = smooth(0.0, 0.1, run) * (1.0 - smooth(0.62 + 0.3 * hair, 1.0, run));
                let dry = smooth(-0.75, 0.15, g.tooth[i] * 1.2 + hair * 0.8 + 1.0 - 1.35 * smooth(0.3, 1.0, run));
                let a = (edge * ends * (0.35 + 0.65 * dry) * l.body).clamp(0.0, 1.0);
                if a <= 0.004 {
                    continue;
                }
                let tone = rgb([base[0] * (1.0 + 0.055 * hair), base[1], base[2]]);
                self.rgb[i] = lerp(self.rgb[i], tone, a);
                self.wet[i] = self.wet[i].max(a);
            }
        }
    }

    pub fn paint(&mut self, g: &Guide, l: &Layer) {
        let cell = (l.r * 1.05).max(1.6);
        let (nx, ny) = ((self.w as f32 / cell).ceil() as i32, (self.h as f32 / cell).ceil() as i32);
        let soft = blur(g.color, g.id, self.w, self.h, (l.r * 0.8).max(1.0) as usize);
        let mut list: Vec<(f32, usize, u32)> = Vec::new();
        for j in 0..ny {
            for i in 0..nx {
                let q = |k: u32| unit(i, j, l.seed + k);
                let (x, y) = (((i as f32 + q(1)) * cell) as usize, ((j as f32 + q(2)) * cell) as usize);
                if x >= self.w || y >= self.h {
                    continue;
                }
                let at = y * self.w + x;
                if g.id[at] == 0 {
                    continue;
                }
                let off = len(sub(lab(soft[at]), lab(self.rgb[at])));
                if off > l.least {
                    list.push((q(3), at, (j * nx + i) as u32));
                }
            }
        }
        list.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        for (_, at, k) in list {
            let own = g.id[at];
            let first = lab(soft[at]);
            let (mut p, mut last) = ([(at % self.w) as f32 + 0.5, (at / self.w) as f32 + 0.5], [0f32; 2]);
            let flip = if unit(k as i32, 5, l.seed) < 0.5 { -1.0 } else { 1.0 };
            let mut path = vec![p];
            let many = (l.long * (0.6 + 0.8 * unit(k as i32, 6, l.seed))) as usize;
            for n in 0..many.max(2) {
                let i = (p[1] as usize).min(self.h - 1) * self.w + (p[0] as usize).min(self.w - 1);
                let mut d = g.way[i];
                let turn = 0.28 * wave(p[0] / (l.r * 9.0), p[1] / (l.r * 9.0), l.seed + 9);
                d = [d[0] - d[1] * turn, d[1] + d[0] * turn];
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
                continue;
            }
            let r = |j: i32| unit(k as i32, j, l.seed + 20) - 0.5;
            let c = rgb([first[0] + l.jitter * r(1), first[1] + 0.5 * l.jitter * r(2), first[2] + 0.5 * l.jitter * r(3)]);
            self.stroke(g, l, &path, c, own, k);
        }
    }
}
