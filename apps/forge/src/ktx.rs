use crate::color;
use crate::stage::Tex;
use engine_core_base::fm;

#[derive(Clone, Copy, PartialEq)]
pub enum Format {
    Rgba8,
    Bc7,
    Uastc,
}

const W4: [u32; 16] = [0, 4, 9, 13, 17, 21, 26, 30, 34, 38, 43, 47, 51, 55, 60, 64];

struct Bits {
    v: u128,
    n: u32,
}

impl Bits {
    fn put(&mut self, x: u32, bits: u32) {
        self.v |= ((x as u128) & ((1u128 << bits) - 1)) << self.n;
        self.n += bits;
    }
}

fn interp(e0: [u32; 4], e1: [u32; 4], i: usize) -> [u32; 4] {
    core::array::from_fn(|k| ((64 - W4[i]) * e0[k] + W4[i] * e1[k] + 32) >> 6)
}

fn err(a: [u32; 4], b: [u8; 4]) -> u32 {
    (0..4).map(|k| { let d = a[k] as i32 - b[k] as i32; (d * d) as u32 }).sum()
}

pub fn bc7_block(px: &[[u8; 4]; 16]) -> [u8; 16] {
    let mean: [f32; 4] = core::array::from_fn(|k| px.iter().map(|p| p[k] as f32).sum::<f32>() / 16.0);
    let mut cov = [[0f32; 4]; 4];
    for p in px {
        let d: [f32; 4] = core::array::from_fn(|k| p[k] as f32 - mean[k]);
        for i in 0..4 {
            for j in 0..4 {
                cov[i][j] += d[i] * d[j];
            }
        }
    }
    let mut ax = [1f32, 1.0, 1.0, 0.5];
    for _ in 0..8 {
        let n: [f32; 4] = core::array::from_fn(|i| (0..4).map(|j| cov[i][j] * ax[j]).sum());
        let l = fm::sqrtf(n.iter().map(|x| x * x).sum::<f32>());
        if l < 1e-6 {
            break;
        }
        ax = n.map(|x| x / l);
    }
    let t: Vec<f32> = px.iter().map(|p| (0..4).map(|k| (p[k] as f32 - mean[k]) * ax[k]).sum()).collect();
    let (lo, hi) = (t.iter().fold(f32::INFINITY, |a, b| a.min(*b)), t.iter().fold(f32::NEG_INFINITY, |a, b| a.max(*b)));
    let ends = [lo, hi].map(|s| -> [f32; 4] { core::array::from_fn(|k| (mean[k] + ax[k] * s).clamp(0.0, 255.0)) });
    let mut best: Option<(u32, [u32; 4], [u32; 4], u32, u32, [usize; 16])> = None;
    for p0 in 0..2u32 {
        for p1 in 0..2u32 {
            let q = |e: [f32; 4], p: u32| -> [u32; 4] { e.map(|x| ((x - p as f32) * 0.5 + 0.5).floor().clamp(0.0, 127.0) as u32) };
            let (c0, c1) = (q(ends[0], p0), q(ends[1], p1));
            let (e0, e1) = (c0.map(|c| (c << 1) | p0), c1.map(|c| (c << 1) | p1));
            let pal: Vec<[u32; 4]> = (0..16).map(|i| interp(e0, e1, i)).collect();
            let mut idx = [0usize; 16];
            let mut total = 0u32;
            for (k, p) in px.iter().enumerate() {
                let (bi, be) = (0..16).map(|i| (i, err(pal[i], *p))).min_by_key(|x| (x.1, x.0)).unwrap();
                idx[k] = bi;
                total += be;
            }
            if best.as_ref().is_none_or(|b| total < b.0) {
                best = Some((total, c0, c1, p0, p1, idx));
            }
        }
    }
    let (_, mut c0, mut c1, mut p0, mut p1, mut idx) = best.unwrap();
    if idx[0] >= 8 {
        core::mem::swap(&mut c0, &mut c1);
        core::mem::swap(&mut p0, &mut p1);
        idx = idx.map(|i| 15 - i);
    }
    let mut b = Bits { v: 0, n: 0 };
    b.put(1 << 6, 7);
    for k in 0..4 {
        b.put(c0[k], 7);
        b.put(c1[k], 7);
    }
    b.put(p0, 1);
    b.put(p1, 1);
    for (k, i) in idx.iter().enumerate() {
        b.put(*i as u32, if k == 0 { 3 } else { 4 });
    }
    b.v.to_le_bytes()
}

