use crate::digest::{In, Sink};
use crate::par::rows;
use crate::swe::Flow;
use engine_core_base::fm;
use engine_core_mesh::noise::perlin;
use engine_core_mesh::v::*;
use engine_core_trace::Camera;

pub const FAST: f32 = 8.0;
const TALL: f32 = 1.0 / 14_000.0;

pub struct Snap {
    h: Vec<i16>,
    v: Vec<[i8; 2]>,
    foam: Vec<u8>,
}

pub struct Pool {
    pub n: [usize; 2],
    pub cell: f32,
    pub lo: [f32; 2],
    pub level: f32,
    pub fps: f32,
    pub chop: f32,
    pub swell: [f32; 3],
    pub seed: u32,
    pub grid: [usize; 2],
    pub look: engine_core_trace::mat::Pool,
    pub absorb: V3,
    pub frames: Vec<Snap>,
    pub lanes: Vec<Vec<f32>>,
}

#[derive(Clone, Copy)]
pub struct Wet {
    pub y: f32,
    pub v: [f32; 2],
    pub foam: f32,
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn two(a: f32, b: f32) -> f32 {
    let q = |x: f32| (x.clamp(0.0, 1.0) * 4095.0).round();
    q(a) * 4096.0 + q(b)
}

pub fn uneven(a: f32, b: f32) -> f32 {
    (a.clamp(0.0, 1.0) * 255.0).round() * 65536.0 + (b.clamp(0.0, 1.0) * 65535.0).round()
}

fn calm(eta: &mut [f32], nx: usize, nz: usize) {
    let mut soft: Vec<f32> = eta.iter().map(|x| if x.is_nan() { 0.0 } else { *x }).collect();
    let mut full: Vec<f32> = eta.iter().map(|x| if x.is_nan() { 0.0 } else { 1.0 }).collect();
    const R: usize = 6;
    for f in [&mut soft, &mut full] {
        for (n, m, a, b) in [(nz, nx, nx, 1), (nx, nz, 1, nx)] {
            for i in 0..n {
                let line: Vec<f32> = (0..m).map(|k| f[i * a + k * b]).collect();
                let mut sum = line.iter().take(R).sum::<f32>();
                for k in 0..m {
                    sum += if k + R < m { line[k + R] } else { 0.0 } - if k > R { line[k - R - 1] } else { 0.0 };
                    f[i * a + k * b] = sum;
                }
            }
        }
    }
    for (c, e) in eta.iter_mut().enumerate().filter(|(_, e)| !e.is_nan()) {
        let top = soft[c] / full[c].max(1.0) + 0.035;
        if *e > top {
            *e = top + (*e - top) * 0.22;
        }
    }
}

pub const ACROSS: f32 = 24.0;
const THIN: usize = 6;

pub fn lanes(frames: &[Snap], n: [usize; 2], cell: f32, pace: f32) -> Vec<Vec<f32>> {
    let [nx, nz] = n;
    let many = frames.len().div_ceil(THIN) + 1;
    let raw: Vec<Vec<f32>> = rows(many as u32, &|m| {
        let mid = m as usize * THIN;
        let l = &frames[mid.saturating_sub(10).min(frames.len() - 1)..(mid + 11).min(frames.len())];
        let k = FAST / 127.0 / l.len() as f32 * cell / pace.max(0.2);
        let v = |c: usize, d: usize| l.iter().map(|s| s.v[c][d] as f32).sum::<f32>() * k;
        let (mut out, mut edge) = (vec![0f32; nx * nz], 0f32);
        for j in 0..nz {
            edge -= v(j * nx, 0);
            let mut sum = edge;
            for i in 0..nx {
                sum += v(j * nx + i, 1);
                out[j * nx + i] = sum;
            }
        }
        for step in [1, nx] {
            for _ in 0..3 {
                let was = out.clone();
                (step..nx * nz - step).for_each(|c| out[c] = (was[c - step] + 2.0 * was[c] + was[c + step]) * 0.25);
            }
        }
        out
    });
    raw
}

impl Snap {
    pub fn of(f: &Flow) -> Snap {
        let (nx, nz) = (f.n[0], f.n[1]);
        let mut eta: Vec<f32> = f.h.iter().zip(f.bed.iter()).map(|(h, b)| if *h > 0.012 { h + b } else { f32::NAN }).collect();
        for _ in 0..5 {
            let was = eta.clone();
            for j in 0..nz {
                for i in 0..nx {
                    let c = j * nx + i;
                    if !was[c].is_nan() {
                        continue;
                    }
                    let near = [(i > 0).then(|| c - 1), (i + 1 < nx).then(|| c + 1), (j > 0).then(|| c - nx), (j + 1 < nz).then(|| c + nx)];
                    let l: Vec<f32> = near.into_iter().flatten().map(|k| was[k]).filter(|x| !x.is_nan()).collect();
                    if !l.is_empty() {
                        eta[c] = l.iter().sum::<f32>() / l.len() as f32 - 0.004;
                    }
                }
            }
        }
        calm(&mut eta, nx, nz);
        let mid = |a: f32, b: f32| ((a + b) * 0.5 / FAST * 127.0).clamp(-127.0, 127.0) as i8;
        Snap {
            h: eta.iter().map(|x| if x.is_nan() { (-0.12 / TALL) as i16 } else { (x / TALL).clamp(-32000.0, 32000.0) as i16 }).collect(),
            v: (0..nx * nz).map(|c| { let (i, j) = (c % nx, c / nx); [mid(f.u[j * (nx + 1) + i], f.u[j * (nx + 1) + i + 1]), mid(f.w[c], f.w[c + nx])] }).collect(),
            foam: f.foam.iter().map(|x| (x.clamp(0.0, 1.0) * 255.0) as u8).collect(),
        }
    }

