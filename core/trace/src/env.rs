use engine_core_base::fm;
use engine_core_mesh::v::*;

#[derive(Clone, Debug)]
pub struct Env {
    pub path: String,
    pub w: usize,
    pub h: usize,
    pub px: Vec<V3>,
    pub power: f32,
    pub rotate: f32,
    pub cs: (f32, f32),
    pub rows: Vec<f32>,
    pub cols: Vec<f32>,
    pub share: Vec<f32>,
}

fn lum(c: V3) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

fn find(cdf: &[f32], x: f32) -> usize {
    let (mut lo, mut hi) = (0usize, cdf.len() - 1);
    while hi - lo > 1 {
        let m = (lo + hi) / 2;
        if cdf[m] <= x { lo = m } else { hi = m }
    }
    lo
}

impl Env {
    pub fn new(path: &str, w: usize, h: usize, px: Vec<V3>, power: f32, rotate: f32) -> Env {
        let (mut rows, mut cols, mut share) = (vec![0f32; h + 1], vec![0f32; h * (w + 1)], vec![0f32; w * h]);
        let mut total = 0f64;
        let mut row_sum = vec![0f64; h];
        for y in 0..h {
            let st = fm::sinf(fm::PIF * (y as f32 + 0.5) / h as f32);
            for x in 0..w {
                let k = lum(px[y * w + x]).max(0.0) * st;
                share[y * w + x] = k;
                row_sum[y] += k as f64;
            }
            total += row_sum[y];
        }
        if total > 0.0 {
            let mut acc = 0f64;
            for y in 0..h {
                acc += row_sum[y];
                rows[y + 1] = (acc / total) as f32;
                let mut a = 0f64;
                for x in 0..w {
                    a += share[y * w + x] as f64;
                    cols[y * (w + 1) + x + 1] = if row_sum[y] > 0.0 { (a / row_sum[y]) as f32 } else { (x + 1) as f32 / w as f32 };
                }
                for x in 0..w {
                    share[y * w + x] = (share[y * w + x] as f64 / total) as f32;
                }
            }
            rows[h] = 1.0;
        }
        let r = rad(rotate);
        Env { path: path.to_string(), w, h, px, power, rotate, cs: (fm::cosf(r), fm::sinf(r)), rows, cols, share }
    }

    fn uv(&self, d: V3) -> (f32, f32) {
        let (c, s) = self.cs;
        let (x, z) = (d[0] * c - d[2] * s, d[0] * s + d[2] * c);
        let y = d[1].clamp(-1.0, 1.0);
        (fm::atan2f(x, z) / (2.0 * fm::PIF) + 0.5, fm::atan2f(fm::sqrtf((1.0 - y * y).max(0.0)), y) / fm::PIF)
    }

    fn cell(&self, d: V3) -> usize {
        let (u, v) = self.uv(d);
        let (x, y) = (((u * self.w as f32) as usize).min(self.w - 1), ((v * self.h as f32) as usize).min(self.h - 1));
        y * self.w + x
    }

    pub fn radiance(&self, d: V3) -> V3 {
        mul(self.px[self.cell(d)], self.power)
    }

    pub fn pdf(&self, d: V3) -> f32 {
        let st = fm::sqrtf((1.0 - d[1] * d[1]).max(0.0));
        if st <= 1e-6 {
            return 0.0;
        }
        self.share[self.cell(d)] * (self.w * self.h) as f32 / (2.0 * fm::PIF * fm::PIF * st)
    }

    pub fn sample(&self, a: f32, b: f32) -> Option<(V3, f32)> {
        if self.rows[self.h] <= 0.0 {
            return None;
        }
        let y = find(&self.rows, a).min(self.h - 1);
        let fy = (a - self.rows[y]) / (self.rows[y + 1] - self.rows[y]).max(1e-12);
        let row = &self.cols[y * (self.w + 1)..(y + 1) * (self.w + 1)];
        let x = find(row, b).min(self.w - 1);
        let fx = (b - row[x]) / (row[x + 1] - row[x]).max(1e-12);
        let (u, v) = ((x as f32 + fx.clamp(0.0, 1.0)) / self.w as f32, (y as f32 + fy.clamp(0.0, 1.0)) / self.h as f32);
        let (th, ph) = (v * fm::PIF, (u - 0.5) * 2.0 * fm::PIF);
        let (st, ct) = (fm::sinf(th), fm::cosf(th));
        let (xr, zr) = (st * fm::sinf(ph), st * fm::cosf(ph));
        let (c, s) = self.cs;
        let d = norm([xr * c + zr * s, ct, -xr * s + zr * c]);
        let p = self.pdf(d);
        (p > 0.0).then_some((d, p))
    }
}
