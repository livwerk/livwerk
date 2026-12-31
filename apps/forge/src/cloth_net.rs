use engine_core_base::fm;
use engine_core_mesh::v::*;

pub struct Sheet {
    pub from: usize,
    pub h: usize,
    pub w: usize,
    pub du: f32,
    pub dv: f32,
    pub pull: V2,
    pub shear: f32,
    pub bend: V2,
    pub thick: f32,
    pub grip: f32,
    pub patch: Option<usize>,
}

pub struct Tie {
    pub a: u32,
    pub b: u32,
    pub rest: f32,
    pub push: f32,
    pub pull: f32,
    pub up: f32,
}

pub struct Rail {
    pub who: Vec<u32>,
    pub keys: Vec<(f32, Vec<V3>)>,
    pub hops: Vec<(f32, V3)>,
    pub from: f32,
    pub until: f32,
}

pub struct Net {
    pub p: [Vec<f32>; 3],
    pub was: [Vec<f32>; 3],
    pub v: [Vec<f32>; 3],
    pub w: Vec<f32>,
    pub kin: Vec<bool>,
    pub mass: Vec<f32>,
    pub stiff: Vec<f32>,
    pub slack: [Vec<f32>; 2],
    pub curl: [Vec<f32>; 2],
    pub curled: bool,
    pub sheets: Vec<Sheet>,
    pub ties: Vec<Tie>,
    pub rails: Vec<Rail>,
    pub flat: Vec<V2>,
    pub room: Vec<f32>,
    pub nap: Vec<f32>,
    pub down: Vec<u32>,
    pub patches: Vec<crate::cloth_patch::Patch>,
}

pub struct Run {
    pub dt: f32,
    pub damp: f32,
    pub calm: f32,
    pub rests: Vec<f32>,
    pub gravity: f32,
    pub gust: f32,
    pub gust_end: f32,
    pub ground: Option<f32>,
    pub most: f32,
}

impl Sheet {
    pub fn n(&self) -> usize {
        self.h * self.w
    }
    pub fn at(&self, j: usize, i: usize) -> usize {
        self.from + j * self.w + i
    }
    pub fn side(&self, name: &str) -> Vec<u32> {
        match name {
            "top" => (0..self.w).map(|i| self.at(0, i) as u32).collect(),
            "bottom" => (0..self.w).map(|i| self.at(self.h - 1, i) as u32).collect(),
            "left" => (0..self.h).map(|j| self.at(j, 0) as u32).collect(),
            _ => (0..self.h).map(|j| self.at(j, self.w - 1) as u32).collect(),
        }
    }
}

fn along(line: &[V3], n: usize) -> Vec<V3> {
    let mut run = vec![0f32; line.len()];
    (1..line.len()).for_each(|k| run[k] = run[k - 1] + dist(line[k - 1], line[k]));
    let all = run[line.len() - 1];
    let mut k = 0;
    (0..n).map(|i| {
        let want = all * i as f32 / (n - 1).max(1) as f32;
        while k + 2 < line.len() && run[k + 1] < want {
            k += 1;
        }
        lerp(line[k], line[k + 1], ((want - run[k]) / (run[k + 1] - run[k]).max(1e-9)).clamp(0.0, 1.0))
    }).collect()
}

impl Rail {
    pub fn new(sheet: &Sheet, side: &str, deep: usize, keys: &[(f32, Vec<V3>)], down: V3, until: f32) -> Rail {
        let n = sheet.side(side).len();
        let (rows, step) = match side { "top" | "bottom" => (sheet.h, sheet.dv), _ => (sheet.w, sheet.du) };
        let deep = deep.clamp(1, rows);
        let who = (0..deep).flat_map(|r| (0..n).map(move |i| (r, i))).map(|(r, i)| match side {
            "top" => sheet.at(r, i),
            "bottom" => sheet.at(sheet.h - 1 - r, i),
            "left" => sheet.at(i, r),
            _ => sheet.at(i, sheet.w - 1 - r),
        } as u32).collect();
        let keys = keys.iter().map(|(t, line)| {
            let top = along(line, n);
            (*t, (0..deep).flat_map(|r| top.iter().map(move |p| madd(*p, down, step * r as f32))).collect())
        }).collect();
        Rail { who, keys, hops: Vec::new(), from: 0.0, until }
    }

    pub fn of(who: Vec<u32>, keys: &[(f32, Vec<V3>)], until: f32) -> Rail {
        let keys = keys.iter().map(|(t, line)| (*t, along(line, who.len()))).collect();
        Rail { who, keys, hops: Vec::new(), from: 0.0, until }
    }