    pub fn put(&self, s: &mut impl Sink) {
        s.word(self.h.len() as u32);
        s.bytes(&self.h.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>());
        s.bytes(&self.v.iter().flat_map(|x| [x[0] as u8, x[1] as u8]).collect::<Vec<u8>>());
        s.bytes(&self.foam);
    }

    pub fn get(r: &mut In) -> Option<Snap> {
        let n = r.word()? as usize;
        let h = r.take(n * 2)?.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
        let v = r.take(n * 2)?.chunks_exact(2).map(|b| [b[0] as i8, b[1] as i8]).collect();
        Some(Snap { h, v, foam: r.take(n)?.to_vec() })
    }

    pub fn peak(&self) -> f32 {
        self.h.iter().map(|h| h.unsigned_abs()).max().unwrap_or(0) as f32 * TALL
    }

    pub fn bytes(&self) -> Vec<u8> {
        self.h.iter().flat_map(|x| x.to_le_bytes()).chain(self.foam.iter().copied()).collect()
    }
}

pub trait Water: Send + Sync {
    fn look(&self) -> (engine_core_trace::mat::Pool, V3);
    fn skin(&self, t: f32, cam: Option<(&Camera, f32)>) -> (Vec<[f32; 4]>, Vec<[f32; 4]>);
    fn settle(&self, _sc: &crate::scene::RScene, _own: &[usize]) {}
    fn mist(&self, _t: f32, _eye: V3) -> Vec<engine_core_trace::FogVol> {
        Vec::new()
    }
    fn plain(&self) -> Option<crate::stage::Obj> {
        None
    }
    fn level(&self) -> Option<f32> {
        None
    }
}

impl Water for Pool {
    fn look(&self) -> (engine_core_trace::mat::Pool, V3) {
        (self.look, self.absorb)
    }
    fn skin(&self, t: f32, cam: Option<(&Camera, f32)>) -> (Vec<[f32; 4]>, Vec<[f32; 4]>) {
        self.skin_at(t, cam)
    }
}

impl Pool {
    fn smooth_h(&self, f: &Snap, x: f32, z: f32) -> f32 {
        let (nx, nz) = (self.n[0] as i32, self.n[1] as i32);
        let (cx, cz) = ((x + 0.5).floor(), (z + 0.5).floor());
        let w = |t: f32| [0.5 * (0.5 - t) * (0.5 - t), 0.75 - t * t, 0.5 * (0.5 + t) * (0.5 + t)];
        let (wx, wz) = (w(x - cx), w(z - cz));
        let mut s = 0.0;
        for (b, kz) in wz.iter().enumerate() {
            let j = (cz as i32 + b as i32 - 1).clamp(0, nz - 1);
            for (a, kx) in wx.iter().enumerate() {
                let i = (cx as i32 + a as i32 - 1).clamp(0, nx - 1);
                s += f.h[(j * nx + i) as usize] as f32 * kx * kz;
            }
        }
        s * TALL
    }

