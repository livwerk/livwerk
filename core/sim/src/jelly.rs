use crate::body::Body;
use crate::lattice::{Bind, Lattice, corner};
use crate::wall::{Place, Touch, Wall};
use engine_core_base::fm;
use engine_core_mesh::v::*;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug)]
pub struct Recipe {
    pub stiff: f32,
    pub density: f32,
    pub grip: f32,
    pub damp: f32,
    pub kick: Option<f32>,
    pub cells: usize,
}

type Turn = [f32; 4];

pub struct Jelly {
    lat: Lattice,
    skin: Vec<Bind>,
    feel: Vec<Bind>,
    pub x: Vec<V3>,
    pub v: Vec<V3>,
    w: Vec<f32>,
    turn: Vec<Turn>,
    held: Vec<bool>,
    k: f32,
    bulk: f32,
    thick: f32,
    grip: f32,
    damp: f32,
    kick: Option<f32>,
    deep: Vec<(f32, f32)>,
    pub rest_volume: f32,
}

pub struct Hit {
    pub wall: u32,
    pub at: V3,
    pub n: V3,
    pub push: f32,
}

fn axes(q: Turn) -> [V3; 3] {
    let [x, y, z, w] = q;
    [
        [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y + w * z), 2.0 * (x * z - w * y)],
        [2.0 * (x * y - w * z), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z + w * x)],
        [2.0 * (x * z + w * y), 2.0 * (y * z - w * x), 1.0 - 2.0 * (x * x + y * y)],
    ]
}

fn follow(a: [V3; 3], mut q: Turn) -> Turn {
    for _ in 0..3 {
        let r = axes(q);
        let (mut o, mut d) = ([0f32; 3], 0f32);
        for k in 0..3 {
            o = add(o, cross(r[k], a[k]));
            d += dot(r[k], a[k]);
        }
        let o = mul(o, 1.0 / (d.abs() + 1e-9));
        let l = len(o);
        if l < 1e-6 {
            break;
        }
        let s = mul(o, if l > 1.5 { 0.75 / l } else { 0.5 });
        let [x, y, z, w] = q;
        let p = [s[0] * w + s[1] * z - s[2] * y + x, s[1] * w + s[2] * x - s[0] * z + y, s[2] * w + s[0] * y - s[1] * x + z, w - s[0] * x - s[1] * y - s[2] * z];
        let n = 1.0 / fm::sqrtf(p[0] * p[0] + p[1] * p[1] + p[2] * p[2] + p[3] * p[3]);
        q = p.map(|c| c * n);
    }
    q
}

impl Jelly {
    pub fn new(pos: &[V3], tris: &[[u32; 3]], held: &[usize], r: Recipe) -> Jelly {
        let lat = Lattice::new(pos, tris, r.cells);
        let skin = lat.bind(pos);
        let step = lat.h * 0.42;
        let mut seen = BTreeSet::new();
        let feel: Vec<Bind> = pos.iter().zip(&skin).filter(|(p, _)| seen.insert(p.map(|c| (c / step).floor() as i32))).map(|x| x.1.clone()).collect();
        let whole: f32 = lat.fill.iter().sum();
        let mass = lat.volume.max(1e-9) * r.density;
        let w: Vec<f32> = lat.fill.iter().map(|f| 1.0 / (mass * f / whole).max(1e-9)).collect();
        let young = 4000.0 * fm::powf(40.0, r.stiff);
        let n = lat.rest.len();
        let mut fixed = vec![false; n];
        held.iter().flat_map(|i| &skin[*i]).filter(|b| b.1 > 0.2).for_each(|b| fixed[b.0 as usize] = true);
        let volume = lat.volume;
        Jelly { k: young * lat.h * 0.5, bulk: young * 18.0, thick: (lat.h * 0.04).clamp(0.0004, 0.002), turn: vec![[0.0, 0.0, 0.0, 1.0]; lat.cells.len()], x: lat.rest.clone(), v: vec![[0.0; 3]; n], w, held: fixed, grip: r.grip, damp: r.damp, kick: r.kick, deep: Vec::new(), rest_volume: volume, lat, skin, feel }
    }

    pub fn count(&self) -> [usize; 3] {
        [self.lat.cells.len(), self.lat.rest.len(), self.feel.len()]
    }

    pub fn nudge(&mut self, who: [(u32, f32); 3], push: V3) {
        for (k, s) in who {
            for (i, w) in &self.skin[k as usize] {
                let i = *i as usize;
                if !self.held[i] {
                    self.v[i] = madd(self.v[i], push, s * w * self.w[i]);
                }
            }
        }
    }

