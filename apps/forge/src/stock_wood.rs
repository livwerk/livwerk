use crate::stage::Tex;
use crate::color::to_byte;
use engine_core_base::fm;
use std::sync::Arc;
use engine_core_mesh::noise::Rng;
use engine_core_mesh::v::*;

pub const ACROSS: f32 = 0.4096;
pub const TILE: f32 = 0.08192;
pub const ROWS: usize = 16;

pub struct Wood {
    pub seed: u32,
    pub logs: usize,
    pub wide: [f32; 2],
    pub vary: f32,
    pub keep: f32,
    pub late: [f32; 3],
    pub year: f32,
    pub bands: Vec<[f32; 2]>,
    pub line: [f32; 3],
    pub drift: f32,
    pub tones: Vec<V3>,
    pub flush: [f32; 2],
    pub flushed: V3,
    pub sap: [f32; 2],
    pub sapwood: V3,
    pub pores: [[f32; 3]; 2],
    pub fibre: Vec<[f32; 2]>,
}

fn normal(r: &mut Rng) -> f32 {
    let (a, b) = (r.f32().max(1e-6), r.f32());
    fm::sqrtf(-2.0 * fm::logf(a)) * fm::cosf(b * core::f32::consts::TAU)
}

fn wander(r: &mut Rng, n: usize, over: f32) -> Vec<f32> {
    let keep = fm::expf(-1.0 / over.max(0.05));
    let fresh = fm::sqrtf(1.0 - keep * keep);
    let mut x = normal(r);
    (0..n).map(|_| { x = x * keep + fresh * normal(r); x }).collect()
}

pub fn ramp(l: &[V3], t: f32) -> V3 {
    let x = t.clamp(0.0, 1.0) * (l.len() - 1) as f32;
    let i = (x as usize).min(l.len().saturating_sub(2));
    if l.len() < 2 { l[0] } else { lerp(l[i], l[i + 1], x - i as f32) }
}

struct Year {
    from: f32,
    to: f32,
    tone: f32,
    swing: f32,
    phase: f32,
    line: f32,
    flush: f32,
}

fn years(w: &Wood, log: usize) -> Vec<Year> {
    let mut r = Rng::new((w.seed as u64) << 20 | log as u64);
    let least = w.wide[0].min(w.wide[1]).max(0.2);
    let n = (ACROSS * 1000.0 / least * 1.8) as usize + 8;
    let size = wander(&mut r, n, 1.0 / (1.0 - w.keep.clamp(0.0, 0.98)));
    let slow = wander(&mut r, n, 24.0);
    let tone: Vec<Vec<f32>> = w.bands.iter().map(|b| wander(&mut r, n, b[0])).collect();
    let flush = wander(&mut r, n, w.flush[0]);
    let (mut out, mut at) = (Vec::new(), 0f32);
    for i in 0..n {
        let k = (at / (ACROSS * 1000.0)).min(1.0);
        let wide = (w.wide[0] + (w.wide[1] - w.wide[0]) * k) * fm::expf(w.vary * (0.85 * size[i] + 0.5 * slow[i]));
        let t = tone.iter().zip(&w.bands).map(|(l, b)| l[i] * b[1]).sum::<f32>() + w.year * normal(&mut r);
        let line = if r.f32() * w.line[0].max(1.0) < 1.0 { w.line[1] * (0.45 + 0.75 * r.f32()) } else { 0.0 };
        out.push(Year { from: at, to: at + wide.max(0.25), tone: t, swing: w.drift * normal(&mut r), phase: r.f32() * core::f32::consts::TAU, line, flush: (flush[i] * w.flush[1]).max(0.0) });
        at += wide.max(0.25);
        if at > ACROSS * 1000.0 + 4.0 {
            break;
        }
    }
    out
}

