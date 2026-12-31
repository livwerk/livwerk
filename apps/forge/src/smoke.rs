use engine_core_base::fm;
use engine_core_mesh::noise::{hash3, perlin};
use engine_core_mesh::v::*;

#[derive(Clone, Copy)]
pub struct Emit {
    pub r: f32,
    pub smoke: f32,
    pub fire: f32,
    pub from: f32,
    pub to: f32,
    pub seed: u32,
}

pub struct Grid {
    pub n: [usize; 3],
    pub h: f32,
    pub lo: V3,
    vel: Vec<V3>,
    pub soot: Vec<f32>,
    pub heat: Vec<f32>,
    p: Vec<f32>,
    pub cool: f32,
    pub lift: f32,
    pub curl: f32,
}

fn each<T: Send>(n: usize, f: &(dyn Fn(usize) -> Vec<T> + Sync)) -> Vec<T> {
    engine_core_trace::par::rows(n as u32, 0, &|z| f(z as usize)).into_iter().flatten().collect()
}

impl Grid {
    pub fn new(lo: V3, size: V3, h: f32) -> Grid {
        let n = size.map(|s| ((s / h).round() as usize).clamp(8, 160));
        let k = n[0] * n[1] * n[2];
        Grid { n, h, lo, vel: vec![[0.0; 3]; k], soot: vec![0.0; k], heat: vec![0.0; k], p: vec![0.0; k], cool: 0.9, lift: 10.0, curl: 0.85 }
    }

    fn at(&self, x: usize, y: usize, z: usize) -> usize {
        (z * self.n[1] + y) * self.n[0] + x
    }

    fn spot(&self, q: V3) -> ([usize; 3], V3) {
        let mut c = [0usize; 3];
        let mut f = [0f32; 3];
        for k in 0..3 {
            let x = q[k].clamp(0.0, self.n[k] as f32 - 1.001);
            c[k] = x as usize;
            f[k] = x - c[k] as f32;
        }
        (c, f)
    }

    fn eight(&self, q: V3) -> [(usize, f32); 8] {
        let (c, f) = self.spot(q);
        core::array::from_fn(|k| {
            let (i, j, l) = (k & 1, k >> 1 & 1, k >> 2);
            let w = (if i == 1 { f[0] } else { 1.0 - f[0] }) * (if j == 1 { f[1] } else { 1.0 - f[1] }) * (if l == 1 { f[2] } else { 1.0 - f[2] });
            (self.at(c[0] + i, c[1] + j, c[2] + l), w)
        })
    }

    fn num(&self, a: &[f32], q: V3) -> f32 {
        self.eight(q).iter().map(|(i, w)| a[*i] * w).sum()
    }

    fn flow(&self, a: &[V3], q: V3) -> V3 {
        self.eight(q).iter().fold([0.0; 3], |s, (i, w)| madd(s, a[*i], *w))
    }

    fn cells<T: Send>(&self, f: &(dyn Fn(usize, usize, usize, usize) -> T + Sync)) -> Vec<T> {
        let n = self.n;
        each(n[2], &|z| (0..n[1]).flat_map(|y| (0..n[0]).map(move |x| (x, y))).map(|(x, y)| f(x, y, z, self.at(x, y, z))).collect())
    }

    fn carry(&self, a: &[f32], dt: f32) -> Vec<f32> {
        let k = dt / self.h;
        let fore = self.cells(&|x, y, z, i| self.num(a, madd([x as f32, y as f32, z as f32], self.vel[i], -k)));
        self.cells(&|x, y, z, i| {
            let p = [x as f32, y as f32, z as f32];
            let from = madd(p, self.vel[i], -k);
            let back = self.num(&fore, madd(p, self.vel[i], k));
            let (lo, hi) = self.eight(from).iter().fold((f32::MAX, f32::MIN), |(l, h), (j, _)| (l.min(a[*j]), h.max(a[*j])));
            (fore[i] + 0.5 * (a[i] - back)).clamp(lo, hi)
        })
    }

