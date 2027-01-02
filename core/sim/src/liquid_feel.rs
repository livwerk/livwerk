use crate::body::Body;
use crate::liquid::{Kick, Liquid, Mark};
use crate::near::split;
use crate::wall::{Place, Touch, Wall};
use engine_core_mesh::noise::hash3;
use engine_core_mesh::v::*;

pub const FREE: u32 = u32::MAX;

pub struct Bump {
    pub who: u32,
    pub t: Touch,
    pub body: u32,
    spot: V3,
    dir: V3,
    sum: f32,
    pad: f32,
}

impl Bump {
    fn now(&self, bodies: &[Body]) -> (V3, V3) {
        match bodies.get(self.body as usize) {
            Some(b) => (b.pose.point(self.spot), norm_or(b.pose.dir(self.dir), Y)),
            None => (self.t.to, self.t.n),
        }
    }
}

pub struct Guests<'a> {
    pub whose: &'a [Option<usize>],
    pub bodies: &'a mut [Body],
}

impl Liquid {
    pub(crate) fn load(&self, walls: &[Wall], guests: &Guests) -> Vec<(u32, usize, V3)> {
        let inside: Vec<(usize, Xf, (V3, V3))> = guests.whose.iter().zip(walls).filter_map(|(k, w)| { let b = &guests.bodies[(*k)?]; b.held.then(|| Some(((*k)?, b.pose.inverse()?, w.bounds())))? }).collect();
        if inside.is_empty() {
            return Vec::new();
        }
        (0..self.x.len()).filter_map(|i| inside.iter().find(|(_, back, (lo, hi))| { let p = back.point(self.x[i]); (0..3).all(|a| p[a] > lo[a] && p[a] < hi[a]) }).map(|b| (self.id[i], b.0, self.v[i]))).collect()
    }

    pub(crate) fn unload(&self, load: &[(u32, usize, V3)], dt: f32, bodies: &mut [Body]) {
        if load.is_empty() {
            return;
        }
        let mut spot = vec![u32::MAX; self.made as usize];
        self.id.iter().enumerate().for_each(|(i, id)| spot[*id as usize] = i as u32);
        for (id, b, was) in load {
            if let Some(v) = self.v.get(spot[*id as usize] as usize) {
                let gain = madd(sub(*v, *was), Y, 9.81 * dt);
                bodies[*b].bear(self.x[spot[*id as usize] as usize], mul(gain, -self.weight()));
            }
        }
    }

    fn grasp(&self, walls: &[Wall], at: &[Place], who: &[usize], a: V3, b: V3, reach: f32, step: f32, out: &mut Vec<Touch>) -> f32 {
        let d = self.of.grain;
        let mut room = reach;
        for k in who.iter().copied() {
            let w = &walls[k];
            let pad = w.pad * 0.5;
            let Some(t) = w.feel(k as u32, &at[k], a, b, reach + step + pad, d * 0.5) else { continue };
            let gap = t.gap - pad;
            room = room.min(gap.max(0.0));
            if gap < d * 1.5 + step {
                let aside = madd(b, t.n, (d - gap).max(0.0));
                out.push(t);
                if gap < d * 0.6 && pad <= 0.0
                    && let Some(s) = w.feel(k as u32, &at[k], aside, aside, d * 1.5, d * 0.5).filter(|s| dot(s.n, t.n) < 0.8)
                {
                    out.push(s);
                }
            }
        }
        room
    }

    pub(crate) fn touch(&mut self, h: f32, walls: &[Wall], at: &[Place], whose: &[Option<usize>], prev: &[V3], x: &[V3], wide: bool) -> Vec<Bump> {
        let d = self.of.grain;
        let far = d * 3.0;
        let set: Vec<bool> = at.iter().zip(walls).map(|(p, w)| p.live && !w.is_empty() && p.now == p.next && !w.bends()).collect();
        if set != self.set {
            self.hold.iter_mut().for_each(|h| *h = None);
            self.free.fill(0.0);
            self.set = set;
        }
        let firm: Vec<usize> = (0..walls.len()).filter(|k| self.set[*k]).collect();
        let loose: Vec<usize> = (0..walls.len()).filter(|k| !self.set[*k] && at[*k].live && !walls[*k].is_empty()).collect();
        let (free, v, hold) = (&self.free, &self.v, &self.hold);
        let found: Vec<(Vec<Touch>, Vec<Touch>, f32, bool)> = split(wide, prev.len(), &|i| {
            let step = len(v[i]) * h;
            let mut more = Vec::new();
            if !loose.is_empty() {
                self.grasp(walls, at, &loose, prev[i], x[i], d * 1.6, step, &mut more);
            }
            if let Some((_, l)) = hold[i].as_ref().filter(|h| dist(h.0, x[i]) < d * 0.4) {
                return (l.clone(), more, free[i], false);
            }
            if free[i] > step + d * 1.5 {
                return (Vec::new(), more, free[i], false);
            }
            let mut own = Vec::new();
            let room = self.grasp(walls, at, &firm, prev[i], x[i], if hold[i].is_some() { d * 1.6 } else { far }, step, &mut own);
            (own, more, room, true)
        });
        let mut out = Vec::new();
        for (i, (own, more, free, fresh)) in found.into_iter().enumerate() {
            self.free[i] = free;
            out.extend(own.iter().chain(&more).map(|t| {
                let (w, body) = (t.wall as usize, whose.get(t.wall as usize).copied().flatten().map_or(FREE, |k| k as u32));
                let (spot, dir) = if body == FREE { ([0.0; 3], Y) } else { (at[w].back[1].point(t.to), at[w].back[1].dir(t.n)) };
                Bump { who: i as u32, t: *t, body, spot, dir, sum: 0.0, pad: walls[w].pad * 0.5 }
            }));
            if fresh {
                self.hold[i] = (!own.is_empty()).then(|| (x[i], own));
            }
        }
        out
    }

