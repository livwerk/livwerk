use crate::body::Body;
use crate::cord::Frame;
use crate::wall::{Place, Touch, Wall};
use engine_core_base::fm;
use engine_core_mesh::v::*;

const SUB: usize = 8;
const PASS: usize = 6;

#[derive(Clone, Copy, Debug)]
pub struct Cord {
    pub length: f32,
    pub radius: f32,
    pub links: usize,
    pub stiff: f32,
    pub damp: f32,
    pub grip: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct End {
    pub lead: u32,
    pub at: V3,
}

pub struct Rope {
    pub x: Vec<V3>,
    pub v: Vec<V3>,
    pub ends: [Option<End>; 2],
    pub of: Cord,
    pub rest: f32,
    pub cuts: Vec<(f32, usize)>,
    pub parts: Vec<(usize, usize)>,
    pub on: Vec<Option<(u32, V3)>>,
    pub worst: f32,
    up: V3,
}

pub fn lay(a: V3, b: V3, long: f32, links: usize) -> Vec<V3> {
    let (d, flat) = (dist(a, b), sub(b, a));
    if long <= d * 1.0001 {
        return (0..=links).map(|i| lerp(a, b, i as f32 / links as f32)).collect();
    }
    let wide = fm::sqrtf(flat[0] * flat[0] + flat[2] * flat[2]);
    let (mut low, mut high) = (0f32, long);
    let bow = |s: f32, u: f32| { let p = lerp(a, b, u); let k = 4.0 * u * (1.0 - u) * s; [p[0], p[1] - k, p[2]] };
    let length = |s: f32| (0..64).map(|i| dist(bow(s, i as f32 / 64.0), bow(s, (i + 1) as f32 / 64.0))).sum::<f32>();
    for _ in 0..40 {
        let m = (low + high) * 0.5;
        if length(m) < long { low = m } else { high = m }
    }
    let side = if wide < long * 0.05 { mul(perp(Y), long * 0.04) } else { [0.0; 3] };
    let fine: Vec<V3> = (0..=links * 8).map(|i| { let u = i as f32 / (links * 8) as f32; madd(bow(low, u), side, 4.0 * u * (1.0 - u)) }).collect();
    even(&fine, links)
}

pub fn even(p: &[V3], links: usize) -> Vec<V3> {
    let mut far = vec![0f32];
    p.windows(2).for_each(|w| far.push(far[far.len() - 1] + dist(w[0], w[1])));
    let all = far[far.len() - 1];
    let mut k = 0;
    (0..=links).map(|i| {
        let s = all * i as f32 / links as f32;
        while k + 2 < far.len() && far[k + 1] < s {
            k += 1;
        }
        lerp(p[k], p[k + 1], ((s - far[k]) / (far[k + 1] - far[k]).max(1e-9)).clamp(0.0, 1.0))
    }).collect()
}

fn turned(v: V3, from: V3, to: V3) -> V3 {
    let (axis, c) = (cross(from, to), dot(from, to));
    if c < -0.9999 {
        return mul(v, -1.0);
    }
    add(add(mul(v, c), cross(axis, v)), mul(axis, dot(axis, v) / (1.0 + c)))
}

impl Rope {
    pub fn new(x: Vec<V3>, ends: [Option<End>; 2], of: Cord, cuts: Vec<(f32, usize)>) -> Rope {
        let n = x.len();
        let way = norm_or(sub(x[1], x[0]), Y);
        Rope { v: vec![[0.0; 3]; n], ends, rest: of.length / (n - 1) as f32, of, cuts, parts: vec![(0, n - 1)], on: vec![None; n], worst: 1.0, up: perp(way), x }
    }

    pub fn relax(&mut self, a: V3, b: Option<V3>, walls: &[Wall], at: &[Place], ground: Option<f32>) {
        let damp = std::mem::replace(&mut self.of.damp, 4.0);
        let still = |p: V3| (p, p);
        for _ in 0..240 {
            self.step(1.0 / 120.0, [Some(still(a)), b.map(still)], walls, at, ground, [0.0; 3]);
        }
        self.of.damp = damp;
        self.v.fill([0.0; 3]);
        self.worst = 1.0;
    }

    pub fn snip(&mut self, t: f32) {
        while let Some(k) = self.cuts.iter().position(|c| c.0 <= t) {
            let link = self.cuts.remove(k).1;
            if let Some(i) = self.parts.iter().position(|p| p.0 <= link && link < p.1) {
                let (a, b) = self.parts[i];
                self.parts.splice(i..=i, [(a, link), (link + 1, b)]);
            }
        }
    }

    fn whole(&self) -> bool {
        self.parts.len() == 1
    }

