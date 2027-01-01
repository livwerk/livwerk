use crate::wall::{Place, Touch, Wall};
use engine_core_base::fm;
use engine_core_mesh::v::*;

const PASS: usize = 3;
const MANY: usize = 1200;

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
    pub speed: f32,
}

pub struct Liquid {
    pub of: Brew,
    pub x: Vec<V3>,
    pub v: Vec<V3>,
    pub id: Vec<u32>,
    pub made: u32,
    pub marks: Vec<Mark>,
    near: f32,
    full: f32,
    free: Vec<f32>,
    crew: Crew,
    pub cost: [f64; 6],
    pub links: u64,
}

fn split<T: Send>(wide: bool, n: usize, f: &(dyn Fn(usize) -> T + Sync)) -> Vec<T> {
    if !wide {
        return (0..n).map(f).collect();
    }
    let size = n.div_ceil(24);
    let parts = engine_core_trace::par::rows(n.div_ceil(size) as u32, 8, &|k| (k as usize * size..((k as usize + 1) * size).min(n)).map(f).collect::<Vec<T>>());
    let mut out = Vec::with_capacity(n);
    parts.into_iter().for_each(|p| out.extend(p));
    out
}

#[derive(Default)]
struct Crew {
    beat: u32,
    cost: [f64; 2],
}

impl Crew {
    fn wide(&self, n: usize) -> bool {
        n >= MANY && match self.beat % 64 { 0 => true, 1 => false, _ => self.cost[1] < self.cost[0] }
    }
}

struct Near {
    from: Vec<u32>,
    list: Vec<u32>,
}

impl Near {
    fn of(&self, i: usize) -> &[u32] {
        &self.list[self.from[i] as usize..self.from[i + 1] as usize]
    }
}

struct Cells {
    size: f32,
    keys: Vec<(u64, u32)>,
}

fn pack(k: [i32; 3]) -> u64 {
    k.iter().fold(0, |a, c| a << 21 | (c + (1 << 20)) as u64 & 0x1f_ffff)
}

impl Cells {
    fn key(size: f32, p: V3) -> [i32; 3] {
        p.map(|c| (c / size).floor() as i32)
    }

    fn new(x: &[V3], size: f32) -> Cells {
        let mut keys: Vec<(u64, u32)> = Vec::new();
        for (i, p) in x.iter().enumerate() {
            let k = pack(Cells::key(size, *p));
            if keys.last().is_none_or(|l| l.0 != k) {
                keys.push((k, i as u32));
            }
        }
        Cells { size, keys }
    }