    pub fn pace(&self) -> V3 {
        let (s, m) = self.v.iter().zip(&self.w).fold(([0f32; 3], 0f32), |(s, m), (p, w)| (madd(s, *p, 1.0 / w), m + 1.0 / w));
        mul(s, 1.0 / m)
    }

    pub fn free(&mut self) {
        self.held.fill(false);
    }

    pub fn carry(&mut self, now: &Xf, next: &Xf, dt: f32) {
        for (i, p) in self.lat.rest.iter().enumerate() {
            let (a, b) = (now.point(*p), next.point(*p));
            (self.x[i], self.v[i]) = (b, mul(sub(b, a), 1.0 / dt));
        }
        let r = [norm_or(next.x, X), norm_or(next.y, Y), norm_or(next.z, Z)];
        self.turn.iter_mut().for_each(|q| *q = follow(r, *q));
    }

    pub fn shove(&mut self, push: V3, turn: V3) {
        let c = self.centre();
        (0..self.x.len()).for_each(|i| self.v[i] = add(self.v[i], add(push, cross(turn, sub(self.x[i], c)))));
    }

    pub fn centre(&self) -> V3 {
        let (s, m) = self.x.iter().zip(&self.w).fold(([0f32; 3], 0f32), |(s, m), (p, w)| (madd(s, *p, 1.0 / w), m + 1.0 / w));
        mul(s, 1.0 / m)
    }

    fn at(b: &Bind, l: &[V3]) -> V3 {
        b.iter().fold([0.0; 3], |a, (i, w)| madd(a, l[*i as usize], *w))
    }

    pub fn shape(&self) -> Vec<V3> {
        self.skin.iter().map(|b| Self::at(b, &self.x)).collect()
    }