pub fn half(t: &Tex) -> Tex {
    let (w, h) = ((t.w / 2).max(1), (t.h / 2).max(1));
    let mut out = Tex::new(w, h, t.srgb);
    for y in 0..h {
        for x in 0..w {
            let mut s = [0f32; 4];
            let mut n = 0f32;
            for dy in 0..2 {
                for dx in 0..2 {
                    let c = t.at((x * 2 + dx).min(t.w - 1), (y * 2 + dy).min(t.h - 1));
                    for k in 0..4 {
                        s[k] += if t.srgb && k < 3 { color::to_linear(c[k]) } else { c[k] as f32 / 255.0 };
                    }
                    n += 1.0;
                }
            }
            let px: [u8; 4] = core::array::from_fn(|k| if t.srgb && k < 3 { color::to_byte(s[k] / n) } else { (s[k] / n * 255.0 + 0.5).clamp(0.0, 255.0) as u8 });
            out.put(x, y, px);
        }
    }
    out
}

fn encode(t: &Tex, f: Format) -> Vec<u8> {
    match f {
        Format::Rgba8 | Format::Uastc => t.px.clone(),
        Format::Bc7 => {
            let (bw, bh) = (t.w.div_ceil(4), t.h.div_ceil(4));
            let rows = crate::par::rows(bh, &|by| {
                let mut out = Vec::with_capacity(bw as usize * 16);
                for bx in 0..bw {
                    let px: [[u8; 4]; 16] = core::array::from_fn(|k| t.at((bx * 4 + k as u32 % 4).min(t.w - 1), (by * 4 + k as u32 / 4).min(t.h - 1)));
                    out.extend_from_slice(&bc7_block(&px));
                }
                out
            });
            rows.concat()
        }
    }
}

fn dfd(f: Format, srgb: bool, alpha: bool) -> Vec<u8> {
    let blocks = f != Format::Rgba8;
    let mut d = Vec::new();
    let samples: Vec<[u32; 4]> = match f {
        Format::Rgba8 => (0..4u32).map(|k| {
            let ch = if k == 3 { 15 | if srgb { 0x10 } else { 0 } } else { k };
            [k * 8 | 7 << 16 | ch << 24, 0, 0, 255]
        }).collect(),
        Format::Bc7 => vec![[127 << 16, 0, 0, u32::MAX]],
        Format::Uastc => vec![[127 << 16 | (if alpha { 3 } else { 0 }) << 24, 0, 0, u32::MAX]],
    };
    let block = 24 + 16 * samples.len() as u32;
    d.extend_from_slice(&(block + 4).to_le_bytes());
    d.extend_from_slice(&0u32.to_le_bytes());
    d.extend_from_slice(&(2u32 | block << 16).to_le_bytes());
    let model = match f { Format::Bc7 => 134u32, Format::Uastc => 166, Format::Rgba8 => 1 };
    d.extend_from_slice(&(model | 1 << 8 | (if srgb { 2 } else { 1 }) << 16).to_le_bytes());
    d.extend_from_slice(&(if blocks { 0x0000_0303u32 } else { 0 }).to_le_bytes());
    d.extend_from_slice(&(match f { Format::Bc7 => 16u32, Format::Uastc => 0, Format::Rgba8 => 4 }).to_le_bytes());
    d.extend_from_slice(&0u32.to_le_bytes());
    for s in samples {
        for x in s {
            d.extend_from_slice(&x.to_le_bytes());
        }
    }
    d
}

fn coverage(t: &Tex, cut: f32, scale: f32) -> f32 {
    let a = |x: u32, y: u32| (t.px[((y.min(t.h - 1) * t.w + x.min(t.w - 1)) * 4 + 3) as usize] as f32 / 255.0 * scale).min(1.0);
    let rows = crate::par::rows(t.h, &|y| (0..t.w).map(|x| {
        let (p, q, r, s) = (a(x, y), a(x + 1, y), a(x, y + 1), a(x + 1, y + 1));
        [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)].iter().filter(|(u, v)| (p * (1.0 - u) + q * u) * (1.0 - v) + (r * (1.0 - u) + s * u) * v > cut).count() as u32
    }).sum::<u32>());
    rows.iter().sum::<u32>() as f32 / (t.w * t.h * 4).max(1) as f32
}