fn shade(w: &Wood, was: &Year, y: &Year, mm: f32, row: f32) -> (f32, f32) {
    let f = ((mm - y.from) / (y.to - y.from)).clamp(0.0, 1.0);
    let rise = ((f - w.late[0]) / (1.0 - w.late[0]).max(0.02)).clamp(0.0, 1.0);
    let late = fm::powf(rise, w.late[1].max(0.1));
    let line = y.line * (1.0 - ((y.to - mm) / w.line[2].max(0.05)).clamp(0.0, 1.0));
    let live = |y: &Year| y.tone + y.swing * fm::sinf(y.phase + row * 5.6) + 0.6 * y.swing * fm::sinf(y.phase * 3.7 + row * 11.0);
    let some = (0.2 + 1.0 * fm::sinf(y.phase * 2.3 + row * 8.0)).clamp(0.0, 1.0);
    let k = crate::tnoise::sm(0.0, 0.85, f);
    (live(was) + (live(y) - live(was)) * k + w.late[2] * (late - 0.35) + line * some, late)
}

pub fn table(w: &Wood, n: usize) -> Tex {
    let high = w.logs * ROWS;
    let mut out = Tex::new(n as u32, high as u32, true);
    let fine = 6;
    let rows = crate::par::rows(w.logs as u32, &|log| {
        let list = years(w, log as usize);
        let mut px = Vec::with_capacity(n * ROWS * 4);
        for row in 0..ROWS {
            let r = (row as f32 + 0.5) / ROWS as f32;
            let mut k = 0;
            for x in 0..n {
                let (mut c, mut pore) = ([0f32; 3], 0f32);
                for s in 0..fine {
                    let mm = (x as f32 + (s as f32 + 0.5) / fine as f32) / n as f32 * ACROSS * 1000.0;
                    while k + 1 < list.len() && mm >= list[k].to {
                        k += 1;
                    }
                    let y = &list[k];
                    let (tone, late) = shade(w, &list[k.saturating_sub(1)], y, mm, r);
                    let mut one = ramp(&w.tones, 0.5 + 0.5 * tone / (1.0 + 0.55 * tone.abs()));
                    one = lerp(one, w.flushed, (y.flush * (1.0 - 0.4 * late)).clamp(0.0, 0.85));
                    let sap = crate::tnoise::sm(w.sap[0] - w.sap[1], w.sap[0] + w.sap[1], mm);
                    one = lerp(one, lerp(w.sapwood, mul(w.sapwood, 0.8), late), sap);
                    c = add(c, one);
                    pore += 1.0 - 0.75 * late;
                }
                let c = mul(c, 1.0 / fine as f32);
                px.extend([crate::color::to_byte(c[0]), crate::color::to_byte(c[1]), crate::color::to_byte(c[2]), (pore / fine as f32 * 255.0 + 0.5) as u8]);
            }
        }
        px
    });
    out.px = rows.concat();
    out
}

pub fn mean(t: &Tex) -> V3 {
    let lut = crate::color::lut();
    let s = t.px.chunks_exact(4).fold([0f64; 3], |s, p| [0, 1, 2].map(|k| s[k] + lut[p[k] as usize] as f64));
    s.map(|x| (x / (t.w * t.h) as f64) as f32)
}

pub fn settle(t: &mut Tex, want: V3) {
    let lut = crate::color::lut();
    for _ in 0..3 {
        let c = mean(t);
        let k = [0, 1, 2].map(|i| want[i] / c[i].max(1e-4));
        t.px.chunks_exact_mut(4).for_each(|p| (0..3).for_each(|i| p[i] = crate::color::to_byte((lut[p[i] as usize] * k[i]).min(1.0))));
    }
}

