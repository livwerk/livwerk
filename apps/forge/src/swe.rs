use crate::crew::Crew;
use engine_core_base::fm;
use engine_core_mesh::noise::perlin;
use engine_core_mesh::v::*;
use std::sync::Arc;

type Field = Arc<Vec<f32>>;

const G: f32 = 9.81;
const DRY: f32 = 0.004;

#[derive(Clone, Copy)]
pub struct Dot {
    pub p: V3,
    pub v: V3,
    pub r: f32,
}

#[derive(Clone)]
pub struct Flow {
    pub n: [usize; 2],
    pub cell: f32,
    pub lo: [f32; 2],
    pub goal: [f32; 2],
    pub rough: f32,
    pub fizz: f32,
    pub wake: f32,
    pub brim: f32,
    pub lift: f32,
    pub edge: f32,
    pub seed: u32,
    pub bed: Field,
    pub h: Field,
    pub u: Field,
    pub w: Field,
    pub foam: Field,
    sunk: Field,
    calm: Field,
    bank: Field,
    deep: f32,
    pub time: f32,
    pub kick: f32,
    crew: Arc<Crew>,
}

fn pick(f: &[f32], nx: usize, nz: usize, x: f32, z: f32) -> f32 {
    let (x, z) = (x.clamp(0.0, (nx - 1) as f32), z.clamp(0.0, (nz - 1) as f32));
    let (i, j) = ((x as usize).min(nx.saturating_sub(2)), (z as usize).min(nz.saturating_sub(2)));
    let (a, b) = (x - i as f32, z - j as f32);
    let k = j * nx + i;
    let (r, d) = (if nx > 1 { 1 } else { 0 }, if nz > 1 { nx } else { 0 });
    (f[k] * (1.0 - a) + f[k + r] * a) * (1.0 - b) + (f[k + d] * (1.0 - a) + f[k + d + r] * a) * b
}

const BANK: f32 = 40.0;

fn banks(bed: &[f32], nx: usize, nz: usize) -> Vec<f32> {
    let mut far: Vec<f32> = bed.iter().map(|b| if *b > -0.02 { 0.0 } else { BANK }).collect();
    for back in [false, true] {
        for q in 0..nx * nz {
            let c = if back { nx * nz - 1 - q } else { q };
            let (i, j) = (c % nx, c / nx);
            let near = if back { [(i + 1 < nx).then(|| c + 1), (j + 1 < nz).then(|| c + nx)] } else { [(i > 0).then(|| c - 1), (j > 0).then(|| c - nx)] };
            far[c] = near.into_iter().flatten().fold(far[c], |m, k| m.min(far[k] + 1.0));
        }
    }
    far
}

impl Flow {
    pub fn new(n: [usize; 2], cell: f32, lo: [f32; 2], bed: Vec<f32>, goal: [f32; 2], rough: f32, fizz: f32, seed: u32) -> Flow {
        let h: Vec<f32> = bed.iter().map(|b| (-b).max(0.0)).collect();
        let wet: Vec<f32> = h.iter().copied().filter(|x| *x > DRY).collect();
        let deep = (wet.iter().sum::<f32>() / wet.len().max(1) as f32).max(0.05);
        let (nx, nz) = (n[0], n[1]);
        let zero = Arc::new(vec![0f32; nx * nz]);
        let bank = Arc::new(banks(&bed, nx, nz));
        let mut f = Flow { n, cell, lo, goal, rough, fizz, wake: 1.0, brim: 1.0, lift: 0.7, edge: 20.0, seed, bed: Arc::new(bed), h: Arc::new(h), u: zero.clone(), w: zero.clone(), foam: zero.clone(), calm: zero.clone(), bank, sunk: zero, deep, time: 0.0, kick: 0.0, crew: Arc::new(Crew::new()) };
        f.u = Arc::new((0..nz * (nx + 1)).map(|k| { let (i, j) = ((k % (nx + 1)) as isize, (k / (nx + 1)) as isize); goal[0] * f.open(i - 1, j, i, j) }).collect());
        f.w = Arc::new((0..nx * (nz + 1)).map(|k| { let (i, j) = ((k % nx) as isize, (k / nx) as isize); goal[1] * f.open(i, j - 1, i, j) }).collect());
        f
    }

    fn at(&self, i: isize, j: isize) -> usize {
        j.clamp(0, self.n[1] as isize - 1) as usize * self.n[0] + i.clamp(0, self.n[0] as isize - 1) as usize
    }