    pub fn wet(&self, t: f32, x: f32, z: f32) -> Wet {
        let q = (t * self.fps).clamp(0.0, (self.frames.len() - 1) as f32);
        let i = (q as usize).min(self.frames.len() - 1);
        let (a, b, k) = (&self.frames[i], &self.frames[(i + 1).min(self.frames.len() - 1)], q - i as f32);
        let (gx, gz) = ((x - self.lo[0]) / self.cell, (z - self.lo[1]) / self.cell);
        let (cx, cz) = (gx.clamp(0.0, (self.n[0] - 1) as f32), gz.clamp(0.0, (self.n[1] - 1) as f32));
        let (i0, j0) = ((cx as usize).min(self.n[0] - 2), (cz as usize).min(self.n[1] - 2));
        let (fx, fz) = (cx - i0 as f32, cz - j0 as f32);
        let c = j0 * self.n[0] + i0;
        let at = |f: &dyn Fn(usize) -> f32| (f(c) * (1.0 - fx) + f(c + 1) * fx) * (1.0 - fz) + (f(c + self.n[0]) * (1.0 - fx) + f(c + self.n[0] + 1) * fx) * fz;
        let both = |f: &dyn Fn(&Snap, usize) -> f32| at(&|c| f(a, c) * (1.0 - k) + f(b, c) * k);
        let v = [0, 1].map(|d| both(&|s, c| s.v[c][d] as f32) / 127.0 * FAST);
        Wet { y: self.level + self.smooth_h(a, gx, gz) * (1.0 - k) + self.smooth_h(b, gx, gz) * k, v, foam: both(&|s, c| s.foam[c] as f32) / 255.0 }
    }

    fn lane(&self, t: f32, x: f32, z: f32) -> f32 {
        let q = (t * self.fps / THIN as f32).clamp(0.0, (self.lanes.len() - 1) as f32);
        let i = (q as usize).min(self.lanes.len() - 1);
        let (a, b, k) = (&self.lanes[i], &self.lanes[(i + 1).min(self.lanes.len() - 1)], q - i as f32);
        let (gx, gz) = (((x - self.lo[0]) / self.cell).clamp(0.0, (self.n[0] - 1) as f32), ((z - self.lo[1]) / self.cell).clamp(0.0, (self.n[1] - 1) as f32));
        let (i0, j0) = ((gx as usize).min(self.n[0] - 2), (gz as usize).min(self.n[1] - 2));
        let (fx, fz, c) = (gx - i0 as f32, gz - j0 as f32, j0 * self.n[0] + i0);
        let at = |f: &[f32]| (f[c] * (1.0 - fx) + f[c + 1] * fx) * (1.0 - fz) + (f[c + self.n[0]] * (1.0 - fx) + f[c + self.n[0] + 1] * fx) * fz;
        (at(a) * (1.0 - k) + at(b) * k) / ACROSS + 0.5
    }

    pub fn wild(&self, w: &Wet) -> f32 {
        let s = fm::sqrtf(w.v[0] * w.v[0] + w.v[1] * w.v[1]);
        (0.12 + 0.34 * smooth(0.2, 2.4, s) + 0.75 * w.foam.max(self.look.white * 0.6)).min(1.0)
    }

