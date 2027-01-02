use crate::cloth_feel::{Layer, Press, layers, touches, untangle};
use crate::wall::{Place, Wall};
use engine_core_base::fm;
use engine_core_mesh::noise;
use engine_core_mesh::v::*;
use std::collections::{BTreeMap, BinaryHeap};

const SUB: usize = 12;

#[derive(Clone, Copy, Debug)]
pub struct Fabric {
    pub stiff: f32,
    pub weight: f32,
    pub thick: f32,
    pub grip: f32,
}

pub struct Pin {
    pub who: Vec<(u32, V3)>,
    pub from: f32,
    pub until: f32,
    pub lead: Option<u32>,
    pub on: bool,
}

pub type Link = (u32, u32, f32);

pub struct Cloth {
    pub rest: Vec<V3>,
    pub tris: Vec<[u32; 3]>,
    pub x: Vec<V3>,
    pub v: Vec<V3>,
    pub pull: Vec<Link>,
    fold: Vec<Link>,
    leash: Vec<Link>,
    pub pins: Vec<Pin>,
    pub fixed: Vec<bool>,
    pub of: Fabric,
    pub edge: f32,
    mass: f32,
    pub landed: bool,
    pub stretch: f32,
    pub back: Vec<(V3, V3)>,
    quiet: f32,
    press: Vec<V3>,
    beat: u32,
    knots: Vec<Layer>,
}

pub struct Air {
    pub wind: V3,
    pub gust: f32,
    pub ground: Option<f32>,
}

pub fn far(n: usize, edges: &[Link], from: impl Iterator<Item = u32>) -> Vec<Link> {
    let mut next: Vec<Vec<(u32, f32)>> = vec![Vec::new(); n];
    edges.iter().for_each(|(a, b, l)| { next[*a as usize].push((*b, *l)); next[*b as usize].push((*a, *l)); });
    let mut best = vec![(f32::INFINITY, 0u32); n];
    let mut heap: BinaryHeap<(std::cmp::Reverse<u64>, u32)> = BinaryHeap::new();
    for i in from {
        best[i as usize] = (0.0, i);
        heap.push((std::cmp::Reverse(0), i));
    }
    while let Some((std::cmp::Reverse(d), i)) = heap.pop() {
        let d = d as f32 * 1e-6;
        if d > best[i as usize].0 + 2e-6 {
            continue;
        }
        for (j, l) in &next[i as usize] {
            if best[i as usize].0 + l < best[*j as usize].0 - 1e-6 {
                best[*j as usize] = (best[i as usize].0 + l, best[i as usize].1);
                heap.push((std::cmp::Reverse((best[*j as usize].0 * 1e6) as u64), *j));
            }
        }
    }
    best.iter().enumerate().filter(|(_, b)| b.0.is_finite() && b.0 > 0.0).map(|(i, b)| (i as u32, b.1, b.0 * 1.01)).collect()
}

pub fn gusts(pos: &[V3], vel: &[V3], tris: &[[u32; 3]], air: &Air, t: f32, k: f32) -> Vec<V3> {
    let (wind, mut push) = (air.wind, vec![[0f32; 3]; pos.len()]);
    for f in tris {
        let [a, b, c] = f.map(|k| k as usize);
        let area = mul(cross(sub(pos[b], pos[a]), sub(pos[c], pos[a])), 0.5);
        let size = len(area);
        if size < 1e-12 {
            continue;
        }
        let nn = mul(area, 1.0 / size);
        let p = pos[a];
        let puff = 1.0 + air.gust * 1.6 * noise::perlin([p[0] * 1.3 - t * 1.7 * wind[0].signum(), p[1] * 1.3 + t * 0.6, p[2] * 1.3 - t * 1.4], 5);
        let rel = sub(mul(wind, puff), mul(add(add(vel[a], vel[b]), vel[c]), 1.0 / 3.0));
        let force = mul(nn, dot(rel, nn) * len(rel).max(0.6) * size * 0.75);
        let dv = mul(force, k / 3.0);
        [a, b, c].iter().for_each(|i| push[*i] = add(push[*i], dv));
    }
    push
}