fn dots(r: &mut Rng, n: usize, want: [f32; 3]) -> Vec<f32> {
    let mm = TILE * 1000.0;
    let (many, px) = ((want[0] * mm * mm) as usize, mm / n as f32);
    let mut cover = vec![0f32; n * n];
    let mut stamp = |x: f32, y: f32, d: f32| {
        let (rad, soft) = (d * 0.5 / px, 0.6f32);
        let reach = (rad + 1.0).ceil() as i32;
        for j in -reach..=reach {
            for i in -reach..=reach {
                let (cx, cy) = ((x / px).floor() + i as f32 + 0.5, (y / px).floor() + j as f32 + 0.5);
                let far = fm::sqrtf((cx - x / px) * (cx - x / px) + (cy - y / px) * (cy - y / px));
                let k = ((rad + soft - far) / (2.0 * soft)).clamp(0.0, 1.0) * (rad / soft).min(1.0);
                let at = (cy as i32).rem_euclid(n as i32) as usize * n + (cx as i32).rem_euclid(n as i32) as usize;
                cover[at] = cover[at].max(k);
            }
        }
    };
    let (seed, clump) = (r.u32(), (mm / 3.4).round() as i32);
    let mut left = many;
    while left > 0 {
        let (x, y) = (r.f32() * mm, r.f32() * mm);
        if r.f32() > 0.42 + 1.5 * crate::tnoise::perlin(x / mm, y / mm, [clump, clump], seed) {
            continue;
        }
        left -= 1;
        let d = want[1] + (want[2] - want[1]) * r.f32() * r.f32().max(0.3);
        stamp(x, y, d);
        let (mut a, turn) = (0.0, r.f32() * core::f32::consts::TAU);
        while r.f32() < 0.28 && a < 3.0 {
            a += 1.0;
            stamp(x + fm::cosf(turn) * d * 0.86 * a, y + fm::sinf(turn) * d * 0.86 * a, d * (0.75 + 0.3 * r.f32()));
        }
    }
    cover
}