    fn swell_at(&self, t: f32, x: f32, z: f32) -> f32 {
        let [high, long, pace] = self.swell;
        if high <= 0.0 {
            return 0.0;
        }
        [(0.0f32, 1.0f32, 0.62f32), (1.1, 0.61, 0.3), (-0.8, 0.43, 0.16)].iter().enumerate().map(|(i, (turn, part, share))| {
            let k = 2.0 * fm::PIF / (long * part);
            let (s, c) = (fm::sinf(*turn + 0.7), fm::cosf(*turn + 0.7));
            let a = k * (x * c + z * s) - fm::sqrtf(9.81 * k) * pace * t + self.seed as f32 * 1.7 + i as f32 * 2.1;
            (fm::sinf(a) + 0.18 * fm::sinf(2.0 * a + 1.57)) * share
        }).sum::<f32>() * high
    }

    pub fn chop_at(&self, t: f32, x: f32, z: f32, w: &Wet, gap: f32) -> f32 {
        let swell = self.swell_at(t, x, z);
        if self.chop <= 0.0 {
            return swell;
        }
        let span = 1.5;
        let mut out = 0.0;
        let (p0, wild) = (t / span, self.wild(w));
        for k in 0..2 {
            let p = p0 + 0.5 * k as f32;
            let (cycle, f) = (p.floor(), p - p.floor());
            let weight = 1.0 - (2.0 * f - 1.0).abs();
            let back = (f - 0.5) * span * 0.62;
            let (qx, qz) = (x - w.v[0] * back + cycle * 3.17 + k as f32 * 11.3, z - w.v[1] * back - cycle * 2.31 + k as f32 * 5.9);
            let mut sum = 0.0;
            for (o, (wave, high)) in [(0.52f32, 1.0f32), (0.23, 0.52), (0.105, 0.26), (0.05, 0.12)].into_iter().enumerate() {
                let seen = smooth(1.6, 3.2, wave / gap.max(1e-4));
                if seen <= 0.0 {
                    break;
                }
                let r = 1.0 / wave;
                let n = perlin([qx * r, t * (0.9 + 0.5 * o as f32) + o as f32 * 7.7, qz * r], self.seed + 31 * o as u32);
                let sharp = 1.0 - fm::sqrtf(n * n * 5.8 + 0.012);
                sum += (sharp - 0.42) * high * seen;
            }
            out += sum * weight / fm::sqrtf(weight * weight + (1.0 - weight) * (1.0 - weight)).max(0.5);
        }
        swell + out * self.chop * 0.055 * wild
    }

    pub fn top(&self, t: f32, x: f32, z: f32) -> f32 {
        let w = self.wet(t, x, z);
        w.y + self.chop_at(t, x, z, &w, 0.02)
    }