    pub fn step(&mut self, dt: f32, t: f32, at: &[(V3, V3, &Emit)], wind: V3) {
        let n = self.n;
        for (p, v, e) in at {
            if t < e.from || t > e.to {
                continue;
            }
            let c = mul(sub(*p, self.lo), 1.0 / self.h);
            let r = (e.r / self.h).max(1.2);
            let span = |k: usize| ((c[k] - r - 1.0).max(0.0) as usize, ((c[k] + r + 2.0).max(0.0) as usize).min(n[k]));
            let flick = 0.75 + 0.5 * perlin([t * 5.0, e.seed as f32 * 3.7, 0.3], 11);
            for z in span(2).0..span(2).1 {
                for y in span(1).0..span(1).1 {
                    for x in span(0).0..span(0).1 {
                        let q = sub([x as f32, y as f32, z as f32], c);
                        let l = len([q[0], q[1] * 1.6, q[2]]) / r;
                        let lump = 0.7 + 0.9 * perlin([x as f32 * 0.31, y as f32 * 0.31 - t * 6.0, z as f32 * 0.31 + t * 2.0], e.seed);
                        let k = ((1.0 - l) * 2.5).clamp(0.0, 1.0) * lump.max(0.0);
                        if k <= 0.0 {
                            continue;
                        }
                        let i = self.at(x, y, z);
                        self.heat[i] = self.heat[i].max(e.fire * k * flick);
                        self.soot[i] = self.soot[i].max(e.smoke * k);
                        self.vel[i] = lerp(self.vel[i], add(*v, [0.0, e.r * 2.0, 0.0]), 0.3 * k);
                    }
                }
            }
        }
        let spin: Vec<V3> = self.cells(&|x, y, z, _| {
            let g = |a: usize, b: usize, c: usize| self.vel[self.at(a.min(n[0] - 1), b.min(n[1] - 1), c.min(n[2] - 1))];
            let d = |p: V3, m: V3| mul(sub(p, m), 0.5 / self.h);
            let dx = d(g(x + 1, y, z), g(x.max(1) - 1, y, z));
            let dy = d(g(x, y + 1, z), g(x, y.max(1) - 1, z));
            let dz = d(g(x, y, z + 1), g(x, y, z.max(1) - 1));
            [dy[2] - dz[1], dz[0] - dx[2], dx[1] - dy[0]]
        });
        let size: Vec<f32> = spin.iter().map(|w| len(*w)).collect();
        self.vel = self.cells(&|x, y, z, i| {
            let g = |a: usize, b: usize, c: usize| size[self.at(a.min(n[0] - 1), b.min(n[1] - 1), c.min(n[2] - 1))];
            let up = norm_or([g(x + 1, y, z) - g(x.max(1) - 1, y, z), g(x, y + 1, z) - g(x, y.max(1) - 1, z), g(x, y, z + 1) - g(x, y, z.max(1) - 1)], [0.0; 3]);
            let curl = mul(cross(up, spin[i]), self.h * self.curl);
            let lift = self.lift * self.heat[i].min(1.6) + 1.1 * self.soot[i].min(1.5);
            let v = madd(self.vel[i], add(curl, [0.0, lift, 0.0]), dt);
            let v = lerp(v, wind, (0.35 * dt).min(1.0));
            let l = len(v);
            let most = 0.9 * self.h / dt * 4.0;
            if l > most { mul(v, most / l) } else { v }
        });
        let k = dt / self.h;
        self.vel = self.cells(&|x, y, z, i| {
            let v = self.flow(&self.vel, madd([x as f32, y as f32, z as f32], self.vel[i], -k));
            if y == 0 { [v[0], v[1].max(0.0), v[2]] } else { v }
        });
        self.squeeze();
        let (soot, heat) = (self.carry(&self.soot, dt), self.carry(&self.heat, dt));
        let edge = |x: usize, y: usize, z: usize| {
            let m = [x, n[0] - 1 - x, n[1] - 1 - y, z, n[2] - 1 - z].into_iter().min().unwrap_or(9) as f32;
            (m / 4.0).min(1.0)
        };
        let next = self.cells(&|x, y, z, i| {
            let e = edge(x, y, z);
            let keep = 1.0 - (1.0 - e) * (dt * 14.0).min(1.0);
            let q = heat[i];
            let cool = q - dt * self.cool * (0.55 + 1.3 * q * q);
            ((soot[i] * (1.0 - 0.16 * dt)) * keep, cool.max(0.0) * keep)
        });
        (self.soot, self.heat) = next.into_iter().unzip();
    }