    fn open(&self, i: isize, j: isize, i2: isize, j2: isize) -> f32 {
        let d = self.h[self.at(i, j)].min(self.h[self.at(i2, j2)]);
        if d < DRY * 2.0 { 0.0 } else { fm::sqrtf((d / self.deep).clamp(0.05, 1.6)) }
    }

    pub fn speed(&self) -> f32 {
        let most = |l: &[f32]| l.iter().fold(0f32, |m, x| m.max(x.abs()));
        most(&self.u).max(most(&self.w))
    }

    pub fn substep(&self) -> f32 {
        let c = fm::sqrtf(G * self.h.iter().fold(0f32, |m, x| m.max(*x)));
        (0.45 * self.cell / (c + self.speed()).max(0.5)).min(1.0 / 60.0)
    }

    fn carried(&self, dt: f32, j: usize, u: &mut Vec<f32>, w: &mut Vec<f32>, foam: &mut Vec<f32>) {
        let (nx, nz, k) = (self.n[0], self.n[1], dt / self.cell);
        let vel = |x: f32, z: f32| [pick(&self.u, nx + 1, nz, x + 0.5, z), pick(&self.w, nx, nz + 1, x, z + 0.5)];
        let trace = |f: &[f32], fx: usize, fz: usize, ox: f32, oz: f32, x: f32, z: f32| {
            let v = vel(x, z);
            let m = vel(x - v[0] * k * 0.5, z - v[1] * k * 0.5);
            let (bx, bz) = (x - m[0] * k, z - m[1] * k);
            let a = pick(f, fx, fz, bx + ox, bz + oz);
            let back = pick(f, fx, fz, bx + m[0] * k + ox, bz + m[1] * k + oz);
            let (fw, own) = (pick(f, fx, fz, x + ox, z + oz), back);
            let (i, j) = (((bx + ox).max(0.0) as usize).min(fx - 1), ((bz + oz).max(0.0) as usize).min(fz - 1));
            let near = [j * fx + i, j * fx + (i + 1).min(fx - 1), (j + 1).min(fz - 1) * fx + i, (j + 1).min(fz - 1) * fx + (i + 1).min(fx - 1)].map(|k| f[k]);
            let (lo, hi) = near.iter().fold((f32::MAX, f32::MIN), |(l, h), x| (l.min(*x), h.max(*x)));
            (a + (fw - own) * 0.5).clamp(lo, hi)
        };
        let churn = |x: f32, z: f32, s: u32| perlin([(self.lo[0] + x * self.cell) * 2.6 - self.goal[0] * self.time * 1.3, self.time * 1.7, (self.lo[1] + z * self.cell) * 2.6 - self.goal[1] * self.time * 1.3], self.seed + s) * self.rough * 2.4 * self.kick;
        let (z, ji) = (j as f32, j as isize);
        let fade = (-dt / 1.9).exp();
        if j < nz {
            u.extend((0..=nx).map(|i| {
                let (x, i) = (i as f32 - 0.5, i as isize);
                let o = self.open(i - 1, ji, i, ji);
                if o == 0.0 { 0.0 } else { let v = trace(&self.u, nx + 1, nz, 0.5, 0.0, x, z); v + (self.goal[0] * o - v) * (0.7 * dt) + if self.kick > 0.0 { churn(x, z, 0) * o } else { 0.0 } }
            }));
            foam.extend((0..nx).map(|i| trace(&self.foam, nx, nz, 0.0, 0.0, i as f32, z) * fade));
        }
        w.extend((0..nx).map(|i| {
            let (x, i) = (i as f32, i as isize);
            let o = self.open(i, ji - 1, i, ji);
            if o == 0.0 { 0.0 } else { let v = trace(&self.w, nx, nz + 1, 0.0, 0.5, x, z - 0.5); v + (self.goal[1] * o - v) * (0.7 * dt) + if self.kick > 0.0 { churn(x, z, 7) * o } else { 0.0 } }
        }));
    }