    fn rows(&self, p: V3, n: usize, mut f: impl FnMut(usize)) {
        let k = Cells::key(self.size, p);
        for x in -1..=1 {
            for y in -1..=1 {
                let (lo, hi) = (pack([k[0] + x, k[1] + y, k[2] - 1]), pack([k[0] + x, k[1] + y, k[2] + 1]));
                let a = self.keys.partition_point(|c| c.0 < lo);
                let b = a + self.keys[a..].partition_point(|c| c.0 <= hi);
                if a < b {
                    let to = self.keys.get(b).map_or(n, |c| c.1 as usize);
                    (self.keys[a].1 as usize..to).for_each(&mut f);
                }
            }
        }
    }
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
        let near = of.grain * 2.1;
        let mut full = 0.0;
        for i in 0..343 {
            let d = [i % 7 - 3, i / 7 % 7 - 3, i / 49 - 3].map(|c| c as f32 * of.grain);
            full += soft(len(d) / near);
        }
        Liquid { of, x: Vec::new(), v: Vec::new(), id: Vec::new(), made: 0, marks: Vec::new(), near, full, free: Vec::new(), crew: Crew::default(), cost: [0.0; 6], links: 0 }
    }

    pub fn add(&mut self, l: impl Iterator<Item = (V3, V3)>) {
        for (x, v) in l {
            self.x.push(x);
            self.v.push(v);
            self.id.push(self.made);
            self.free.push(0.0);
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
    }

    pub fn step(&mut self, dt: f32, walls: &[Wall], at: &[Place], ground: Option<f32>) {
        self.marks.clear();
        let fast = self.v.iter().map(|v| dot(*v, *v)).fold(0.0, f32::max).sqrt() * dt / self.of.grain;
        let subs = if fast < 0.5 { 1 } else if fast < 5.0 { 2 } else { 3 };
        let h = dt / subs as f32;
        for s in 0..subs {
            if self.x.is_empty() {
                return;
            }
            let places: Vec<Place> = at.iter().map(|p| {
                let m = |u: f32| { let l = |a: V3, b: V3| lerp(a, b, u); Xf { x: l(p.now.x, p.next.x), y: l(p.now.y, p.next.y), z: l(p.now.z, p.next.z), t: l(p.now.t, p.next.t) } };
                if p.live && p.now != p.next { Place::new(m(s as f32 / subs as f32), m((s + 1) as f32 / subs as f32)) } else { *p }
            }).collect();
            let wide = self.crew.wide(self.x.len());
            let t = std::time::Instant::now();
            self.sub(h, walls, &places, ground, wide);
            self.crew.cost[wide as usize] = t.elapsed().as_secs_f64() / self.x.len().max(1) as f64;
            self.crew.beat += 1;
        }
    }

    fn sub(&mut self, h: f32, walls: &[Wall], at: &[Place], ground: Option<f32>, wide: bool) {
        let mut lap = std::time::Instant::now();
        let mut tick = |c: &mut f64| { *c += lap.elapsed().as_secs_f64(); lap = std::time::Instant::now(); };
        self.v.iter_mut().for_each(|v| v[1] -= 9.81 * h);
        self.sort();
        tick(&mut self.cost[0]);
        let (n, near, d) = (self.x.len(), self.near, self.of.grain);
        let prev = self.x.clone();
        let mut x: Vec<V3> = prev.iter().zip(&self.v).map(|(p, v)| madd(*p, *v, h)).collect();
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
        self.links += list.list.len() as u64;
        tick(&mut self.cost[1]);
        let hits = self.touch(h, walls, at, &prev, &x, wide);
        tick(&mut self.cost[2]);
        let (base, back) = (soft(0.0), 1.0 / (near * near));
        let slope = -6.0 * back / self.full;
        for _ in 0..PASS {
            let lam: Vec<f32> = split(wide, n, &|i| {
                let (mut sum, mut own, mut all, p) = (base, [0f32; 3], 0f32, x[i]);
                for j in list.of(i) {
                    let r = sub(p, x[*j as usize]);
                    let t = 1.0 - dot(r, r) * back;
                    if t > 0.0 {
                        sum += t * t * t;
                        let k = slope * t * t;
                        own = madd(own, r, k);
                        all += k * k * dot(r, r);
                    }
                }
                let c = sum / self.full - 1.0;
                if c > 0.0 { -c / (all + dot(own, own) + 1.5e-3 / (d * d)) } else { 0.0 }
            });
            let shift: Vec<V3> = split(wide, n, &|i| {
                let (mut a, p, l) = ([0f32; 3], x[i], lam[i]);
                for j in list.of(i) {
                    let s = l + lam[*j as usize];
                    if s != 0.0 {
                        let r = sub(p, x[*j as usize]);
                        let t = (1.0 - dot(r, r) * back).max(0.0);
                        a = madd(a, r, slope * s * t * t);
                    }
                }
                a
            });
            for i in 0..n {
                let l = len(shift[i]);
                x[i] = madd(x[i], shift[i], if l > d * 0.5 { d * 0.5 / l } else { 1.0 });
            }
            Self::keep(&mut x, &hits, ground, d);
        }
        tick(&mut self.cost[3]);
        let mut v: Vec<V3> = x.iter().zip(&prev).map(|(a, b)| mul(sub(*a, *b), 1.0 / h)).collect();
        let thick = 1.0 - fm::expf(-self.of.viscosity / self.of.density * h * 30.0 / (d * d) - 0.012);
        let draw = self.of.tension / (self.of.density * d * d) * 0.42 * h;
        v = split(wide, n, &|i| {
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
                    let l = s.sqrt();
                    tug = madd(tug, r, pull(l / near) / l);
                }
            }
            madd(madd(own, drag, thick / (sum + 0.3)), tug, draw)
        });
        tick(&mut self.cost[4]);
        let slow = fm::expf(-h * (3.0 * self.of.viscosity / self.of.density / (d * d * 0.25) + 1.6));
        for (i, l) in hits.iter().enumerate() {
            for t in l {
                let gap = dot(sub(x[i], t.to), t.n);
                if gap > d * 0.75 {
                    continue;
                }
                let ride = mul(sub(t.to, t.from), 1.0 / h);
                let rel = sub(v[i], ride);
                let out = dot(rel, t.n);
                let side = sub(rel, mul(t.n, out));
                let stuck = if len(side) < 0.012 * self.of.cling { 0.5 } else { slow };
                let hold = if out > 0.0 && out < 0.5 { 9.0 * self.of.cling * h } else { 0.0 };
                v[i] = add(ride, add(mul(side, stuck), mul(t.n, out - hold.min(out.max(0.0) + 0.02))));
                if gap < d * 0.6 && out.abs() < 30.0 {
                    self.marks.push(Mark { wall: t.wall, tri: t.tri, at: t.to, speed: len(sub(self.v[i], ride)) });
                }
            }
        }
        if let Some(g) = ground {
            for i in (0..n).filter(|i| x[*i][1] < g + d * 0.6) {
                (v[i][0], v[i][2]) = (v[i][0] * slow, v[i][2] * slow);
            }
        }
        for i in 0..n {
            self.free[i] -= dist(x[i], prev[i]);
        }
        tick(&mut self.cost[5]);
        (self.x, self.v) = (x, v);
        if let Some(low) = ground.map(|g| g - 0.5) {
            let gone: Vec<bool> = self.x.iter().map(|p| p[1] < low).collect();
            if gone.contains(&true) {
                let mut k = 0;
                self.x.retain(|_| { k += 1; !gone[k - 1] });
                k = 0;
                self.v.retain(|_| { k += 1; !gone[k - 1] });
                k = 0;
                self.id.retain(|_| { k += 1; !gone[k - 1] });
                k = 0;
                self.free.retain(|_| { k += 1; !gone[k - 1] });
            }
        }
    }

    fn keep(x: &mut [V3], hits: &[Vec<Touch>], ground: Option<f32>, d: f32) {
        for (p, l) in x.iter_mut().zip(hits) {
            for t in l {
                let deep = d * 0.5 - dot(sub(*p, t.to), t.n);
                if deep > 0.0 {
                    *p = madd(*p, t.n, deep);
                }
            }
            if let Some(g) = ground {
                p[1] = p[1].max(g + d * 0.5);
            }
        }
    }

    fn touch(&mut self, h: f32, walls: &[Wall], at: &[Place], prev: &[V3], x: &[V3], wide: bool) -> Vec<Vec<Touch>> {
        let d = self.of.grain;
        let far = d * 3.0;
        let (free, v) = (&self.free, &self.v);
        let pace = at.iter().zip(walls).filter(|(p, w)| p.live && p.now != p.next && !w.is_empty()).map(|(p, w)| {
            let (l, h) = w.bounds();
            (0..8).map(|i| { let q = [0, 1, 2].map(|a| if i >> a & 1 == 0 { l[a] } else { h[a] }); dist(p.now.point(q), p.next.point(q)) }).fold(0.0, f32::max)
        }).fold(0.0, f32::max);
        let (hard, limp): (Vec<usize>, Vec<usize>) = (0..walls.len()).filter(|k| at[*k].live && !walls[*k].is_empty()).partition(|k| !walls[*k].bends());
        let found: Vec<(Vec<Touch>, f32)> = split(wide, prev.len(), &|i| {
            let step = len(v[i]) * h;
            let (mut out, mut room) = (Vec::new(), far);
            let skip = free[i] - pace > step + d * 1.5;
            for k in limp.iter().chain(if skip { &[] } else { &hard[..] }).copied() {
                let w = &walls[k];
                let Some(t) = w.feel(k as u32, &at[k], prev[i], x[i], far + step, d * 0.5) else { continue };
                if !w.bends() {
                    room = room.min(t.gap.max(0.0));
                }
                if t.gap < d * 1.5 + step {
                    let aside = madd(x[i], t.n, (d * 0.5 - t.gap).max(0.0));
                    out.push(t);
                    if t.gap < d * 0.6
                        && let Some(s) = w.feel(k as u32, &at[k], aside, aside, d * 1.5, d * 0.5).filter(|s| dot(s.n, t.n) < 0.8)
                    {
                        out.push(s);
                    }
                }
            }
            (out, if skip { free[i] - pace } else { room })
        });
        let (hits, free): (Vec<Vec<Touch>>, Vec<f32>) = found.into_iter().unzip();
        self.free = free;
        hits
    }
}
