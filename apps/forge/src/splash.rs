use crate::reel_cast::Cast;
use crate::spray::Drop;
use crate::swe::{Dot, Flow};
use engine_core_mesh::noise::Rng;
use engine_core_mesh::v::*;

const PICKS: usize = 520;
const CORE: usize = 40;

pub struct Body {
    who: usize,
    picks: Vec<u32>,
    share: f32,
    r: f32,
}

impl Body {
    pub fn new(c: &Cast, who: usize, seed: u32) -> Body {
        let (a, n) = c.sc.spans[who];
        let tris = &c.sc.soup.pos[a as usize..(a + n) as usize];
        let mut sum = Vec::with_capacity(tris.len());
        let mut all = 0f32;
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for t in tris {
            all += len(cross(sub(t[1], t[0]), sub(t[2], t[0]))) * 0.5;
            sum.push(all);
            t.iter().for_each(|p| (lo, hi) = (vmin(lo, *p), vmax(hi, *p)));
        }
        let mut r = Rng::new(seed as u64 * 7919 + who as u64);
        let picks = (0..PICKS).map(|_| { let x = r.f32() * all; sum.partition_point(|s| *s < x).min(tris.len().saturating_sub(1)) as u32 }).collect();
        let mut e = sub(hi, lo);
        e.sort_by(f32::total_cmp);
        Body { who, picks, share: all / PICKS as f32, r: (e[1] * 0.42).max(e[0] * 0.5).max(0.01) }
    }

    pub fn trace(&self, c: &Cast, t: f32) -> Vec<V3> {
        c.sampled(self.who, &self.picks[..12.min(self.picks.len())], t).into_iter().map(|x| x.0).collect()
    }
}

pub struct Splash {
    pub drops: Vec<Drop>,
    rng: Rng,
    much: f32,
    level: f32,
    last: Vec<Vec<(V3, V3)>>,
    wet: Vec<Vec<f32>>,
    fell: Vec<(f32, f32, f32, f32)>,
}

impl Splash {
    pub fn new(much: f32, level: f32, seed: u32) -> Splash {
        Splash { drops: Vec::new(), rng: Rng::new(seed as u64 + 991), much, level, last: Vec::new(), wet: Vec::new(), fell: Vec::new() }
    }

    fn many(&mut self, x: f32) -> usize {
        x as usize + (self.rng.f32() < x.fract()) as usize
    }

    fn mess(&mut self, k: f32) -> V3 {
        let d = self.rng.dir();
        mul(d, k * self.rng.f32())
    }

    fn size(&mut self, lo: f32, hi: f32) -> f32 {
        let x = self.rng.f32();
        lo * (hi / lo).powf(x * x)
    }

    fn throw(&mut self, t: f32, p: V3, v: V3, r: f32, thread: f32) {
        let d = Drop::throw(t, p, v, r, thread, self.level - 0.01);
        let (q, _) = d.at(d.to);
        self.fell.push((d.to, q[0], q[2], r));
        self.drops.push(d);
    }