    fn filled(&self, dt: f32, j: usize, out: &mut Vec<f32>) {
        let (nx, nz, k) = (self.n[0], self.n[1], dt / self.cell);
        let hx = |i: usize, j: usize| { let v = self.u[j * (nx + 1) + i]; v * self.h[self.at(if v > 0.0 { i as isize - 1 } else { i as isize }, j as isize)] };
        let hz = |i: usize, j: usize| { let v = self.w[j * nx + i]; v * self.h[self.at(i as isize, if v > 0.0 { j as isize - 1 } else { j as isize })] };
        let rim = 0.5 / self.cell;
        out.extend((0..nx).map(|i| {
            let c = j * nx + i;
            let next = (self.h[c] - k * (hx(i + 1, j) - hx(i, j) + hz(i, j + 1) - hz(i, j))).max(0.0);
            let rest = (-self.bed[c]).max(0.0);
            let next = next + (rest - next) * (0.35 * dt) - (next - rest - 0.1 * rest - 0.02).max(0.0) * (14.0 * dt).min(1.0);
            let edge = [i, nx - 1 - i, j, nz - 1 - j].into_iter().min().unwrap_or(0) as f32;
            if edge < rim { next + (rest - next) * (1.0 - edge / rim) * (8.0 * dt).min(1.0) } else { next }
        }));
    }

    fn driven(&self, dt: f32, j: usize, u: &mut Vec<f32>, w: &mut Vec<f32>, foam: &mut Vec<f32>) {
        let (nx, nz, k) = (self.n[0], self.n[1], dt / self.cell);
        let eta = |c: usize| self.h[c] + self.bed[c];
        let cap = 0.45 / k;
        let face = |a: usize, b: usize, v: f32| {
            let (ea, eb) = (eta(a), eta(b));
            if self.h[a] < DRY && self.bed[a] > eb - DRY || self.h[b] < DRY && self.bed[b] > ea - DRY || self.h[a] < DRY && self.h[b] < DRY { 0.0 } else { (v - G * k * (eb - ea).clamp(-0.25, 0.25)).clamp(-cap, cap) }
        };
        let ji = j as isize;
        if j < nz {
            u.extend((0..=nx).map(|i| face(self.at(i as isize - 1, ji), self.at(i as isize, ji), self.u[j * (nx + 1) + i])));
            foam.extend((0..nx).map(|i| (self.foam[j * nx + i] + self.boil(i, j) * dt).clamp(0.0, 1.25)));
        }
        w.extend((0..nx).map(|i| face(self.at(i as isize, ji - 1), self.at(i as isize, ji), self.w[j * nx + i])));
    }

    fn sweep(&mut self, dt: f32, f: fn(&Flow, f32, usize, &mut Vec<f32>, &mut Vec<f32>, &mut Vec<f32>)) {
        let me = Arc::new(self.clone());
        let l = self.crew.bands(self.n[1] + 1, move |r| {
            let mut o = (Vec::new(), Vec::new(), Vec::new());
            r.for_each(|j| f(&me, dt, j, &mut o.0, &mut o.1, &mut o.2));
            o
        });
        let (mut u, mut w, mut foam) = (Vec::with_capacity(self.u.len()), Vec::with_capacity(self.w.len()), Vec::with_capacity(self.foam.len()));
        for o in l {
            u.extend(o.0);
            w.extend(o.1);
            foam.extend(o.2);
        }
        (self.u, self.w, self.foam) = (Arc::new(u), Arc::new(w), Arc::new(foam));
    }

    pub fn step(&mut self, dt: f32, ride: f32, dots: &[Dot]) {
        if ride > 0.0 {
            self.sweep(ride, Flow::carried);
            self.push(ride, dots);
        }
        let me = Arc::new(self.clone());
        self.h = Arc::new(self.crew.bands(self.n[1], move |r| {
            let mut out = Vec::new();
            r.for_each(|j| me.filled(dt, j, &mut out));
            out
        }).concat());
        self.sweep(dt, Flow::driven);
        self.time += dt;
    }