impl Cloth {
    pub fn new(rest: Vec<V3>, tris: Vec<[u32; 3]>, pins: Vec<Pin>, mut of: Fabric) -> Cloth {
        let mut sides: BTreeMap<(u32, u32), Vec<u32>> = BTreeMap::new();
        for t in &tris {
            (0..3).for_each(|k| sides.entry((t[k].min(t[(k + 1) % 3]), t[k].max(t[(k + 1) % 3]))).or_default().push(t[(k + 2) % 3]));
        }
        let gap = |a: u32, b: u32| dist(rest[a as usize], rest[b as usize]);
        let mut pull: Vec<Link> = sides.keys().map(|(a, b)| (*a, *b, gap(*a, *b))).collect();
        let fold: Vec<Link> = sides.values().filter_map(|v| match v[..] { [c, d] if c != d => Some((c, d, gap(c, d))), _ => None }).collect();
        pull.sort_by_key(|e| noise::hash3(e.0 as i32, e.1 as i32, 3, 9));
        let edge = pull.iter().map(|e| e.2).sum::<f32>() / pull.len().max(1) as f32;
        let area: f32 = tris.iter().map(|t| len(cross(sub(rest[t[1] as usize], rest[t[0] as usize]), sub(rest[t[2] as usize], rest[t[0] as usize]))) * 0.5).sum();
        of.thick = of.thick.max(edge * 0.12).max(0.0015);
        let n = rest.len();
        Cloth { x: rest.clone(), v: vec![[0.0; 3]; n], fixed: vec![false; n], leash: Vec::new(), pins, mass: of.weight * area / n.max(1) as f32, of, edge, landed: false, stretch: 1.0, back: Vec::new(), quiet: 0.0, press: Vec::new(), beat: 0, knots: Vec::new(), pull, fold, rest, tris }
    }

    pub fn carry(&mut self, now: &Xf, next: &Xf, dt: f32) {
        for (i, p) in self.rest.iter().enumerate() {
            let (a, b) = (now.point(*p), next.point(*p));
            (self.x[i], self.v[i]) = (b, mul(sub(b, a), 1.0 / dt));
        }
    }

    fn grip(&mut self, t: f32, own: &Xf, leads: &[Place]) -> bool {
        let mut changed = false;
        for p in &mut self.pins {
            let on = t >= p.from && t < p.until;
            if on == p.on {
                continue;
            }
            (p.on, changed) = (on, true);
            if on && p.from > 0.0 {
                let back = p.lead.map_or(*own, |k| leads[k as usize].now).inverse().unwrap_or(Xf::ID);
                p.who.iter_mut().for_each(|(i, q)| *q = back.point(self.x[*i as usize]));
            }
        }
        if changed {
            self.fixed.fill(false);
            self.pins.iter().filter(|p| p.on).flat_map(|p| &p.who).for_each(|(i, _)| self.fixed[*i as usize] = true);
            self.leash = far(self.x.len(), &self.pull, (0..self.x.len() as u32).filter(|i| self.fixed[*i as usize]));
        }
        changed
    }

    fn links(x: &mut [V3], fixed: &[bool], l: &[Link], k: f32) {
        for (a, b, rest) in l {
            let (a, b) = (*a as usize, *b as usize);
            let (wa, wb) = match (fixed[a], fixed[b]) { (true, true) => continue, (true, false) => (0.0, 1.0), (false, true) => (1.0, 0.0), _ => (0.5, 0.5) };
            let d = sub(x[b], x[a]);
            let len = fm::sqrtf(dot(d, d));
            if len > 1e-12 {
                let c = (len - rest) / len * k;
                x[a] = madd(x[a], d, c * wa);
                x[b] = madd(x[b], d, -c * wb);
            }
        }
    }

    fn limit(x: &mut [V3], fixed: &[bool], l: &[Link], most: f32, back: bool) -> bool {
        let mut any = false;
        for k in 0..l.len() {
            let (a, b, rest) = l[if back { l.len() - 1 - k } else { k }];
            let (a, b) = (a as usize, b as usize);
            let (d, want) = (sub(x[b], x[a]), rest * most);
            let far = dot(d, d);
            if far <= want * want {
                continue;
            }
            let (wa, wb) = match (fixed[a], fixed[b]) { (true, true) => continue, (true, false) => (0.0, 1.0), (false, true) => (1.0, 0.0), _ => (0.5, 0.5) };
            let l = fm::sqrtf(far);
            let c = (l - want) / l;
            (x[a], x[b], any) = (madd(x[a], d, c * wa), madd(x[b], d, -c * wb), true);
        }
        any
    }

    fn press(x: &mut [V3], prev: &[V3], fixed: &[bool], c: &Press, grip: f32, thick: f32, (u, step): (f32, f32)) -> Option<(V3, V3)> {
        let who = || c.who.iter().zip(c.share).filter(|(i, s)| *s > 0.0 && !fixed[**i as usize]).map(|(i, s)| (*i as usize, s));
        let give: f32 = who().map(|(_, s)| s * s).sum();
        if give < 1e-6 {
            return None;
        }
        let at = |l: &[V3]| c.who.iter().zip(c.share).fold([0.0; 3], |a, (i, s)| madd(a, l[*i as usize], s));
        let (p, q) = (at(x), lerp(c.from, c.to, u));
        let gap = dot(sub(p, q), c.n);
        let deep = (thick - gap).max((thick + c.pad - gap) * 0.06);
        if deep <= 0.0 {
            return None;
        }
        let ride = mul(sub(c.to, c.from), step);
        let slip = sub(sub(madd(p, c.n, deep), at(prev)), ride);
        let side = sub(slip, mul(c.n, dot(slip, c.n)));
        let l = len(side);
        let drag = if l > 1e-9 { -((grip * deep.max(1e-5) * 3.0) / l).min(1.0) } else { 0.0 };
        let by = add(mul(c.n, deep), mul(side, drag));
        who().for_each(|(i, s)| x[i] = madd(x[i], by, s / give));
        Some((q, mul(by, 1.0 / give)))
    }

