use crate::near::{Cells, Crew, Near, pack, split};
use crate::liquid_feel::Guests;
use crate::wall::{Place, Touch, Wall};
use engine_core_base::fm;
use engine_core_mesh::v::*;

const PASS: usize = 3;

#[derive(Clone, Copy, Debug)]
pub struct Brew {
    pub grain: f32,
    pub density: f32,
    pub viscosity: f32,
    pub tension: f32,
    pub cling: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Mark {
    pub wall: u32,
    pub tri: u32,
    pub at: V3,
    pub who: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Kick {
    pub wall: u32,
    pub tri: u32,
    pub at: V3,
    pub push: V3,
}

pub struct Liquid {
    pub of: Brew,
    pub x: Vec<V3>,
    pub v: Vec<V3>,
    pub id: Vec<u32>,
    pub made: u32,
    pub marks: Vec<Mark>,
    pub kicks: Vec<Kick>,
    near: f32,
    full: f32,
    pub(crate) free: Vec<f32>,
    pub(crate) hold: Vec<Option<(V3, Vec<Touch>)>>,
    pub(crate) set: Vec<bool>,
    layer: Vec<u32>,
    pub hit: Vec<f32>,
    pub time: f32,
    quiet: f32,
    crew: Crew,
    pub cost: [f64; 6],
    pub links: u64,
}

fn pace_zero(at: &[Place], walls: &[Wall]) -> bool {
    at.iter().zip(walls).all(|(p, w)| !p.live || p.now == p.next && !w.bends())
}

fn soft(q: f32) -> f32 {
    let t = 1.0 - q * q;
    if t > 0.0 { t * t * t } else { 0.0 }
}

fn pull(q: f32) -> f32 {
    if q >= 1.0 {
        return 0.0;
    }
    let a = (1.0 - q) * q;
    let b = 64.0 * a * a * a;
    if q > 0.5 { b } else { 2.0 * b - 1.0 }
}

impl Liquid {
    pub fn new(of: Brew) -> Liquid {
        let near = of.grain * 1.95;
        let mut full = 0.0;
        for i in 0..343 {
            let d = [i % 7 - 3, i / 7 % 7 - 3, i / 49 - 3].map(|c| c as f32 * of.grain);
            let q = len(d) / near;
            if q > 0.0 && q < 1.0 {
                full += (1.0 - q) * (1.0 - q) * (1.0 - q);
            }
        }
        Liquid { of, x: Vec::new(), v: Vec::new(), id: Vec::new(), made: 0, marks: Vec::new(), kicks: Vec::new(), near, full, free: Vec::new(), hold: Vec::new(), set: Vec::new(), layer: Vec::new(), hit: Vec::new(), time: 0.0, quiet: 0.0, crew: Crew::default(), cost: [0.0; 6], links: 0 }
    }

    pub fn rest(&mut self) {
        self.v.fill([0.0; 3]);
        self.hit.fill(0.0);
        (self.time, self.quiet) = (0.0, 0.0);
        self.kicks.clear();
        self.marks.clear();
    }

    pub fn weight(&self) -> f32 {
        self.of.density * self.of.grain * self.of.grain * self.of.grain
    }

    pub fn layers(&self) -> &[u32] {
        &self.layer
    }

    pub fn drop(&mut self, gone: &std::collections::BTreeSet<u32>) {
        if gone.is_empty() {
            return;
        }
        let keep: Vec<bool> = self.id.iter().map(|i| !gone.contains(i)).collect();
        self.sift(&keep);
    }

    fn sift(&mut self, keep: &[bool]) {
        fn pick<T>(l: &mut Vec<T>, keep: &[bool]) {
            let mut k = 0;
            l.retain(|_| { k += 1; keep[k - 1] });
        }
        pick(&mut self.x, keep);
        pick(&mut self.v, keep);
        pick(&mut self.id, keep);
        pick(&mut self.free, keep);
        pick(&mut self.hold, keep);
    }

    pub fn add(&mut self, l: impl Iterator<Item = (V3, V3)>, layer: u32) {
        self.quiet = 0.0;
        for (x, v) in l {
            self.x.push(x);
            self.v.push(v);
            self.id.push(self.made);
            self.free.push(0.0);
            self.hold.push(None);
            self.layer.push(layer);
            self.hit.push(f32::MAX);
            self.made += 1;
        }
    }

    fn sort(&mut self) {
        let keys: Vec<u64> = self.x.iter().map(|p| pack(Cells::key(self.near, *p))).collect();
        let mut order: Vec<u32> = (0..self.x.len() as u32).collect();
        order.sort_unstable_by_key(|i| (keys[*i as usize], self.id[*i as usize]));
        let pick = |l: &[V3]| order.iter().map(|i| l[*i as usize]).collect::<Vec<V3>>();
        (self.x, self.v) = (pick(&self.x), pick(&self.v));
        self.id = order.iter().map(|i| self.id[*i as usize]).collect();
        self.free = order.iter().map(|i| self.free[*i as usize]).collect();
        self.hold = order.iter().map(|i| self.hold[*i as usize].take()).collect();
    }

    pub fn step(&mut self, dt: f32, walls: &[Wall], at: &[Place], ground: Option<f32>, guests: &mut Guests) -> bool {
        self.marks.clear();
        self.kicks.clear();
        self.time += dt;
        let slow = self.v.iter().filter(|v| dot(**v, **v) > 4e-4).count() * 200 < self.v.len().max(200);
        let calm = pace_zero(at, walls);
        self.quiet = if slow && calm { self.quiet + dt } else { 0.0 };
        if self.quiet > 0.4 {
            self.v.fill([0.0; 3]);
            return false;
        }
        let fast = self.v.iter().map(|v| dot(*v, *v)).fold(0.0, f32::max).sqrt() * dt / self.of.grain;
        let subs = if fast < 1.4 { 1 } else if fast < 6.0 { 2 } else { 3 };
        let h = dt / subs as f32;
        if self.x.is_empty() {
            return false;
        }
        for s in 0..subs {
            if self.x.is_empty() {
                break;
            }
            guests.bodies.iter_mut().for_each(|b| b.drift(h));
            let places: Vec<Place> = at.iter().enumerate().map(|(k, p)| {
                if let Some(b) = guests.whose.get(k).copied().flatten() {
                    return Place::new(guests.bodies[b].was, guests.bodies[b].pose);
                }
                let m = |u: f32| { let l = |a: V3, b: V3| lerp(a, b, u); Xf { x: l(p.now.x, p.next.x), y: l(p.now.y, p.next.y), z: l(p.now.z, p.next.z), t: l(p.now.t, p.next.t) } };
                if p.live && p.now != p.next { Place::new(m(s as f32 / subs as f32), m((s + 1) as f32 / subs as f32)) } else { *p }
            }).collect();
            let wide = self.crew.wide(self.x.len());
            let t = std::time::Instant::now();
            self.sub(h, walls, &places, ground, guests, wide);
            self.crew.cost[wide as usize] = t.elapsed().as_secs_f64() / self.x.len().max(1) as f64;
            self.crew.beat += 1;
        }
        true
    }

    fn sub(&mut self, h: f32, walls: &[Wall], at: &[Place], ground: Option<f32>, guests: &mut Guests, wide: bool) {
        let mut lap = std::time::Instant::now();
        let mut tick = |c: &mut f64| { *c += lap.elapsed().as_secs_f64(); lap = std::time::Instant::now(); };
        self.v.iter_mut().for_each(|v| v[1] -= 9.81 * h);
        self.sort();
        tick(&mut self.cost[0]);
        let (n, near, d) = (self.x.len(), self.near, self.of.grain);
        let prev = self.x.clone();
        let mut fly: Vec<bool> = self.id.iter().map(|i| self.layer[*i as usize] != u32::MAX && self.hit[*i as usize] == f32::MAX).collect();
        let mut x: Vec<V3> = prev.iter().zip(&self.v).zip(&fly).map(|((p, v), f)| { let q = madd(*p, *v, h); if *f { [q[0], q[1] + 4.905 * h * h, q[2]] } else { q } }).collect();
        let cells = Cells::new(&prev, near);
        let reach = near + self.v.iter().map(|v| len(*v)).fold(0.0, f32::max).min(near / h) * h * 0.25;
        let near2 = reach * reach;
        let rows = if wide { 24 } else { 1 };
        let size = n.div_ceil(rows);
        let chunks = split(wide, rows, &|k| {
            let (mut many, mut list) = (Vec::with_capacity(size), Vec::with_capacity(size * 40));
            for i in k * size..((k + 1) * size).min(n) {
                let was = list.len();
                let p = x[i];
                cells.rows(prev[i], n, |j| {
                    let r = sub(p, x[j]);
                    if dot(r, r) < near2 && j != i {
                        list.push(j as u32);
                    }
                });
                many.push((list.len() - was) as u32);
            }
            (many, list)
        });
        let mut list = Near { from: Vec::with_capacity(n + 1), list: Vec::with_capacity(chunks.iter().map(|c| c.1.len()).sum()) };
        list.from.push(0);
        for (many, own) in chunks {
            many.iter().for_each(|m| { let last = list.from[list.from.len() - 1]; list.from.push(last + m); });
            list.list.extend(own);
        }
        let still: Vec<bool> = fly.iter().enumerate().map(|(i, f)| *f && !list.of(i).iter().any(|j| !fly[*j as usize] && dist(x[i], x[*j as usize]) < near * 0.9)).collect();
        for i in 0..n {
            if fly[i] && !still[i] {
                self.hit[self.id[i] as usize] = self.time;
            }
        }
        fly = still;
        self.links += list.list.len() as u64;
        tick(&mut self.cost[1]);
        let mut bumps = self.touch(h, walls, at, guests.whose, &prev, &x, wide);
        tick(&mut self.cost[2]);
        let (back, inch) = (1.0 / (near * near), 1.0 / near);
        let slope = -3.0 * inch / self.full;
        for _ in 0..PASS {
            let lam: Vec<f32> = split(wide, n, &|i| {
                if fly[i] {
                    return 0.0;
                }
                let (mut sum, mut own, mut all, p) = (0f32, [0f32; 3], 0f32, x[i]);
                for j in list.of(i) {
                    let r = sub(p, x[*j as usize]);
                    let l = dot(r, r).sqrt();
                    let t = 1.0 - l * inch;
                    if t > 0.0 {
                        sum += t * t * t;
                        let k = slope * t * t;
                        own = madd(own, r, k / l.max(1e-7));
                        all += k * k;
                    }
                }
                let c = sum / self.full - 1.0;
                if c > 0.0 { -c / (all + dot(own, own) + 1.5e-3 / (d * d)) } else { 0.0 }
            });
            let shift: Vec<V3> = split(wide, n, &|i| {
                if fly[i] {
                    return [0.0; 3];
                }
                let (mut a, p, l) = ([0f32; 3], x[i], lam[i]);
                for j in list.of(i) {
                    let s = l + lam[*j as usize];
                    if s != 0.0 {
                        let r = sub(p, x[*j as usize]);
                        let l = dot(r, r).sqrt();
                        let t = (1.0 - l * inch).max(0.0);
                        a = madd(a, r, slope * s * t * t / l.max(1e-7));
                    }
                }
                a
            });
            for i in 0..n {
                let l = len(shift[i]);
                x[i] = madd(x[i], shift[i], if l > d * 0.5 { d * 0.5 / l } else { 1.0 });
            }
            self.keep(&mut x, &mut bumps, guests.bodies, ground, h);
        }
        tick(&mut self.cost[3]);
        let mut v: Vec<V3> = x.iter().zip(&prev).map(|(a, b)| mul(sub(*a, *b), 1.0 / h)).collect();
        for i in 0..n {
            let (own, was) = (len(v[i]), len(self.v[i]) + 0.25);
            if fly[i] {
                v[i] = self.v[i];
            } else if own > was {
                v[i] = mul(v[i], was / own);
            }
        }
        let alone: Vec<f32> = (0..n).map(|i| 1.0 - ((list.of(i).len() as f32 - 9.0) / 14.0).clamp(0.0, 1.0)).collect();
        let all = self.of.viscosity / self.of.density * h * 30.0 / (d * d) + 0.025;
        let rounds = (all / 0.7).ceil().clamp(1.0, 7.0) as usize;
        let thick = 1.0 - fm::expf(-all / rounds as f32);
        for round in 0..rounds {
            let draw = if round == 0 { self.of.tension / (self.of.density * d * d) * h } else { 0.0 };
            v = split(wide, n, &|i| {
                if fly[i] {
                    return v[i];
                }
                let (mut drag, mut sum, mut tug, p, own) = ([0f32; 3], 0f32, [0f32; 3], x[i], v[i]);
                for j in list.of(i) {
                    let j = *j as usize;
                    let r = sub(x[j], p);
                    let s = dot(r, r);
                    let t = 1.0 - s * back;
                    if t > 0.0 && s > 1e-18 {
                        let w = t * t * t;
                        drag = madd(drag, sub(v[j], own), w);
                        sum += w;
                        if draw > 0.0 {
                            let l = s.sqrt();
                            tug = madd(tug, r, pull(l / near) / l);
                        }
                    }
                }
                madd(madd(own, drag, thick / (sum + 0.3)), tug, draw * (0.22 + 1.0 * alone[i]))
            });
        }
        tick(&mut self.cost[4]);
        let drag = 3.0 * self.of.viscosity / self.of.density / (d * d * 0.25) + 1.2;
        let slows: Vec<f32> = (0..n).map(|i| {
            fm::expf(-h * (drag + 20.0 * alone[i]))
        }).collect();
        self.rub(&x, &mut v, &bumps, guests, walls, at, &slows, ground, h);
        for i in 0..n {
            self.free[i] -= dist(x[i], prev[i]);
        }
        tick(&mut self.cost[5]);
        (self.x, self.v) = (x, v);
        if let Some(low) = ground.map(|g| g - 0.5) {
            let keep: Vec<bool> = self.x.iter().map(|p| p[1] >= low).collect();
            if keep.contains(&false) {
                self.sift(&keep);
            }
        }
    }
}