    pub fn boil(&self, i: usize, j: usize) -> f32 {
        let nx = self.n[0];
        let c = j * nx + i;
        if self.h[c] < DRY * 2.0 {
            return 0.0;
        }
        let (a, b) = (i as isize, j as isize);
        let near = [self.at(a - 1, b), self.at(a + 1, b), self.at(a, b - 1), self.at(a, b + 1)];
        let eta = |c: usize| if self.h[c] < DRY { self.bed[c].min(0.05) } else { self.h[c] + self.bed[c] };
        let slope = [(eta(near[1]) - eta(near[0])), (eta(near[3]) - eta(near[2]))].map(|x| x / (2.0 * self.cell));
        let steep = fm::sqrtf(slope[0] * slope[0] + slope[1] * slope[1]);
        let (ul, ur, wd, wu) = (self.u[j * (nx + 1) + i], self.u[j * (nx + 1) + i + 1], self.w[c], self.w[c + nx]);
        let squeeze = -(ur - ul + wu - wd) / self.cell;
        let fast = fm::sqrtf((ul + ur) * (ul + ur) + (wd + wu) * (wd + wu)) * 0.5;
        let shore = near.iter().filter(|c| self.h[**c] < DRY * 2.0).count() as f32;
        let thin = 1.0 - (self.h[c] / (0.12 * self.brim.max(1.0).min(3.0))).min(1.0);
        let own = 1.0 - self.calm[c] * (1.0 - self.wake.min(1.0));
        let part = perlin([(self.lo[0] + i as f32 * self.cell) * 2.3, self.time * 0.35, (self.lo[1] + j as f32 * self.cell) * 2.3], self.seed + 19);
        let broken = ((part + 0.12 + if self.edge < 12.0 { 0.5 * perlin([(self.lo[0] + i as f32 * self.cell) * 7.0, self.time * 0.5, (self.lo[1] + j as f32 * self.cell) * 7.0], self.seed + 23) - 0.06 } else { 0.0 }) * 4.0).clamp(0.0, 1.0);
        (((steep - 0.2).max(0.0) * 6.0 + (squeeze - 1.4).max(0.0) * 0.8) * own + (shore * (fast - 0.15).max(0.0) * 3.4 + thin * fast * 2.2) * broken * self.brim + (1.0 - self.bank[c] / self.edge).max(0.0) * (self.brim - 1.0).max(0.0) * (0.2 + 0.9 * broken) * (1.0 + 6.0 * fast)) * self.fizz
    }

    fn push(&mut self, dt: f32, dots: &[Dot]) {
        if dots.is_empty() {
            return;
        }
        let (nx, nz) = (self.n[0], self.n[1]);
        let (h, u, w, foam) = (Arc::make_mut(&mut self.h), Arc::make_mut(&mut self.u), Arc::make_mut(&mut self.w), Arc::make_mut(&mut self.foam));
        let (mut now, mut calm) = (vec![0f32; nx * nz], vec![0f32; nx * nz]);
        for d in dots {
            let (cx, cz) = ((d.p[0] - self.lo[0]) / self.cell, (d.p[2] - self.lo[1]) / self.cell);
            let r = (d.r / self.cell).max(1.0);
            let wide = r * 3.5;
            for j in (cz - wide).max(0.0) as usize..=((cz + wide).max(0.0) as usize).min(nz - 1) {
                for i in (cx - wide).max(0.0) as usize..=((cx + wide).max(0.0) as usize).min(nx - 1) {
                    let q = fm::sqrtf((i as f32 - cx).powi(2) + (j as f32 - cz).powi(2));
                    let c = j * nx + i;
                    calm[c] = calm[c].max(((wide - q) / r).clamp(0.0, 1.0));
                }
            }
            for j in (cz - r).max(0.0) as usize..=((cz + r).max(0.0) as usize).min(nz - 1) {
                for i in (cx - r).max(0.0) as usize..=((cx + r).max(0.0) as usize).min(nx - 1) {
                    let q = ((i as f32 - cx).powi(2) + (j as f32 - cz).powi(2)) / (r * r);
                    let c = j * nx + i;
                    if q >= 1.0 || h[c] < DRY {
                        continue;
                    }
                    let top = h[c] + self.bed[c];
                    let under = (top - (d.p[1] - d.r)).clamp(0.0, d.r * 2.0) * (1.0 - q);
                    if under <= 0.0 {
                        continue;
                    }
                    now[c] = now[c].max(under * self.lift);
                    let k = (9.0 * dt * under / d.r * (self.lift / 0.7)).min(1.0);
                    let (a, b) = (j * (nx + 1) + i, c);
                    let (dx, dz) = (d.v[0] - u[a], d.v[2] - w[b]);
                    u[a] += dx * k;
                    w[b] += dz * k;
                    let touch = (1.0 - (top - d.p[1]).abs() / (d.r * 1.6)).max(0.0);
                    foam[c] = (foam[c] + (fm::sqrtf(dx * dx + dz * dz + d.v[1] * d.v[1]) * touch * 1.5 * dt) * self.fizz * self.wake).min(1.25);
                }
            }
        }
        for c in 0..nx * nz {
            if now[c] != self.sunk[c] {
                h[c] = (h[c] + (now[c] - self.sunk[c]) * 0.85).max(0.0);
            }
        }
        self.sunk = Arc::new(now);
        self.calm = Arc::new(calm);
    }
}
