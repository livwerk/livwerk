use crate::img::Rgba;
use engine_core_base::fm;

pub type Xf = [f32; 6];
pub const IDENTITY: Xf = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0];

pub fn khr(offset: [f32; 2], rotation: f32, scale: [f32; 2]) -> Xf {
    let (s, c) = (fm::sinf(rotation), fm::cosf(rotation));
    [c * scale[0], s * scale[1], offset[0], -s * scale[0], c * scale[1], offset[1]]
}

pub fn apply(x: &Xf, uv: [f32; 2]) -> [f32; 2] {
    [x[0] * uv[0] + x[1] * uv[1] + x[2], x[3] * uv[0] + x[4] * uv[1] + x[5]]
}

pub fn inverse(x: &Xf) -> Option<Xf> {
    let det = x[0] * x[4] - x[1] * x[3];
    if det.abs() < 1e-12 {
        return None;
    }
    Some([x[4] / det, -x[1] / det, (x[1] * x[5] - x[2] * x[4]) / det, -x[3] / det, x[0] / det, (x[2] * x[3] - x[0] * x[5]) / det])
}

pub fn then(a: &Xf, b: &Xf) -> Xf {
    [b[0] * a[0] + b[1] * a[3], b[0] * a[1] + b[1] * a[4], b[0] * a[2] + b[1] * a[5] + b[2], b[3] * a[0] + b[4] * a[3], b[3] * a[1] + b[4] * a[4], b[3] * a[2] + b[4] * a[5] + b[5]]
}

pub fn sample(im: &Rgba, uv: [f32; 2]) -> [f32; 4] {
    let (w, h) = (im.width as i64, im.height as i64);
    let (x, y) = (uv[0] * w as f32 - 0.5, uv[1] * h as f32 - 0.5);
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let at = |xx: i64, yy: i64| -> [f32; 4] {
        let o = ((yy.rem_euclid(h) * w + xx.rem_euclid(w)) * 4) as usize;
        [im.data[o] as f32, im.data[o + 1] as f32, im.data[o + 2] as f32, im.data[o + 3] as f32]
    };
    let (x0, y0) = (x0 as i64, y0 as i64);
    let (p, q, r, s) = (at(x0, y0), at(x0 + 1, y0), at(x0, y0 + 1), at(x0 + 1, y0 + 1));
    std::array::from_fn(|k| (p[k] * (1.0 - fx) + q[k] * fx) * (1.0 - fy) + (r[k] * (1.0 - fx) + s[k] * fx) * fy)
}

fn to8(x: f32) -> u8 {
    (x + 0.5).clamp(0.0, 255.0) as u8
}

pub fn resample(im: &Rgba, map: &Xf, w: u32, h: u32) -> Rgba {
    let mut data = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let uv = apply(map, [(x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32]);
            data.extend(sample(im, uv).map(to8));
        }
    }
    Rgba { width: w, height: h, data }
}

pub struct Tri {
    pub dst: [[f32; 2]; 3],
    pub src: [[f32; 2]; 3],
}

pub fn rebake(im: &Rgba, tris: &[Tri], w: u32, h: u32, grow: u32) -> Rgba {
    let (wi, hi) = (w as i64, h as i64);
    let mut data = vec![0u8; (w * h * 4) as usize];
    let mut hit = vec![false; (w * h) as usize];
    for t in tris {
        let p: [[f32; 2]; 3] = t.dst.map(|q| [q[0] * w as f32, q[1] * h as f32]);
        let area = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[2][0] - p[0][0]) * (p[1][1] - p[0][1]);
        if area.abs() < 1e-9 {
            continue;
        }
        let lo = |k: usize| p[0][k].min(p[1][k]).min(p[2][k]).floor() as i64;
        let hi_ = |k: usize| p[0][k].max(p[1][k]).max(p[2][k]).ceil() as i64;
        let (x0, x1, y0, y1) = (lo(0), hi_(0), lo(1), hi_(1));
        if (x1 - x0) > wi * 4 || (y1 - y0) > hi * 4 {
            continue;
        }
        for y in y0..y1 {
            for x in x0..x1 {
                let c = [x as f32 + 0.5, y as f32 + 0.5];
                let e = |a: [f32; 2], b: [f32; 2]| (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
                let (b0, b1, b2) = (e(p[1], p[2]) / area, e(p[2], p[0]) / area, e(p[0], p[1]) / area);
                if b0 < -1e-4 || b1 < -1e-4 || b2 < -1e-4 {
                    continue;
                }
                let uv = [0, 1].map(|k| b0 * t.src[0][k] + b1 * t.src[1][k] + b2 * t.src[2][k]);
                let i = (y.rem_euclid(hi) * wi + x.rem_euclid(wi)) as usize;
                data[i * 4..i * 4 + 4].copy_from_slice(&sample(im, uv).map(to8));
                hit[i] = true;
            }
        }
    }
    for _ in 0..grow {
        let prev = hit.clone();
        let src = data.clone();
        for y in 0..hi {
            for x in 0..wi {
                let i = (y * wi + x) as usize;
                if prev[i] {
                    continue;
                }
                let (mut acc, mut n) = ([0u32; 4], 0u32);
                for (dx, dy) in [(-1i64, 0i64), (1, 0), (0, -1), (0, 1)] {
                    let j = ((y + dy).rem_euclid(hi) * wi + (x + dx).rem_euclid(wi)) as usize;
                    if prev[j] {
                        (0..4).for_each(|k| acc[k] += src[j * 4 + k] as u32);
                        n += 1;
                    }
                }
                if n > 0 {
                    (0..4).for_each(|k| data[i * 4 + k] = ((acc[k] + n / 2) / n) as u8);
                    hit[i] = true;
                }
            }
        }
    }
    let n = (im.width * im.height).max(1) as u64;
    let avg: [u8; 4] = std::array::from_fn(|k| (im.data.chunks_exact(4).map(|p| p[k] as u64).sum::<u64>() / n) as u8);
    for (i, h) in hit.iter().enumerate() {
        if !h {
            data[i * 4..i * 4 + 4].copy_from_slice(&avg);
        }
    }
    Rgba { width: w, height: h, data }
}