    fn apart(&mut self, prev: &[V3], l: &[Layer]) {
        let gap = self.edge * 0.86;
        for (a, b) in l.iter().map(|p| (p.0 as usize, p.1 as usize)) {
            let (wa, wb) = match (self.fixed[a], self.fixed[b]) { (true, true) => continue, (true, false) => (0.0, 1.0), (false, true) => (1.0, 0.0), _ => (0.5, 0.5) };
            let (d, d0) = (sub(self.x[b], self.x[a]), sub(prev[b], prev[a]));
            let (l, l0) = (len(d), len(d0));
            let by = if l0 > 1e-9 && dot(d, d0) < 0.0 && dot(d, d) - (dot(d, d0) / l0).powi(2) < gap * gap * 0.5 {
                mul(d0, (l0.min(gap) - dot(d, d0) / l0) / l0)
            } else if l < gap && l > 1e-9 {
                mul(d, (gap - l) / l)
            } else {
                continue;
            };
            let rub = mul(sub(d, d0), -0.06);
            let by = add(by, sub(rub, mul(d, dot(rub, d) / (l * l).max(1e-12))));
            self.x[a] = madd(self.x[a], by, -wa);
            self.x[b] = madd(self.x[b], by, wb);
        }
    }

    pub fn step(&mut self, t: f32, dt: f32, own: (&Xf, &Xf), walls: &[Wall], at: &[Place], skip: u32, leads: &[Place], air: &Air) -> bool {
        let changed = self.grip(t, own.0, leads);
        if !changed && self.speed() < 0.03 && self.landed && air.wind == [0.0; 3] && !self.stirred(walls, at, leads) {
            self.quiet += dt;
        } else {
            self.quiet = 0.0;
        }
        if self.quiet > 0.25 {
            self.v.fill([0.0; 3]);
            self.back.iter_mut().for_each(|b| *b = ([0.0; 3], [0.0; 3]));
            return true;
        }
        let mut near = layers(self, dt);
        self.beat += 1;
        if !near.is_empty() && self.beat % if self.knots.is_empty() { 8 } else { 3 } == 0 {
            self.knots = untangle(self);
            near = layers(self, dt);
        }
        if !self.knots.is_empty() {
            near.retain(|p| self.knots.binary_search(p).is_err());
        }
        let calm = near.is_empty() && self.leash.is_empty() && self.speed() < 4.0;
        let subs = if calm { SUB / 2 } else { SUB };
        let h = dt / subs as f32;
        let hits = touches(self, walls, at, skip, dt);
        let push = gusts(&self.x, &self.v, &self.tris, air, t, h / self.mass);
        let pace = fm::sqrtf(self.v.iter().map(|v| dot(*v, *v)).sum::<f32>() / self.x.len().max(1) as f32);
        let keep = (1.0 - 0.6 * h) * if self.landed && pace < 0.06 && air.wind == [0.0; 3] { if calm { 0.94 } else { 0.97 } } else { 1.0 };
        let bend = (0.002 + 0.25 * self.of.stiff * self.of.stiff) * (SUB / subs) as f32;
        let bend = bend.min(0.5);
        let n = self.x.len();
        let mut touched = false;
        self.back.clear();
        self.back.resize(walls.len(), ([0.0; 3], [0.0; 3]));
        for s in 0..subs {
            let u = (s + 1) as f32 / subs as f32;
            let prev = self.x.clone();
            for i in (0..n).filter(|i| !self.fixed[*i]) {
                let mut v = add(self.v[i], push[i]);
                v[1] -= 9.81 * h;
                let l = len(v);
                if l > 25.0 {
                    v = mul(v, 25.0 / l);
                }
                self.x[i] = madd(self.x[i], v, h);
            }
            for p in self.pins.iter().filter(|p| p.on) {
                let to = p.lead.map_or(own.1, |k| &leads[k as usize].next);
                p.who.iter().for_each(|(i, q)| self.x[*i as usize] = lerp(self.x[*i as usize], to.point(*q), 1.0 / (subs - s) as f32));
            }
            Self::links(&mut self.x, &self.fixed, &self.pull, 1.0);
            Self::links(&mut self.x, &self.fixed, &self.fold, bend);
            for (i, p, most) in &self.leash {
                let d = sub(self.x[*i as usize], self.x[*p as usize]);
                let l = len(d);
                if l > *most {
                    self.x[*i as usize] = madd(self.x[*p as usize], d, most / l);
                }
            }
            self.apart(&prev, &near);
            for c in &hits {
                if let Some((q, by)) = Self::press(&mut self.x, &prev, &self.fixed, c, self.of.grip * walls[c.wall as usize].grip * 1.4, self.of.thick, (u, 1.0 / subs as f32)) {
                    let p = &mut self.back[c.wall as usize];
                    let j = mul(by, -self.mass / h);
                    (p.0, p.1) = (add(p.0, j), add(p.1, cross(q, j)));
                }
            }
            if let Some(g) = air.ground {
                for i in (0..n).filter(|i| !self.fixed[*i]) {
                    if self.x[i][1] < g + self.of.thick {
                        let p = lerp(self.x[i], prev[i], 0.6);
                        self.x[i] = [p[0], g + self.of.thick, p[2]];
                        touched = true;
                    }
                }
            }
            for k in 0..10 {
                if !Self::limit(&mut self.x, &self.fixed, &self.pull, 1.05, k % 2 == 1) {
                    break;
                }
            }
            (0..if near.len() > n / 2 { 4 } else { 1 }).for_each(|_| self.apart(&prev, &near));
            if let Some(g) = air.ground {
                (0..n).filter(|i| !self.fixed[*i]).for_each(|i| self.x[i][1] = self.x[i][1].max(g + self.of.thick));
            }
            for i in 0..n {
                self.v[i] = mul(sub(self.x[i], prev[i]), keep / h);
            }
        }
        touched |= hits.iter().any(|c| c.share[0] == 1.0 && dot(sub(self.x[c.who[0] as usize], c.to), c.n) < self.of.thick * 1.05);
        self.landed |= touched;
        self.stretch = self.longest();
        touched
    }