    fn squeeze(&mut self) {
        let n = self.n;
        let v = &self.vel;
        let div = self.cells(&|x, y, z, i| {
            let s = |a: usize, b: usize, c: usize, k: usize| v[self.at(a, b, c)][k];
            let r = if x + 1 < n[0] { s(x + 1, y, z, 0) } else { v[i][0] } - if x > 0 { s(x - 1, y, z, 0) } else { v[i][0] };
            let u = if y + 1 < n[1] { s(x, y + 1, z, 1) } else { v[i][1] } - if y > 0 { s(x, y - 1, z, 1) } else { 0.0 };
            let f = if z + 1 < n[2] { s(x, y, z + 1, 2) } else { v[i][2] } - if z > 0 { s(x, y, z - 1, 2) } else { v[i][2] };
            (r + u + f) * 0.5
        });
        let mut p = std::mem::take(&mut self.p);
        let (dy, dz) = (n[0], n[0] * n[1]);
        for _ in 0..14 {
            for z in 0..n[2] {
                for y in 0..n[1] {
                    let row = (z * n[1] + y) * n[0];
                    for x in 0..n[0] {
                        let i = row + x;
                        let mut sum = 0f32;
                        if x > 0 { sum += p[i - 1]; }
                        if x + 1 < n[0] { sum += p[i + 1]; }
                        sum += if y > 0 { p[i - dy] } else { p[i] };
                        if y + 1 < n[1] { sum += p[i + dy]; }
                        if z > 0 { sum += p[i - dz]; }
                        if z + 1 < n[2] { sum += p[i + dz]; }
                        p[i] += ((sum - div[i]) / 6.0 - p[i]) * 1.7;
                    }
                }
            }
        }
        self.vel = self.cells(&|x, y, z, i| {
            let q = |a: usize, b: usize, c: usize| p[self.at(a, b, c)];
            let g = [
                (if x + 1 < n[0] { q(x + 1, y, z) } else { 0.0 }) - (if x > 0 { q(x - 1, y, z) } else { 0.0 }),
                (if y + 1 < n[1] { q(x, y + 1, z) } else { 0.0 }) - (if y > 0 { q(x, y - 1, z) } else { p[i] }),
                (if z + 1 < n[2] { q(x, y, z + 1) } else { 0.0 }) - (if z > 0 { q(x, y, z - 1) } else { 0.0 }),
            ];
            madd(self.vel[i], g, -0.5)
        });
        self.p = p;
    }

    pub fn pack(&self) -> Vec<u8> {
        let q = |x: f32| (fm::sqrtf((x * 0.5).clamp(0.0, 1.0)) * 255.0 + 0.5) as u8;
        let raw: Vec<u8> = self.soot.iter().map(|x| q(*x)).chain(self.heat.iter().map(|x| q(*x))).collect();
        miniz_oxide::deflate::compress_to_vec(&raw, 2)
    }
}

pub fn unpack(b: &[u8]) -> Vec<f32> {
    miniz_oxide::inflate::decompress_to_vec(b).unwrap_or_default().into_iter().map(|x| { let v = x as f32 / 255.0; v * v * 2.0 }).collect()
}

pub fn dither(x: u32, y: u32, k: u32) -> f32 {
    (hash3(x as i32, y as i32, k as i32, 41) & 0xffff) as f32 / 65535.0
}