    pub fn grab(all: Vec<u32>, part: V2, hops: Vec<(f32, V3)>, until: f32) -> Rail {
        let n = all.len() - 1;
        let who = all.iter().enumerate().filter(|(i, _)| (part[0]..=part[1]).contains(&(*i as f32 / n as f32))).map(|x| *x.1).collect();
        Rail { who, keys: Vec::new(), from: hops[0].0, hops, until }
    }

    pub fn on(&self, t: f32) -> bool {
        t >= self.from && t <= self.until
    }

    fn catch(&mut self, p: &[Vec<f32>; 3]) {
        let first: Vec<V3> = self.who.iter().map(|i| [0, 1, 2].map(|e| p[e][*i as usize])).collect();
        self.keys = self.hops.iter().map(|(t, by)| (*t, first.iter().map(|q| add(*q, *by)).collect())).collect();
    }

    pub fn put(&self, t: f32, p: &mut [Vec<f32>; 3]) {
        let k = self.keys.partition_point(|x| x.0 <= t).max(1) - 1;
        let next = (k + 1).min(self.keys.len() - 1);
        let span = self.keys[next].0 - self.keys[k].0;
        let g = if span > 1e-6 { ((t - self.keys[k].0) / span).clamp(0.0, 1.0) } else { 0.0 };
        let g = g * g * (3.0 - 2.0 * g);
        for (i, (a, b)) in self.who.iter().zip(self.keys[k].1.iter().zip(&self.keys[next].1)) {
            let q = lerp(*a, *b, g);
            (0..3).for_each(|e| p[e][*i as usize] = q[e]);
        }
    }
}

impl Net {
    pub fn new() -> Net {
        let none = || [Vec::new(), Vec::new(), Vec::new()];
        Net { p: none(), was: none(), v: none(), w: Vec::new(), kin: Vec::new(), mass: Vec::new(), stiff: Vec::new(), slack: [Vec::new(), Vec::new()], curl: [Vec::new(), Vec::new()], curled: false, sheets: Vec::new(), ties: Vec::new(), rails: Vec::new(), flat: Vec::new(), room: Vec::new(), nap: Vec::new(), down: Vec::new(), patches: Vec::new() }
    }

    pub fn n(&self) -> usize {
        self.w.len()
    }

    pub fn point(&self, i: usize) -> V3 {
        [self.p[0][i], self.p[1][i], self.p[2][i]]
    }

    pub fn lay(&mut self, mut s: Sheet, weight: f32, pos: &[V3]) -> usize {
        s.from = self.n();
        let unit = weight * s.du * s.dv;
        for q in pos {
            for e in 0..3 {
                self.p[e].push(q[e]);
                self.was[e].push(q[e]);
                self.v[e].push(0.0);
            }
            self.mass.push(unit);
            self.room.push(s.du * s.dv);
            self.nap.push(0.0);
            self.w.push(1.0 / unit);
            self.kin.push(false);
            self.stiff.push(1.0);
            self.slack.iter_mut().for_each(|l| l.push(1.0));
            self.curl.iter_mut().for_each(|l| l.push(0.0));
        }
        self.flat.extend((0..s.n()).map(|o| [(o % s.w) as f32 * s.du, (o / s.w) as f32 * s.dv]));
        let (from, n) = (s.from, s.n());
        self.down.extend((0..n).map(|o| if s.patch.is_none() && o + s.w < n { (from + o + s.w) as u32 } else { u32::MAX }));
        self.sheets.push(s);
        self.sheets.len() - 1
    }

    pub fn weigh(&mut self) {
        self.w = self.mass.iter().zip(&self.kin).map(|(m, k)| if *k { 0.0 } else { 1.0 / m }).collect();
        self.curled = self.curl.iter().any(|l| l.iter().any(|c| *c != 0.0));
    }

    pub fn hold(&mut self, t: f32) {
        self.kin.iter_mut().for_each(|k| *k = false);
        for r in self.rails.iter_mut().filter(|r| r.on(t)) {
            if r.keys.is_empty() {
                r.catch(&self.p);
            }
            r.who.iter().for_each(|i| self.kin[*i as usize] = true);
        }
        self.weigh();
    }