    pub fn pull(&self, who: [Option<usize>; 2], spot: [Option<V3>; 2], bodies: &mut [Body], h: f32) -> f32 {
        let (Some(a), Some(b)) = (spot[0], spot[1]) else { return 0.0 };
        if !self.whole() {
            return 0.0;
        }
        let bent: Vec<V3> = (1..self.x.len() - 1).filter(|i| self.on[*i].is_some()).map(|i| self.x[i]).collect();
        let (near, far) = (bent.first().copied().unwrap_or(b), bent.last().copied().unwrap_or(a));
        let middle: f32 = bent.windows(2).map(|w| dist(w[0], w[1])).sum();
        let (la, lb) = (dist(a, near), if bent.is_empty() { 0.0 } else { dist(b, far) });
        let over = la + middle + lb - self.of.length;
        if over <= 0.0 {
            return 0.0;
        }
        let (da, db) = (mul(sub(near, a), 1.0 / la.max(1e-9)), mul(sub(far, b), 1.0 / dist(b, far).max(1e-9)));
        let ends = [(who[0], a, da), (who[1], b, db)];
        let give: f32 = ends.iter().filter_map(|(k, p, d)| Some(bodies[(*k)?].give(*p, *d))).sum();
        if give <= 0.0 {
            return 0.0;
        }
        let j = over / give;
        for (k, p, d) in ends {
            if let Some(k) = k {
                bodies[k].shove(p, mul(d, j), h);
            }
        }
        j / (h * h)
    }

    fn hold(&mut self, i: usize, j: usize, want: f32, only: bool, k: f32, fixed: &dyn Fn(usize) -> bool) {
        let (a, b) = match (fixed(i), fixed(j)) { (true, true) => return, (true, false) => (0.0, 1.0), (false, true) => (1.0, 0.0), _ => (0.5, 0.5) };
        let d = sub(self.x[j], self.x[i]);
        let l = len(d);
        if l < 1e-9 || only && l >= want {
            return;
        }
        let c = mul(d, (l - want) / l * k);
        self.x[i] = madd(self.x[i], c, a);
        self.x[j] = madd(self.x[j], c, -b);
    }

    pub fn step(&mut self, dt: f32, tied: [Option<(V3, V3)>; 2], walls: &[Wall], at: &[Place], ground: Option<f32>, wind: V3) {
        let (n, h, r) = (self.x.len(), dt / SUB as f32, self.of.radius);
        let fixed = |i: usize| i == 0 && tied[0].is_some() || i == n - 1 && tied[1].is_some();
        let mut hits: Vec<(usize, f32, Touch)> = Vec::new();
        let base = r + self.rest * 0.6 + 0.005;
        let bare = ((r * 5.0 / self.rest).ceil() as usize).max(1) * 2;
        let blow = 5.1e-4 / r.max(2e-4) * h;
        for (k, w) in walls.iter().enumerate().filter(|(k, w)| !w.is_empty() && at[*k].live) {
            for i in (0..n * 2 - 1).filter(|i| !(tied[0].is_some() && *i < bare || tied[1].is_some() && i + bare > n * 2 - 2)) {
                let (a, s) = (i / 2, (i % 2) as f32 * 0.5);
                let m = |l: &[V3]| if s > 0.0 { lerp(l[a], l[a + 1], 0.5) } else { l[a] };
                let (p, v) = (m(&self.x), m(&self.v));
                hits.extend(w.feel(k as u32, &at[k], p, madd(p, v, dt), base + len(v) * dt, r).map(|t| (a, s, t)));
            }
        }
        let keep = (1.0 - self.of.damp * h).max(0.0);
        for s in 0..SUB {
            let prev = self.x.clone();
            let u = (s + 1) as f32 / SUB as f32;
            for i in 0..n {
                self.v[i][1] -= 9.81 * h;
                let rel = sub(wind, self.v[i]);
                self.v[i] = madd(mul(self.v[i], keep), rel, (blow * len(rel)).min(0.3));
                self.x[i] = madd(self.x[i], self.v[i], h);
            }
            for (i, t) in [(0, tied[0]), (n - 1, tied[1])] {
                if let Some((a, b)) = t {
                    self.x[i] = lerp(a, b, u);
                }
            }
            for p in 0..PASS {
                for k in 0..self.parts.len() {
                    let (a, b) = self.parts[k];
                    for q in a..b {
                        let i = if p % 2 == 0 { q } else { a + b - 1 - q };
                        self.hold(i, i + 1, self.rest, false, 1.0, &fixed);
                    }
                    for i in a..b.saturating_sub(1) {
                        self.hold(i, i + 2, self.rest * (1.4 + 0.58 * self.of.stiff), true, 0.02 + 0.6 * self.of.stiff, &fixed);
                    }
                    for e in [a, b] {
                        if !fixed(e) {
                            continue;
                        }
                        let root = self.x[e];
                        for i in (a..=b).filter(|i| !fixed(*i)) {
                            let (d, far) = (sub(self.x[i], root), self.rest * i.abs_diff(e) as f32);
                            let l = len(d);
                            if l > far {
                                self.x[i] = madd(root, d, far / l);
                            }
                        }
                    }
                }
                for (i, s, t) in &hits {
                    self.bump(*i, *s, t, &prev, u, walls[t.wall as usize].grip, p + 1 == PASS, &fixed);
                }
                if let Some(g) = ground {
                    for i in (0..n).filter(|i| !fixed(*i)) {
                        if self.x[i][1] < g + r {
                            let q = lerp(self.x[i], prev[i], if p + 1 == PASS { (self.of.grip * 1.2).min(1.0) } else { 0.0 });
                            self.x[i] = [q[0], g + r, q[2]];
                        }
                    }
                }
            }
            for i in 0..n {
                self.v[i] = mul(sub(self.x[i], prev[i]), 1.0 / h);
                let l = len(self.v[i]);
                if l > 40.0 {
                    self.v[i] = mul(self.v[i], 40.0 / l);
                }
            }
        }
        self.on.fill(None);
        for (i, s, t) in &hits {
            let p = if *s > 0.0 { lerp(self.x[*i], self.x[*i + 1], 0.5) } else { self.x[*i] };
            if dot(sub(p, t.to), t.n) < r * 1.15 + 1e-4 {
                self.on[*i] = Some((t.wall, t.n));
            }
        }
        self.worst = self.worst.max(self.stretch());
    }