fn keep_coverage(t: &mut Tex, cut: f32, want: f32) {
    if !(0.001..0.999).contains(&want) {
        return;
    }
    let (mut lo, mut hi) = (0.0f32, 16.0f32);
    for _ in 0..16 {
        let mid = (lo + hi) * 0.5;
        if coverage(t, cut, mid) < want { lo = mid } else { hi = mid }
    }
    let s = (lo + hi) * 0.5;
    for p in t.px.chunks_exact_mut(4) {
        p[3] = (p[3] as f32 * s + 0.5).clamp(0.0, 255.0) as u8;
    }
}

pub fn write(t: &Tex, f: Format, mips: bool, zlib: bool) -> Result<Vec<u8>, String> {
    write_cover(t, f, mips, zlib, None)
}

#[cfg(target_arch = "wasm32")]
fn uastc(_: &[Tex]) -> Result<Vec<(Vec<u8>, usize)>, String> {
    Err("The web version cannot compress UASTC textures".into())
}

#[cfg(not(target_arch = "wasm32"))]
fn uastc(levels: &[Tex]) -> Result<Vec<(Vec<u8>, usize)>, String> {
    let l: Vec<engine_uastc::Level> = levels.iter().map(|l| engine_uastc::Level { w: l.w, h: l.h, px: &l.px }).collect();
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(16) as u32;
    let out = engine_uastc::encode(&l, levels[0].srgb, 2, None, threads)?;
    Ok(out.into_iter().map(|b| (ruzstd::encoding::compress_to_vec(&b[..], ruzstd::encoding::CompressionLevel::Fastest), b.len())).collect())
}

pub fn write_cover(t: &Tex, f: Format, mips: bool, zlib: bool, cut: Option<f32>) -> Result<Vec<u8>, String> {
    let mut levels = vec![t.clone()];
    let (mut plain, want) = (t.clone(), cut.map(|c| (c, coverage(t, c, 1.0))));
    while mips && (plain.w > 1 || plain.h > 1) {
        plain = half(&plain);
        let mut n = plain.clone();
        if let Some((c, w)) = want {
            keep_coverage(&mut n, c, w);
        }
        levels.push(n);
    }
    let basis = f == Format::Uastc;
    let data: Vec<(Vec<u8>, usize)> = if basis { uastc(&levels)? } else { levels.iter().map(|l| {
        let raw = encode(l, f);
        let n = raw.len();
        (if zlib { miniz_oxide::deflate::compress_to_vec_zlib(&raw, 6) } else { raw }, n)
    }).collect() };
    let vk = match (f, t.srgb) { (Format::Rgba8, false) => 37u32, (Format::Rgba8, true) => 43, (Format::Bc7, false) => 145, (Format::Bc7, true) => 146, (Format::Uastc, _) => 0 };
    let d = dfd(f, t.srgb, t.px.chunks_exact(4).any(|p| p[3] != 255));
    let head = 80 + 24 * levels.len();
    let mut out = vec![0xAB, 0x4B, 0x54, 0x58, 0x20, 0x32, 0x30, 0xBB, 0x0D, 0x0A, 0x1A, 0x0A];
    for x in [vk, 1, t.w, t.h, 0, 0, 1, levels.len() as u32, if basis { 2 } else if zlib { 3 } else { 0 }] {
        out.extend_from_slice(&x.to_le_bytes());
    }
    for x in [head as u32, d.len() as u32, 0, 0] {
        out.extend_from_slice(&x.to_le_bytes());
    }
    out.extend_from_slice(&[0u8; 16]);
    let mut off = head + d.len();
    let mut place = vec![(0usize, 0usize); levels.len()];
    for i in (0..levels.len()).rev() {
        off = if basis { off } else { off.div_ceil(16) * 16 };
        place[i] = (off, data[i].0.len());
        off += data[i].0.len();
    }
    for (i, (o, l)) in place.iter().enumerate() {
        for x in [*o as u64, *l as u64, data[i].1 as u64] {
            out.extend_from_slice(&x.to_le_bytes());
        }
    }
    out.extend_from_slice(&d);
    for i in (0..levels.len()).rev() {
        out.resize(place[i].0, 0);
        out.extend_from_slice(&data[i].0);
    }
    Ok(out)
}