    pub(crate) fn keep(&self, x: &mut [V3], bumps: &mut [Bump], bodies: &mut [Body], ground: Option<f32>, h: f32) {
        let (d, light) = (self.of.grain, 1.0 / self.weight());
        for b in bumps {
            let i = b.who as usize;
            let (q, n) = b.now(bodies);
            let deep = d * 0.5 + b.pad - dot(sub(x[i], q), n);
            if deep <= 0.0 {
                continue;
            }
            if b.body == FREE {
                x[i] = madd(x[i], n, deep);
                b.sum += deep;
                continue;
            }
            let g = &mut bodies[b.body as usize];
            let j = deep / (light + g.give(q, n));
            x[i] = madd(x[i], n, j * light);
            if !g.held {
                g.shove(q, mul(n, -j), h);
            }
        }
        if let Some(g) = ground {
            x.iter_mut().for_each(|p| p[1] = p[1].max(g + d * 0.5));
        }
    }

    pub(crate) fn rub(&mut self, x: &[V3], v: &mut [V3], bumps: &[Bump], guests: &mut Guests, walls: &[Wall], at: &[Place], slows: &[f32], ground: Option<f32>, h: f32) {
        let (d, mass) = (self.of.grain, self.weight());
        for b in bumps {
            let i = b.who as usize;
            let (q, n) = b.now(guests.bodies);
            let gap = dot(sub(x[i], q), n) - b.pad;
            if gap > d * 0.75 {
                continue;
            }
            let ride = mul(if b.body == FREE { sub(b.t.to, b.t.from) } else { sub(q, guests.bodies[b.body as usize].was.point(b.spot)) }, 1.0 / h);
            let rel = sub(v[i], ride);
            let out = dot(rel, n);
            let side = sub(rel, mul(n, out));
            let stuck = if b.pad > 0.0 { slows[i] * (1.0 - 14.0 * h).max(0.5) } else if len(side) < 0.012 * self.of.cling { 0.5 } else { slows[i] };
            let hold = if out > 0.0 && out < 0.5 { (if b.pad > 0.0 { 6.0 } else { 9.0 }) * self.of.cling * h } else { 0.0 };
            v[i] = add(ride, add(mul(side, stuck), mul(n, out - hold.min(out.max(0.0) + 0.02))));
            let drag = mul(side, (1.0 - stuck) * mass);
            if b.body != FREE {
                let g = &mut guests.bodies[b.body as usize];
                if !g.held {
                    g.kick(q, drag);
                }
            } else if walls[b.t.wall as usize].yields && b.sum > 0.0 {
                self.kicks.push(Kick { wall: b.t.wall, tri: b.t.tri, at: q, push: madd(drag, n, -b.sum * mass / h) });
            }
            if gap < d * 0.6 && out.abs() < 30.0 {
                let id = self.id[i];
                let first = &mut self.hit[id as usize];
                let (came, odd) = (sub(self.v[i], ride), |k: i32| hash3(id as i32, k, 11, 5) as f32 / u32::MAX as f32);
                let into = -dot(came, n);
                if *first == f32::MAX && into > 0.8 && odd(0) < 0.09 {
                    let (a, b) = (perp(n), cross(n, perp(n)));
                    let aside = add(mul(a, odd(2) - 0.5), mul(b, odd(3) - 0.5));
                    v[i] = add(ride, madd(mul(n, into * (0.22 + 0.4 * odd(1))), aside, into * 0.9));
                }
                *first = first.min(self.time);
                self.marks.push(Mark { wall: b.t.wall, tri: b.t.tri, at: at[b.t.wall as usize].back[1].point(b.t.to), who: self.id[i] });
            }
        }
        if let Some(g) = ground {
            for i in (0..x.len()).filter(|i| x[*i][1] < g + d * 0.6) {
                (v[i][0], v[i][2]) = (v[i][0] * slows[i], v[i][2] * slows[i]);
                let first = &mut self.hit[self.id[i] as usize];
                *first = first.min(self.time);
            }
        }
    }
}