    fn spots(&self, cam: Option<(&Camera, f32)>) -> Vec<([f32; 2], f32)> {
        let [gx, gz] = self.grid;
        let hi = [self.lo[0] + self.cell * (self.n[0] - 1) as f32, self.lo[1] + self.cell * (self.n[1] - 1) as f32];
        let size = [hi[0] - self.lo[0], hi[1] - self.lo[1]];
        let near = cam.filter(|(c, _)| (c.pos[1] - self.level).abs() < 1.3 && c.fwd[1].abs() < 0.8);
        let Some((c, aspect)) = near else {
            let gap = (size[0] / gx as f32).max(size[1] / gz as f32);
            return (0..=gz).flat_map(|j| (0..=gx).map(move |i| (i, j))).map(|(i, j)| ([self.lo[0] + size[0] * i as f32 / gx as f32, self.lo[1] + size[1] * j as f32 / gz as f32], gap)).collect();
        };
        let o = [c.pos[0].clamp(self.lo[0] + 0.01, hi[0] - 0.01), c.pos[2].clamp(self.lo[1] + 0.01, hi[1] - 0.01)];
        let head = fm::atan2f(c.fwd[0], c.fwd[2]);
        let half = (fm::atan2f(c.tan_half * aspect, 1.0) + 0.16).min(2.6);
        let turn = |i: usize| {
            let q = i as f32 / gx as f32;
            if q < 0.1 { -fm::PIF + (fm::PIF - half) * q / 0.1 } else if q > 0.9 { half + (fm::PIF - half) * (q - 0.9) / 0.1 } else { -half + 2.0 * half * (q - 0.1) / 0.8 }
        };
        let far = [(0, 0), (0, 1), (1, 0), (1, 1)].map(|(a, b)| { let (x, z) = (if a == 0 { self.lo[0] } else { hi[0] } - o[0], if b == 0 { self.lo[1] } else { hi[1] } - o[1]); fm::sqrtf(x * x + z * z) }).into_iter().fold(0f32, f32::max);
        let first = 0.012f32;
        let grow = (far / first).ln() / (gz - 1) as f32;
        let ways: Vec<([f32; 2], f32, f32)> = (0..=gx).map(|i| {
            let a = turn(i);
            let step = (turn((i + 1).min(gx)) - turn(i.max(1) - 1)) * 0.5;
            let d = [fm::sinf(a + head), fm::cosf(a + head)];
            let lim = |k: usize| if d[k] > 1e-6 { (hi[k] - o[k]) / d[k] } else if d[k] < -1e-6 { (self.lo[k] - o[k]) / d[k] } else { f32::MAX };
            (d, lim(0).min(lim(1)), step)
        }).collect();
        (0..=gz).flat_map(|j| {
            let r = if j == 0 { 0.0 } else { first * ((j - 1) as f32 * grow).exp() };
            ways.iter().map(move |(d, lim, step)| { let r = r.min(*lim); ([o[0] + d[0] * r, o[1] + d[1] * r], (r * step).max(r * grow).max(0.002)) })
        }).collect()
    }

    fn skin_at(&self, t: f32, cam: Option<(&Camera, f32)>) -> (Vec<[f32; 4]>, Vec<[f32; 4]>) {
        let spots = self.spots(cam);
        let wide = self.grid[0] + 1;
        let l = rows(self.grid[1] as u32 + 1, &|j| spots[j as usize * wide..(j as usize + 1) * wide].iter().map(|(p, gap)| {
            let w = self.wet(t, p[0], p[1]);
            let e = (gap * 0.6).clamp(0.004, 0.05);
            let y = |x: f32, z: f32| { let w = self.wet(t, x, z); w.y + self.chop_at(t, x, z, &w, *gap) };
            let h = w.y + self.chop_at(t, p[0], p[1], &w, *gap);
            let n = norm([h - y(p[0] + e, p[1]), e, h - y(p[0], p[1] + e)]);
            let speed = |k: usize| w.v[k] / FAST * 0.5 + 0.5;
            ([p[0], h, p[1], two(speed(0), speed(1))], [n[0], n[1], n[2], uneven(w.foam, self.lane(t, p[0], p[1]))])
        }).collect::<Vec<_>>());
        l.into_iter().flatten().unzip()
    }

    pub fn mesh(&self, mat: &str) -> engine_core_mesh::Mesh {
        let mut m = engine_core_mesh::Mesh::new();
        let k = m.mat(mat);
        let (p, n) = self.skin_at(0.0, None);
        for (a, b) in p.iter().zip(&n) {
            m.push([a[0], a[1], a[2]], [b[0], b[1], b[2]], [a[0], a[2]], [255; 4]);
        }
        let wide = self.grid[0] as u32 + 1;
        for j in 0..self.grid[1] as u32 {
            for i in 0..self.grid[0] as u32 {
                let a = j * wide + i;
                m.idx.extend([a, a + wide, a + 1, a + 1, a + wide, a + wide + 1]);
                m.tri_mat.extend([k, k]);
            }
        }
        m
    }
}