    pub fn frame(&mut self, c: &Cast, bodies: &[Body], f: &mut Flow, t: f32, dt: f32) -> Vec<Dot> {
        let now: Vec<Vec<(V3, V3)>> = crate::par::rows(bodies.len() as u32, &|b| { let b = &bodies[b as usize]; c.sampled(b.who, &b.picks, t) });
        let mut dots = Vec::new();
        let level = self.level;
        let top = |f: &Flow, p: V3| -> Option<f32> {
            let (i, j) = ((p[0] - f.lo[0]) / f.cell, (p[2] - f.lo[1]) / f.cell);
            if i < 1.0 || j < 1.0 || i > (f.n[0] - 2) as f32 || j > (f.n[1] - 2) as f32 {
                return None;
            }
            let k = j.round() as usize * f.n[0] + i.round() as usize;
            (f.h[k] > 0.01).then(|| level + f.h[k] + f.bed[k])
        };
        let mut jobs: Vec<(u8, V3, V3, V3, f32, V3)> = Vec::new();
        if self.last.is_empty() {
            self.last = now.clone();
            self.wet = now.iter().map(|l| l.iter().map(|(p, _)| if top(f, *p).is_some_and(|y| p[1] < y) { 1.0 } else { 0.0 }).collect()).collect();
        }
        for (b, l) in now.iter().enumerate() {
            let mid = mul(l.iter().fold([0.0; 3], |s, x| add(s, x.0)), 1.0 / l.len().max(1) as f32);
            for (i, (p, n)) in l.iter().enumerate() {
                let was = self.last[b][i].0;
                let v = mul(sub(*p, was), 1.0 / dt);
                if i < CORE {
                    dots.push(Dot { p: madd(*p, *n, -bodies[b].r * 0.8), v, r: bodies[b].r });
                }
                let Some(y) = top(f, *p) else { continue };
                let (a, z) = (was[1] - y, p[1] - y);
                let area = bodies[b].share;
                let wet = &mut self.wet[b][i];
                if z < 0.0 {
                    *wet = 1.0;
                }
                if a < 0.0 && z >= 0.0 && v[1] > 0.35 {
                    jobs.push((0, *p, *n, v, area, mid));
                } else if a > 0.0 && z <= 0.0 && v[1] < -0.35 {
                    jobs.push((1, *p, *n, v, area, mid));
                } else if z > 0.0 && *wet > 0.02 {
                    jobs.push((2, *p, *n, v, area * *wet, mid));
                    *wet *= (-dt / 0.42).exp();
                } else if z.abs() < 0.025 {
                    let (gx, gz) = (((p[0] - f.lo[0]) / f.cell) as usize, ((p[2] - f.lo[1]) / f.cell) as usize);
                    let u = [f.u[gz * (f.n[0] + 1) + gx], 0.0, f.w[gz * f.n[0] + gx]];
                    if len(sub(v, u)) > 0.9 {
                        jobs.push((3, *p, *n, sub(v, u), area, mid));
                    }
                }
            }
        }
        for (kind, p, n, v, area, mid) in jobs {
            let s = len(v);
            match kind {
                0 => {
                    let many = self.many(area * 5200.0 * s.min(4.0) * self.much);
                    for _ in 0..many {
                        let q = add(p, self.mess(0.012));
                        let m = self.mess(0.35 + 0.16 * s);
                        let keep = 0.35 + 0.6 * self.rng.f32();
                        let out = 0.1 + 0.35 * self.rng.f32();
                        let r = self.size(0.0011, 0.0062);
                        self.throw(t, madd(q, n, 0.004), add(add(mul(v, keep), mul(n, out)), m), r, 0.9);
                    }
                }
                1 => {
                    let many = self.many(area * 5600.0 * s.min(4.0) * self.much);
                    for _ in 0..many {
                        let away = norm_or([p[0] - mid[0], 0.0, p[2] - mid[2]], X);
                        let (h, u) = (s * (0.12 + 0.5 * self.rng.f32()), s * (0.25 + 0.62 * self.rng.f32()));
                        let d = self.rng.dir();
                        let r = self.size(0.0012, 0.0068);
                        self.throw(t, [p[0], p[1] + 0.012, p[2]], add(add(mul(away, h), [v[0] * 0.25, u, v[2] * 0.25]), mul(d, 0.35)), r, 0.7);
                    }
                }
                2 => {
                    let low = (0.25 - n[1]).clamp(0.0, 1.0);
                    let x = area * 4_200.0 * low * dt * 10.0 * self.much;
                    let many = self.many(x);
                    for _ in 0..many {
                        let d = self.rng.dir();
                        let r = self.size(0.0008, 0.0046);
                        self.throw(t, madd(p, n, 0.003), add(mul(v, 0.92), [d[0] * 0.09, -0.15 + d[1] * 0.08, d[2] * 0.09]), r, 1.1);
                    }
                }
                _ => {
                    let many = self.many(area * 340.0 * (s - 0.7) * dt * 60.0 * self.much);
                    for _ in 0..many {
                        let m = self.mess(0.5);
                        let r = self.size(0.0009, 0.0034);
                        let up = 0.25 + 0.3 * s * self.rng.f32();
                        self.throw(t, [p[0], p[1] + 0.01, p[2]], add(add(mul(n, 0.3), [v[0] * 0.2, up, v[2] * 0.2]), m), r, 0.5);
                    }
                }
            }
        }
        let tries = 90;
        for _ in 0..tries {
            let (i, j) = ((self.rng.f32() * f.n[0] as f32) as usize, (self.rng.f32() * f.n[1] as f32) as usize);
            let k = j.min(f.n[1] - 1) * f.n[0] + i.min(f.n[0] - 1);
            let hard = f.boil(k % f.n[0], k / f.n[0]) - 1.1;
            if hard <= 0.0 || f.h[k] < 0.02 {
                continue;
            }
            let x = hard.min(3.0) * 0.5 * self.much * (f.n[0] * f.n[1]) as f32 / tries as f32 * dt * f.cell * f.cell * 130.0;
            let many = self.many(x);
            for _ in 0..many {
                let d = self.rng.dir();
                let (gx, gz) = (k % f.n[0], k / f.n[0]);
                let v = [f.u[gz * (f.n[0] + 1) + gx], 0.0, f.w[k]];
                let up = 0.35 + 1.25 * self.rng.f32() * hard.min(1.6);
                let r = self.size(0.0009, 0.0045);
                let at = [f.lo[0] + (gx as f32 + self.rng.f32() - 0.5) * f.cell, self.level + f.h[k] + f.bed[k], f.lo[1] + (gz as f32 + self.rng.f32() - 0.5) * f.cell];
                self.throw(t, at, [v[0] * 0.6 + d[0] * 0.45, up, v[2] * 0.6 + d[2] * 0.45], r, 0.6);
            }
        }
        for (_, x, z, r) in self.fell.extract_if(.., |x| x.0 <= t) {
            let (i, j) = ((x - f.lo[0]) / f.cell, (z - f.lo[1]) / f.cell);
            if i >= 0.0 && j >= 0.0 && (i as usize) < f.n[0] && (j as usize) < f.n[1] {
                let k = j as usize * f.n[0] + i as usize;
                let much = (r / 0.003) * (r / 0.003) * 0.035 * f.fizz;
                let foam = std::sync::Arc::make_mut(&mut f.foam);
                foam[k] = (foam[k] + much).min(1.25);
            }
        }
        self.last = now;
        dots
    }
}