    pub fn soak(&mut self, dry: &Fabric, wet: f32) {
        self.mass *= (1.0 + 1.2 * wet) * dry.weight / self.of.weight;
        self.of = Fabric { stiff: dry.stiff * (1.0 - 0.8 * wet), weight: dry.weight * (1.0 + 1.2 * wet), thick: self.of.thick, grip: dry.grip * (1.0 + 0.9 * wet) };
    }

    fn stirred(&self, walls: &[Wall], at: &[Place], leads: &[Place]) -> bool {
        if self.pins.iter().any(|p| p.on && p.lead.is_some_and(|k| leads[k as usize].now != leads[k as usize].next)) {
            return true;
        }
        let (lo, hi) = self.x.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), p| (vmin(l, *p), vmax(h, *p)));
        walls.iter().zip(at).filter(|(w, p)| !w.limp && !w.is_empty() && (w.bends() || p.now != p.next)).any(|(w, p)| {
            let (l, h) = w.bounds();
            let (a, b) = (0..8).map(|i| p.next.point([0, 1, 2].map(|a| if i >> a & 1 == 0 { l[a] } else { h[a] }))).fold(([f32::MAX; 3], [f32::MIN; 3]), |(l, h), p| (vmin(l, p), vmax(h, p)));
            (0..3).all(|k| a[k] < hi[k] + 0.1 && b[k] > lo[k] - 0.1)
        })
    }

    pub fn nudge(&mut self, who: [(u32, f32); 3], push: V3) {
        self.press.resize(self.x.len(), [0.0; 3]);
        who.iter().for_each(|(i, s)| self.press[*i as usize] = madd(self.press[*i as usize], push, s / self.mass.max(1e-9)));
    }

    pub fn yield_now(&mut self) {
        for (i, by) in self.press.iter_mut().enumerate() {
            let l = len(*by);
            if l > 0.0 && !self.fixed[i] {
                self.v[i] = madd(self.v[i], *by, (0.3 / l).min(1.0));
                self.quiet = 0.0;
            }
            *by = [0.0; 3];
        }
    }

    pub fn mass(&self) -> f32 {
        self.mass.max(1e-9)
    }

    pub fn longest(&self) -> f32 {
        let mut l: Vec<f32> = self.pull.iter().map(|(a, b, r)| dist(self.x[*a as usize], self.x[*b as usize]) / r.max(1e-9)).collect();
        let k = l.len() * 99 / 100;
        if l.is_empty() { 1.0 } else { *l.select_nth_unstable_by(k, f32::total_cmp).1 }
    }

    pub fn speed(&self) -> f32 {
        self.v.iter().map(|v| len(*v)).fold(0.0, f32::max)
    }
}