    pub fn bounds(&self) -> (V3, V3) {
        self.x.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), p| (vmin(l, *p), vmax(h, *p)))
    }

    fn springs(&mut self, h: f32) {
        let a = 1.0 / (self.k * h * h);
        let (half, size) = (self.lat.h * 0.5, self.lat.h);
        for (c, q) in self.lat.cells.iter().zip(&mut self.turn) {
            let p = c.n.map(|i| self.x[i as usize]);
            let mid = mul(p.iter().fold([0.0; 3], |s, x| add(s, *x)), 0.125);
            let mut f = [[0f32; 3]; 3];
            for (k, x) in p.iter().enumerate() {
                let (s, d) = (corner(k), sub(*x, mid));
                (0..3).for_each(|a| f[a] = madd(f[a], d, s[a] * 0.25 / size));
            }
            *q = follow(f, *q);
            let r = axes(*q);
            let strain = (0..3).map(|a| { let d = sub(f[a], r[a]); dot(d, d) }).sum::<f32>();
            let a = a / (c.size.max(0.25) * (1.0 + 6.0 * strain));
            for (k, i) in c.n.iter().enumerate() {
                let i = *i as usize;
                if self.held[i] {
                    continue;
                }
                let s = corner(k);
                let goal = add(mid, mul(add(add(mul(r[0], s[0]), mul(r[1], s[1])), mul(r[2], s[2])), half));
                self.x[i] = madd(self.x[i], sub(goal, self.x[i]), self.w[i] / (self.w[i] + a));
            }
        }
    }

    fn swell(&mut self, h: f32) {
        let size = self.lat.h;
        for c in &self.lat.cells {
            let mut f = [[0f32; 3]; 3];
            for (k, i) in c.n.iter().enumerate() {
                let s = corner(k);
                (0..3).for_each(|a| f[a] = madd(f[a], self.x[*i as usize], s[a] * 0.25 / size));
            }
            let g = [cross(f[1], f[2]), cross(f[2], f[0]), cross(f[0], f[1])];
            let j = dot(f[0], g[0]);
            let grad = |k: usize| { let s = corner(k); mul(add(add(mul(g[0], s[0]), mul(g[1], s[1])), mul(g[2], s[2])), 0.25 / size) };
            let mut w = 0.0;
            let l: [V3; 8] = std::array::from_fn(grad);
            for (k, i) in c.n.iter().enumerate().filter(|(_, i)| !self.held[**i as usize]) {
                w += self.w[*i as usize] * dot(l[k], l[k]);
            }
            let a = 1.0 / (self.bulk * size * size * size * c.size.max(0.25) * h * h);
            if w > 0.0 {
                let s = (1.0 - j).clamp(-0.5, 0.5) / (w + a);
                for (k, i) in c.n.iter().enumerate().filter(|(_, i)| !self.held[**i as usize]) {
                    self.x[*i as usize] = madd(self.x[*i as usize], l[k], s * self.w[*i as usize]);
                }
            }
        }
    }

    fn settle(&mut self, h: f32) {
        let m = |i: usize| 1.0 / self.w[i];
        let c = self.centre();
        let all: f32 = (0..self.x.len()).map(m).sum();
        let lin = mul((0..self.x.len()).fold([0.0; 3], |s, i| madd(s, self.v[i], m(i))), 1.0 / all);
        let (mut spin, mut t) = ([0f32; 3], [[0f32; 3]; 3]);
        for i in 0..self.x.len() {
            let r = sub(self.x[i], c);
            spin = madd(spin, cross(r, sub(self.v[i], lin)), m(i));
            let rr = dot(r, r);
            (0..3).for_each(|a| (0..3).for_each(|b| t[a][b] += m(i) * (if a == b { rr } else { 0.0 } - r[a] * r[b])));
        }
        let Some(back) = (Xf { x: t[0], y: t[1], z: t[2], t: [0.0; 3] }).inverse() else { return };
        let turn = back.dir(spin);
        let keep = fm::expf(-self.damp * h);
        for i in 0..self.x.len() {
            let own = add(lin, cross(turn, sub(self.x[i], c)));
            self.v[i] = lerp(own, self.v[i], keep);
        }
    }

    fn touches(&self, walls: &[Wall], at: &[Place], skip: u32, dt: f32) -> Vec<(u32, Touch)> {
        let (lo, hi) = self.bounds();
        let fast = self.v.iter().map(|v| len(*v)).fold(0.0, f32::max) * dt;
        let reach = self.lat.h * 0.5 + fast;
        let near: Vec<u32> = (0..walls.len() as u32).filter(|k| *k != skip && at[*k as usize].live && !walls[*k as usize].is_empty() && {
            let (l, h) = walls[*k as usize].bounds();
            let p = &at[*k as usize].next;
            let c: Vec<V3> = (0..8).map(|i| p.point([0, 1, 2].map(|a| if i >> a & 1 == 0 { l[a] } else { h[a] }))).collect();
            let (l, h) = c.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), p| (vmin(l, *p), vmax(h, *p)));
            (0..3).all(|a| lo[a] - reach <= h[a] && hi[a] + reach >= l[a])
        }).collect();
        if near.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::new();
        for (i, b) in self.feel.iter().enumerate() {
            let p = Self::at(b, &self.x);
            let q = madd(p, Self::at(b, &self.v), dt);
            out.extend(near.iter().filter_map(|k| Some((i as u32, walls[*k as usize].feel(*k, &at[*k as usize], p, q, reach, self.thick)?))));
        }
        out
    }

    fn push(&mut self, b: &Bind, by: V3) {
        for (i, w) in b.iter().filter(|x| !self.held[x.0 as usize]) {
            self.x[*i as usize] = madd(self.x[*i as usize], by, w * self.w[*i as usize]);
        }
    }

    pub fn step(&mut self, dt: f32, subs: usize, own: (&Xf, &Xf), walls: &[Wall], at: &[Place], skip: u32, whose: &[Option<usize>], bodies: &mut [Body], ground: Option<(f32, f32)>) -> Vec<Hit> {
        let h = dt / subs as f32;
        let hits = self.touches(walls, at, skip, dt);
        let give: Vec<f32> = self.feel.iter().map(|b| b.iter().filter(|x| !self.held[x.0 as usize]).map(|(i, w)| w * w * self.w[*i as usize]).sum()).collect();
        let feel = std::mem::take(&mut self.feel);
        let mut sums: Vec<(f32, V3, V3)> = vec![(0.0, [0.0; 3], [0.0; 3]); walls.len() + 1];
        let start: Vec<Xf> = bodies.iter().map(|b| b.pose).collect();
        self.deep.resize(walls.len(), (0.0, 0.0));
        for s in 0..subs {
            let u = (s + 1) as f32 / subs as f32;
            let prev = self.x.clone();
            let old: Vec<V3> = if hits.is_empty() && ground.is_none() { Vec::new() } else { feel.iter().map(|b| Self::at(b, &prev)).collect() };
            for i in 0..self.x.len() {
                if self.held[i] {
                    self.x[i] = lerp(own.0.point(self.lat.rest[i]), own.1.point(self.lat.rest[i]), u);
                    continue;
                }
                self.v[i][1] -= 9.81 * h;
                self.x[i] = madd(self.x[i], self.v[i], h);
            }
            bodies.iter_mut().for_each(|b| b.drift(h));
            self.swell(h);
            self.springs(h);
            self.swell(h);
            for (i, t) in &hits {
                let (i, w) = (*i as usize, t.wall as usize);
                if give[i] <= 0.0 {
                    continue;
                }
                let body = whose[w];
                let (q, ride, nn) = match body {
                    Some(k) => {
                        let away = at[w].back[1].point(t.to);
                        let b = &bodies[k];
                        let q = b.pose.point(away);
                        (q, sub(q, b.was.point(away)), norm_or(b.pose.dir(at[w].back[1].dir(t.n)), Y))
                    }
                    None => (lerp(t.from, t.to, u), mul(sub(t.to, t.from), 1.0 / subs as f32), t.n),
                };
                let p = Self::at(&feel[i], &self.x);
                let deep = self.thick - dot(sub(p, q), nn);
                if deep <= 0.0 {
                    continue;
                }
                let back = body.map_or(0.0, |k| bodies[k].give(q, nn));
                let j = deep / (give[i] + back);
                self.push(&feel[i], mul(nn, j));
                let slip = sub(sub(madd(p, nn, deep), old[i]), ride);
                let side = sub(slip, mul(nn, dot(slip, nn)));
                let l = len(side);
                let mu = self.grip * walls[w].grip;
                let mut drag = [0.0; 3];
                if l > 1e-9 {
                    let way = mul(side, -1.0 / l);
                    let give = give[i] + body.map_or(0.0, |k| bodies[k].give(q, way));
                    drag = mul(way, (l / give).min(mu * j));
                    self.push(&feel[i], drag);
                }
                let all = add(mul(nn, j), drag);
                if let Some(k) = body {
                    bodies[k].shove(q, mul(all, -1.0), h);
                }
                let s = &mut sums[w];
                s.0 += j / h;
                s.1 = madd(s.1, q, j / h);
                s.2 = madd(s.2, nn, j / h);
            }
            if let Some((g, grip)) = ground {
                for i in 0..feel.len() {
                    let p = Self::at(&feel[i], &self.x);
                    let deep = g + self.thick - p[1];
                    if deep <= 0.0 || give[i] <= 0.0 {
                        continue;
                    }
                    let j = deep / give[i];
                    self.push(&feel[i], [0.0, j, 0.0]);
                    let side = [p[0] - old[i][0], 0.0, p[2] - old[i][2]];
                    let l = len(side);
                    if l > 1e-9 {
                        self.push(&feel[i], mul(side, -(l / give[i]).min(self.grip * grip * j) / l));
                    }
                    let s = sums.last_mut().expect("ground");
                    s.0 += j / h;
                    s.1 = madd(s.1, p, j / h);
                    s.2 = madd(s.2, Y, j / h);
                }
            }
            for i in 0..self.x.len() {
                self.v[i] = mul(sub(self.x[i], prev[i]), 1.0 / h);
            }
            self.settle(h);
        }
        self.feel = feel;
        self.lift(&sums, whose, bodies, &start);
        sums.iter().enumerate().filter(|x| x.1.0 > 0.0).map(|(k, s)| Hit { wall: k as u32, at: mul(s.1, 1.0 / s.0), n: norm_or(s.2, Y), push: s.0 }).collect()
    }

    fn lift(&mut self, sums: &[(f32, V3, V3)], whose: &[Option<usize>], bodies: &mut [Body], start: &[Xf]) {
        let Some(high) = self.kick else { return };
        for (w, k) in whose.iter().enumerate().filter_map(|(w, k)| Some((w, (*k)?))) {
            let (low, top) = self.deep[w];
            let b = &mut bodies[k];
            let y = b.middle(&b.pose)[1];
            if top == 0.0 && low == 0.0 {
                if sums[w].0 > 0.0 && b.v[1] < -0.3 {
                    self.deep[w] = (y, b.middle(&start[k])[1]);
                }
                continue;
            }
            if y < low {
                self.deep[w].0 = y;
            } else if b.v[1] > 0.0 && top - low > 1e-4 {
                let part = ((y - low) / (top - low)).clamp(0.0, 1.0);
                let full = fm::sqrtf(2.0 * 9.81 * (high - (y - top).max(0.0)).max(0.0));
                b.v[1] = if part < 1.0 { b.v[1].max(full * fm::sqrtf(part)) } else { full };
                if part >= 1.0 && sums[w].0 <= 0.0 {
                    self.deep[w] = (0.0, 0.0);
                }
            }
        }
    }

    pub fn volume(&self) -> f32 {
        let size = self.lat.h;
        let (mut all, mut own) = (0f32, 0f32);
        for c in &self.lat.cells {
            let mut f = [[0f32; 3]; 3];
            for (k, i) in c.n.iter().enumerate() {
                let s = corner(k);
                (0..3).for_each(|a| f[a] = madd(f[a], self.x[*i as usize], s[a] * 0.25 / size));
            }
            all += c.size;
            own += c.size * dot(f[0], cross(f[1], f[2]));
        }
        own / all
    }
}