pub fn cross(w: &Wood, n: usize) -> Tex {
    let mut r = Rng::new(w.seed as u64 ^ 0x51ab);
    let (big, small) = (dots(&mut r, n, w.pores[0]), dots(&mut r, n, w.pores[1]));
    let mm = TILE * 1000.0;
    let all: f32 = w.fibre.iter().map(|f| f[1]).sum::<f32>().max(1e-6);
    let tone = crate::par::rows(n as u32, &|y| (0..n).map(|x| {
        let (u, v) = ((x as f32 + 0.5) / n as f32, (y as f32 + 0.5) / n as f32);
        w.fibre.iter().enumerate().map(|(i, f)| { let m = ((mm / f[0]).round() as i32).max(1); crate::tnoise::perlin(u, v, [m, m], w.seed.wrapping_add(i as u32 * 977)) * f[1] }).sum::<f32>() / all
    }).collect::<Vec<f32>>()).concat();
    let mid = tone.iter().sum::<f32>() / tone.len() as f32;
    let dev = fm::sqrtf(tone.iter().map(|x| (x - mid) * (x - mid)).sum::<f32>() / tone.len() as f32).max(1e-6);
    let mut out = Tex::new(n as u32, n as u32, false);
    let q = |x: f32| (x.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    for i in 0..n * n {
        out.px[i * 4..i * 4 + 4].copy_from_slice(&[q(big[i]), 128, q(0.5 + (tone[i] - mid) / dev / 6.0), q(small[i])]);
    }
    out
}

fn chance(a: i32, b: i32, c: i32) -> f32 {
    let mut h = (a as u32).wrapping_mul(0x8da6_b343).wrapping_add((b as u32).wrapping_mul(0xd816_3841)).wrapping_add((c as u32).wrapping_mul(0xcb1a_b31f));
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    h ^= h >> 15;
    (h >> 8) as f32 / 16_777_216.0
}

pub fn cloud(p: V3) -> f32 {
    let c = p.map(f32::floor);
    let [u, v, w] = [0, 1, 2].map(|k| { let f = p[k] - c[k]; f * f * f * (f * (f * 6.0 - 15.0) + 10.0) });
    let i = c.map(|x| x as i32);
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let g = |x: i32, y: i32, z: i32| chance(i[0] + x, i[1] + y, i[2] + z);
    let face = |z: i32| mix(mix(g(0, 0, z), g(1, 0, z), u), mix(g(0, 1, z), g(1, 1, z), u), v);
    mix(face(0), face(1), w)
}

fn knot(q: V3, row: f32) -> f32 {
    let g = [q[0] * 9.0, q[1] * 9.0, q[2] * 2.2 + row * 23.0];
    let c = g.map(f32::floor);
    let i = c.map(|x| x as i32);
    let a = chance(i[0], i[1], i[2]);
    if a > 0.4 {
        return 0.0;
    }
    let at = [chance(i[1], i[2], i[0] + 5), chance(i[2], i[0], i[1] + 11), chance(i[0] + 3, i[2], i[1])];
    let d = [0, 1, 2].map(|k| (g[k] - c[k] - 0.3 - 0.4 * at[k]) * if k == 2 { 13.0 } else { 8.0 });
    (a - 0.15) * 0.022 * fm::expf(-dot(d, d))
}

pub struct Grain {
    small: Levels,
    wave: V3,
    pore: V3,
    mean: V3,
    fibre: f32,
    deep: f32,
    rough: f32,
    ray: f32,
}

pub struct Seen {
    pub color: V3,
    pub height: f32,
    pub rough: f32,
}

pub struct Bend {
    off: [f32; 2],
    ripple: f32,
    row: f32,
    end: f32,
    flat: f32,
}

const LEVELS: usize = 5;

type Levels = Arc<[Vec<Arc<Tex>>; 2]>;

static SMALL: crate::solid::Memo<Levels> = crate::solid::Memo::new();

pub fn trim() {
    SMALL.trim(3);
}

fn levels(st: &crate::stage::Stage, base: &str, data: &str) -> Option<Levels> {
    let (year, cell) = (st.texs.get(base)?.clone(), st.texs.get(data)?.clone());
    let key = st.texs.digest_of(base)?.rotate_left(1) ^ st.texs.digest_of(data)?;
    Some(SMALL.of(key, || {
        let mut l = vec![year];
        for k in 1..LEVELS {
            l.push(Arc::new(narrow(&l[k - 1])));
        }
        Arc::new([l, (0..LEVELS as u32).map(|k| crate::mip::small(&cell, k)).collect()])
    }))
}

fn narrow(t: &Tex) -> Tex {
    let (mut out, lut) = (Tex::new(t.w / 2, t.h, t.srgb), crate::color::lut());
    for y in 0..t.h {
        for x in 0..t.w / 2 {
            let (a, b) = (t.at(x * 2, y), t.at(x * 2 + 1, y));
            out.put(x, y, [0, 1, 2, 3].map(|k| if t.srgb && k < 3 { to_byte((lut[a[k] as usize] + lut[b[k] as usize]) * 0.5) } else { ((a[k] as u32 + b[k] as u32) / 2) as u8 }));
        }
    }
    out
}

impl Grain {
    pub fn of(st: &crate::stage::Stage, mat: &str) -> Result<Grain, engine_api::ApiError> {
        let m = st.mat(mat);
        let list = |k: &str, d: &[f32]| m.params.get(k).cloned().unwrap_or_else(|| d.to_vec());
        let three = |k: &str| { let v = list(k, &[0.0; 3]); [0, 1, 2].map(|i| v.get(i).copied().unwrap_or(0.0)) };
        let small = m.base_tex.as_ref().zip(m.data_tex.as_ref()).and_then(|(a, b)| levels(st, a, b)).ok_or_else(|| engine_api::ApiError::bad_args(format!("Material {mat} is not a stock material")))?;
        Ok(Grain { small, wave: three("stock.wave"), pore: three("stock.pore"), mean: three("stock.mean").map(|x| x.max(1e-4)), fibre: list("stock.fibre", &[0.14])[0], deep: list("stock.deep", &[1.0])[0], rough: m.num("surf.rough"), ray: list("stock.ray", &[0.0])[0] })
    }

    fn fleck(&self, p: V3, row: f32, wide: f32) -> f32 {
        let r = fm::sqrtf(p[0] * p[0] + p[1] * p[1]).max(1e-4);
        let turn = fm::atan2f(p[1], p[0]);
        let (mut most, seed) = (0f32, (row * 97.0) as i32);
        for (band, gap, long, thick) in [(0.031f32, 0.0052f32, 0.034f32, 0.00013f32), (0.013, 0.0021, 0.012, 0.00006)] {
            let j = (r / band).floor();
            let mid = (j + 0.5) * band;
            let many = (core::f32::consts::TAU * mid / gap).round().max(3.0);
            let t = (turn / core::f32::consts::TAU + 0.5) * many;
            let i = t.floor();
            let shift = chance(i as i32, j as i32, seed);
            let z = p[2] / long + shift * 7.0;
            let k = z.floor();
            let own = |n: i32| chance(i as i32 * 31 + n, j as i32 * 17 + seed, k as i32 * 7 + n);
            if own(1) > 0.72 {
                continue;
            }
            let (dz, dr) = ((z - k - 0.5) * 2.0 / (0.55 + 0.4 * own(2)), (r - mid) * 2.0 / band / (0.6 + 0.4 * own(3)));
            let lens = 1.0 - dz * dz - dr * dr;
            if lens <= 0.0 {
                continue;
            }
            let bow = 0.0011 * (cloud([p[2] * 60.0 + i, r * 90.0, row * 50.0]) - 0.5);
            let off = ((t - i - 0.3 - 0.4 * own(4)) * gap * r / mid + bow).abs();
            let (own, soft) = (thick * (0.7 + 0.9 * own(5)) * fm::sqrtf(lens), wide.max(0.00005));
            most = most.max(((own + soft - off) / (2.0 * soft)).clamp(0.0, 1.0) * (own / soft).min(1.0) * lens.min(0.25) * 4.0);
        }
        most
    }

    pub fn bend(&self, at: [f32; 4], n: V3) -> Bend {
        let end = n[2].abs();
        let (q, row) = ([at[0] * ACROSS, at[1], at[2]], at[3]);
        let (a, b) = ([q[0] * 2.6, q[1] * 2.6, q[2] * 0.42 + row * 97.0], [q[0] * 11.0, q[1] * 11.0, q[2] * 1.7 + row * 41.0]);
        let swap = |p: V3, k: f32| [p[1] + k, p[0] + k, p[2] + k];
        let w = [cloud(a), cloud(swap(a, 19.7)), cloud(b), cloud(swap(b, 7.3))].map(|x| x - 0.5);
        let ripple = (cloud([q[0] * 42.0, q[1] * 42.0, q[2] * 5.0 + row * 13.0]) - 0.5) * self.wave[1] * 0.42 + knot(q, row);
        Bend { off: [w[0] * self.wave[0] + w[2] * self.wave[1], w[1] * self.wave[0] + w[3] * self.wave[1]], ripple, row: (w[0] + 0.8 * w[2] + 0.25 * (ripple / self.wave[1].max(1e-5)).clamp(-0.5, 0.5)) * 0.6 * self.wave[2], end, flat: { let l = fm::sqrtf(q[0] * q[0] + q[1] * q[1]).max(1e-5); ((n[0] * q[0] + n[1] * q[1]) / l).abs() } }
    }

    pub fn read(&self, at: [f32; 4], b: &Bend, blur: [usize; 2], foot: f32) -> Seen {
        let p = [at[0] * ACROSS + b.off[0], at[1] + b.off[1]];
        let year = crate::scene::sample(&self.small[0][blur[0].min(LEVELS - 1)], [(fm::sqrtf(p[0] * p[0] + p[1] * p[1]) + b.ripple) / ACROSS, at[3] + b.row]);
        let cell = crate::scene::sample(&self.small[1][blur[1].min(LEVELS - 1)], [(p[0] + at[2] * 0.011) / TILE, (p[1] + at[2] * 0.015) / TILE]);
        let pore = cell[0] * year[3] * 1.25 + cell[3] * 0.5;
        let k = fm::powf(2.0, (cell[2] - 0.5) * 6.0 * self.fibre) * (1.0 - pore * self.pore[0]).max(0.05) * (1.0 - 0.4 * b.end * b.end);
        let ray = if self.ray > 0.0 { self.ray * self.fleck([p[0], p[1], at[2]], at[3], foot * 0.5) } else { 0.0 };
        let k = k * (1.0 + ray * if b.end > 0.6 { 0.12 } else { 0.26 - 0.62 * b.flat });
        Seen { color: [0, 1, 2].map(|i| self.mean[i] * fm::powf(year[i].max(1e-4) / self.mean[i], self.deep) * k), height: -pore * self.pore[1], rough: (self.rough + 0.16 * pore + 0.05 * (cell[2] - 0.5) + 0.2 * b.end * b.end).clamp(0.04, 1.0) }
    }
}