    fn bump(&mut self, i: usize, s: f32, t: &Touch, prev: &[V3], u: f32, grip: f32, rub: bool, fixed: &dyn Fn(usize) -> bool) {
        let who = if s > 0.0 { [Some((i, 0.5)), Some((i + 1, 0.5))] } else { [Some((i, 1.0)), None] };
        let give: f32 = who.iter().flatten().filter(|x| !fixed(x.0)).map(|x| x.1 * x.1).sum();
        if give <= 0.0 {
            return;
        }
        let at = |l: &[V3]| who.iter().flatten().fold([0.0; 3], |a, (i, s)| madd(a, l[*i], *s));
        let p = at(&self.x);
        let deep = self.of.radius - dot(sub(p, lerp(t.from, t.to, u)), t.n);
        if deep <= 0.0 {
            return;
        }
        let mut by = mul(t.n, deep);
        if rub {
            let slip = sub(sub(add(p, by), at(prev)), mul(sub(t.to, t.from), 1.0 / SUB as f32));
            let side = sub(slip, mul(t.n, dot(slip, t.n)));
            let l = len(side);
            if l > 1e-9 {
                by = madd(by, side, -(self.of.grip * grip * (deep + 2e-5) * 3.0 / l).min(1.0));
            }
        }
        who.iter().flatten().filter(|x| !fixed(x.0)).for_each(|(i, s)| self.x[*i] = madd(self.x[*i], by, s / give));
    }

    pub fn stretch(&self) -> f32 {
        let (mut own, mut want) = (0f32, 0f32);
        for (a, b) in &self.parts {
            own += self.x[*a..=*b].windows(2).map(|w| dist(w[0], w[1])).sum::<f32>();
            want += (b - a) as f32 * self.rest;
        }
        if want > 0.0 { own / want } else { 1.0 }
    }

    pub fn frames(&mut self, joints: &[usize]) -> Vec<Vec<Frame>> {
        let n = self.x.len();
        let first = norm_or(sub(self.x[1], self.x[0]), Y);
        self.up = norm_or(sub(self.up, mul(first, dot(self.up, first))), perp(first));
        let mut up = self.up;
        let mut was = first;
        let (mut out, mut from) = (Vec::new(), 0);
        for to in joints.iter().copied().chain([n - 1]) {
            let split = |k: usize| self.parts.iter().any(|p| p.1 == k && k < n - 1);
            let mut line: Vec<V3> = self.x[from..=to].to_vec();
            if from > 0 {
                let k = from - 1;
                let p = if split(k) { madd(self.x[from], norm_or(sub(self.x[from], self.x[(from + 1).min(n - 1)]), Y), self.rest * 0.5) } else { lerp(self.x[k], self.x[from], 0.5) };
                line.insert(0, p);
            }
            if to < n - 1 {
                line.push(if split(to) { madd(self.x[to], norm_or(sub(self.x[to], self.x[to.saturating_sub(1)]), Y), self.rest * 0.5) } else { lerp(self.x[to], self.x[to + 1], 0.5) });
            }
            let m = line.len();
            out.push((0..m).map(|i| {
                let along = norm_or(sub(line[(i + 1).min(m - 1)], line[i.saturating_sub(1)]), was);
                up = norm_or(turned(up, was, along), perp(along));
                was = along;
                Frame { at: line[i], along, up }
            }).collect());
            from = to + 1;
        }
        out
    }
}