    pub fn drift(&mut self, t: f32, o: &Run) {
        let left = o.rests.iter().filter(|r| **r >= t).map(|r| r - t).fold(f32::MAX, f32::min);
        let blow = o.gust * if t < o.gust_end { 1.0 } else { (1.0 - (t - o.gust_end) * 2.0).max(0.0) };
        let calm = o.damp + if left < o.calm { 6.0 * (1.0 - left / o.calm.max(1e-6)) } else { 0.0 };
        let keep = fm::expf(-calm * o.dt);
        for i in 0..self.w.len() {
            if self.w[i] <= 0.0 {
                (0..3).for_each(|e| self.was[e][i] = self.p[e][i]);
                continue;
            }
            let mut v = [self.v[0][i], self.v[1][i] - o.gravity * o.dt, self.v[2][i]];
            if blow > 0.0 {
                let (x, y, z) = (self.p[0][i], self.p[1][i], self.p[2][i]);
                v[0] += 0.35 * blow * puff(x + z, y, t, 1.0) * o.dt;
                v[2] += blow * puff(x + z, y, t, 0.0) * o.dt;
            }
            v = mul(v, keep);
            let l = len(v);
            if l > o.most {
                v = mul(v, o.most / l);
            }
            for e in 0..3 {
                self.v[e][i] = v[e];
                self.was[e][i] = self.p[e][i];
                self.p[e][i] += v[e] * o.dt;
            }
        }
        for r in self.rails.iter().filter(|r| r.on(t) && !r.keys.is_empty()) {
            r.put(t, &mut self.p);
        }
    }

    pub fn settle(&mut self, dt: f32) {
        let k = 1.0 / dt;
        for e in 0..3 {
            for ((v, p), q) in self.v[e].iter_mut().zip(&self.p[e]).zip(&self.was[e]) {
                *v = (p - q) * k;
            }
        }
    }

    pub fn tie(&mut self, dt: f32, face: &[Vec<f32>; 3]) {
        let k = 1.0 / (dt * dt);
        for t in &self.ties {
            let (a, b) = (t.a as usize, t.b as usize);
            let ww = self.w[a] + self.w[b];
            if ww <= 0.0 {
                continue;
            }
            let d = sub(self.point(b), self.point(a));
            let l = len(d);
            if t.up != 0.0 && t.rest > 0.0 {
                let n = norm_or([0, 1, 2].map(|e| (face[e][a] + face[e][b]) * t.up), Y);
                let short = t.rest * 0.3 - dot(d, n);
                if short > 0.0 {
                    let s = short.min(0.002) / ww;
                    for e in 0..3 {
                        let (da, db) = (self.w[a] * s * n[e], self.w[b] * s * n[e]);
                        self.p[e][a] -= da;
                        self.was[e][a] -= da;
                        self.p[e][b] += db;
                        self.was[e][b] += db;
                    }
                    continue;
                }
            }
            let stiff = if l > t.rest { t.pull } else { t.push };
            if l < 1e-9 || stiff <= 0.0 {
                continue;
            }
            let s = (l - t.rest) / l / (ww + k / stiff);
            let s = if t.rest <= 0.0 { s.min(0.002 / (l * ww)) } else { s };
            for e in 0..3 {
                self.p[e][a] += self.w[a] * s * d[e];
                self.p[e][b] -= self.w[b] * s * d[e];
            }
        }
    }

    pub fn warp(&self, i: usize) -> V3 {
        match self.down[i] { u32::MAX => [0.0, -1.0, 0.0], j => norm_or(sub(self.point(j as usize), self.point(i)), [0.0, -1.0, 0.0]) }
    }

    pub fn speed(&self) -> f32 {
        let sum: f64 = (0..self.n()).map(|i| (0..3).map(|e| (self.v[e][i] as f64).powi(2)).sum::<f64>()).sum();
        fm::sqrt(sum / self.n().max(1) as f64) as f32
    }

    pub fn strain(&self) -> f32 {
        let mut all = Vec::with_capacity(self.n() * 2);
        for s in self.sheets.iter().filter(|s| s.patch.is_none()) {
            for j in 0..s.h {
                for i in 0..s.w {
                    let o = s.at(j, i);
                    if i + 1 < s.w {
                        all.push((dist(self.point(o), self.point(o + 1)) / (s.du * self.slack[0][o]) - 1.0).abs());
                    }
                    if j + 1 < s.h {
                        all.push((dist(self.point(o), self.point(o + s.w)) / (s.dv * self.slack[1][o]) - 1.0).abs());
                    }
                }
            }
        }
        for s in &self.sheets {
            if let Some(p) = s.patch.and_then(|p| self.patches.get(p)) {
                all.extend(p.strain(self, s.from));
            }
        }
        let k = all.len() * 99 / 100;
        if all.is_empty() { 0.0 } else { *all.select_nth_unstable_by(k, f32::total_cmp).1 }
    }
}

fn puff(x: f32, y: f32, t: f32, s: f32) -> f32 {
    fm::sinf(x * 2.3 + t * 1.7 + s * 2.1) + 0.7 * fm::sinf(x * 5.1 - y * 1.9 + t * 2.9 + s) + 0.5 * fm::sinf(x * 11.3 + y * 3.1 - t * 4.3 + s * 3.7)
}
