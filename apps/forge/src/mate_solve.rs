use crate::mate::{Body, Gear, P3, Row, Rule, What, World, app, cross, dot, norm, turn};

pub struct Job {
    pub rules: Vec<Rule>,
    pub gears: Vec<Gear>,
    pub pull: Vec<(usize, P3, P3)>,
}

pub const NEAR: f64 = 2e-6;

fn plan(w: &World, pick: &[usize]) -> (Vec<Option<usize>>, usize) {
    let mut at = vec![None; w.bodies.len()];
    let mut n = 0;
    for b in pick {
        if !w.bodies[*b].still {
            at[*b] = Some(n);
            n += 6;
        }
    }
    (at, n)
}

pub fn chol(a: &mut [f64], b: &mut [f64], n: usize) -> bool {
    for j in 0..n {
        for i in j..n {
            let s: f64 = (0..j).map(|k| a[i * n + k] * a[j * n + k]).sum();
            a[i * n + j] -= s;
        }
        let d = a[j * n + j];
        if d <= 0.0 {
            return false;
        }
        let d = d.sqrt();
        for i in j..n {
            a[i * n + j] /= d;
        }
    }
    for i in 0..n {
        let s: f64 = (0..i).map(|k| a[i * n + k] * b[k]).sum();
        b[i] = (b[i] - s) / a[i * n + i];
    }
    for i in (0..n).rev() {
        let s: f64 = (i + 1..n).map(|k| a[k * n + i] * b[k]).sum();
        b[i] = (b[i] - s) / a[i * n + i];
    }
    true
}

fn cost(rows: &[Row]) -> f64 {
    rows.iter().map(|r| r.r * r.r).sum()
}

pub struct Ask<'a> {
    pub pick: &'a [usize],
    pub rows: &'a dyn Fn(&World, &[usize]) -> Vec<Row>,
    pub over: &'a dyn Fn(&World) -> Vec<usize>,
    pub turns: usize,
    pub leap: f64,
}

pub fn relax(mut w: World, ask: &Ask) -> (World, f64) {
    let (at, n) = plan(&w, ask.pick);
    let mut l = 1e-3;
    let mut e = cost(&(ask.rows)(&w, &[]));
    if n == 0 {
        return (w, e);
    }
    for _ in 0..ask.turns {
        if e < 1e-26 {
            break;
        }
        let mut pins: Vec<usize> = Vec::new();
        let mut better = false;
        'pin: for _ in 0..6 {
            let (mut a, mut b) = (vec![0.0; n * n], vec![0.0; n]);
            for r in &(ask.rows)(&w, &pins) {
                for (i, gi) in &r.g {
                    let Some(oi) = at[*i] else { continue };
                    for k in 0..6 {
                        b[oi + k] -= gi[k] * r.r;
                    }
                    for (j, gj) in &r.g {
                        let Some(oj) = at[*j] else { continue };
                        for x in 0..6 {
                            for y in 0..6 {
                                a[(oi + x) * n + oj + y] += gi[x] * gj[y];
                            }
                        }
                    }
                }
            }
            for _ in 0..12 {
                let (mut m, mut s) = (a.clone(), b.clone());
                for i in 0..n {
                    m[i * n + i] += l * a[i * n + i] + l * 1e-3 + 1e-11;
                }
                if chol(&mut m, &mut s, n) {
                    let most = s.iter().fold(0f64, |m, x| m.max(x.abs()));
                    let k = (w.size * ask.leap / most.max(1e-300)).min(1.0);
                    s.iter_mut().for_each(|x| *x *= k);
                    let next = w.moved(&s, &at);
                    let c = cost(&(ask.rows)(&next, &[]));
                    if c < e {
                        better = e - c > e * 1e-9;
                        (w, e) = (next, c);
                        l = (l * 0.12).max(1e-12);
                        break 'pin;
                    }
                    let new: Vec<usize> = (ask.over)(&next).into_iter().filter(|i| !pins.contains(i)).collect();
                    if !new.is_empty() && pins.len() < 32 {
                        pins.extend(new);
                        continue 'pin;
                    }
                }
                l = (l * 7.0).min(1e9);
            }
            break;
        }
        if !better {
            break;
        }
    }
    (w, e)
}

impl Job {
    pub fn hard(&self, w: &World, on: &[bool], inside: &dyn Fn(usize) -> bool, pins: &[usize]) -> Vec<Row> {
        let mut out = Vec::new();
        for (i, r) in self.rules.iter().enumerate().filter(|(i, r)| on[*i] && inside(r.a.body) && inside(r.b.body)) {
            w.lines(r, true, pins.contains(&i), &mut out);
        }
        for g in self.gears.iter().filter(|g| on[g.a] && on[g.b]) {
            if [g.a, g.b].iter().all(|i| inside(self.rules[*i].a.body) && inside(self.rules[*i].b.body)) {
                out.push(w.geared(g, &self.rules));
            }
        }
        out
    }

    fn over(&self, w: &World) -> Vec<usize> {
        (0..self.rules.len()).filter(|i| w.beyond(&self.rules[*i])).collect()
    }

    pub fn miss(&self, w: &World, i: usize) -> f64 {
        let mut out = Vec::new();
        w.rows(&self.rules[i], true, &mut out);
        cost(&out).sqrt()
    }

    fn starts(&self, w: &World, b: usize, on: &[bool], done: &[bool]) -> Vec<Body> {
        let me = w.bodies[b];
        let ways: Vec<(P3, P3)> = self.rules.iter().zip(on).filter(|(r, on)| **on && !matches!(r.what, What::Pin | What::On | What::Tangent | What::Distance | What::Angle)).filter_map(|(r, _)| {
            let (own, far) = if r.a.body == b { (r.a, r.b) } else if r.b.body == b { (r.b, r.a) } else { return None };
            if done.get(far.body) == Some(&false) || far.body == b {
                return None;
            }
            let to = w.bodies.get(far.body).map_or(far.d, |o| app(&o.m, far.d));
            let from = app(&me.m, own.d);
            let sign = match r.what { _ if r.sense != 0.0 => r.sense, What::Mate => -1.0, What::Coaxial | What::Hinge => if dot(from, to) < -1e-9 { -1.0 } else { 1.0 }, What::Align if r.a.kind != crate::mate::Kind::Face => if dot(from, to) < -1e-9 { -1.0 } else { 1.0 }, _ => 1.0 };
            Some((from, to.map(|x| x * sign)))
        }).collect();
        let spun = |m: &Body, w: P3| Body { m: m.m.map(|c| turn(c, w)), ..*m };
        let Some((from, to)) = ways.first() else { return vec![me] };
        let axis = cross(*from, *to);
        let (s, c) = (dot(axis, axis).sqrt(), dot(*from, *to));
        let side = if s > 1e-9 { norm(axis) } else { let p = cross(*from, if from[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [0.0, 0.0, 1.0] }); norm(p) };
        let a = engine_core_base::fm::atan2(s, c);
        let first = spun(&me, side.map(|x| x * a));
        let quarter = std::f64::consts::FRAC_PI_2;
        let mut out = vec![me, first];
        out.extend([2.0, 1.0, -1.0].map(|k| spun(&first, to.map(|x| x * quarter * k))));
        if ways.len() > 1 {
            out.extend([0.5, 1.5, -0.5, -1.5].map(|k| spun(&first, to.map(|x| x * quarter * k))));
        }
        out
    }

    pub fn solve(&self, from: &World, on: &[bool]) -> (World, f64) {
        let n = from.bodies.len();
        let mut w = World { bodies: from.bodies.clone(), size: from.size };
        let mut done: Vec<bool> = w.bodies.iter().map(|b| b.still).collect();
        loop {
            let ties = |b: usize| self.rules.iter().zip(on).filter(|(r, on)| **on && (r.a.body == b && done.get(r.b.body) != Some(&false) || r.b.body == b && done.get(r.a.body) != Some(&false))).map(|(r, _)| match r.what { What::Mate | What::Align | What::Pin => 3, What::Coaxial => 4, What::Hinge | What::Rail => 5, _ => 1 }).sum::<usize>();
            let Some(b) = (0..n).filter(|b| !done[*b]).max_by_key(|b| (ties(*b), usize::MAX - b)) else { break };
            if ties(b) > 0 {
                let inside = |x: usize| x == b || done.get(x) != Some(&false);
                let near = |x: &World, pins: &[usize]| {
                    let mut out = Vec::new();
                    for (i, r) in self.rules.iter().enumerate().filter(|(i, r)| on[*i] && (r.a.body == b || r.b.body == b) && inside(r.a.body) && inside(r.b.body)) {
                        x.lines(r, true, pins.contains(&i), &mut out);
                    }
                    out
                };
                let mut best: Option<(World, f64)> = None;
                for s in self.starts(&w, b, on, &done) {
                    let mut v = World { bodies: w.bodies.clone(), size: w.size };
                    v.bodies[b] = s;
                    let r = relax(v, &Ask { pick: &[b], rows: &near, over: &|x| self.over(x), turns: 60, leap: 0.8 });
                    if best.as_ref().is_none_or(|x| r.1 < x.1 * 0.25) {
                        best = Some(r);
                    }
                    if best.as_ref().is_some_and(|x| x.1 < NEAR * NEAR) {
                        break;
                    }
                }
                w = best.map_or(w, |x| x.0);
            }
            done[b] = true;
        }
        let all = |x: &World| cost(&self.hard(x, on, &|_| true, &[]));
        let mut e = all(&w);
        if e < NEAR * NEAR {
            return (w, e);
        }
        for part in self.loops(&w, on) {
            let inside = |b: usize| b >= n || w.bodies[b].still || part.contains(&b);
            let rows = |x: &World, pins: &[usize]| self.hard(x, on, &inside, pins);
            let ask = Ask { pick: &part, rows: &rows, over: &|x| self.over(x), turns: 200, leap: 0.8 };
            let mut best = relax(World { bodies: w.bodies.clone(), size: w.size }, &ask);
            for k in 1..7 {
                if best.1 < NEAR * NEAR {
                    break;
                }
                let mut v = World { bodies: w.bodies.clone(), size: w.size };
                for (i, b) in part.iter().enumerate().filter(|x| !w.bodies[*x.1].still) {
                    let h = |j: usize| ((i * 31 + j * 17 + k * 101) as f64 * 0.618_033_988_75).fract() - 0.5;
                    let turnby = [h(1), h(2), h(3)].map(|x| x * 1.2 * k as f64);
                    let m = v.bodies[*b];
                    v.bodies[*b] = Body { m: m.m.map(|c| turn(c, turnby)), t: [0, 1, 2].map(|j| m.t[j] + h(j + 4) * v.size * 0.3), still: false };
                }
                let r = relax(v, &ask);
                if r.1 < best.1 * 0.25 {
                    best = r;
                }
            }
            w = best.0;
        }
        e = all(&w);
        (w, e)
    }

    fn loops(&self, w: &World, on: &[bool]) -> Vec<Vec<usize>> {
        let n = w.bodies.len();
        let mut up: Vec<usize> = (0..n).collect();
        fn root(up: &mut [usize], mut x: usize) -> usize {
            while up[x] != x {
                up[x] = up[up[x]];
                x = up[x];
            }
            x
        }
        let free = |b: usize| b < n && !w.bodies[b].still;
        let mut tie = |a: usize, b: usize, up: &mut Vec<usize>| if free(a) && free(b) { let (x, y) = (root(up, a), root(up, b)); up[x.max(y)] = x.min(y); };
        for (r, _) in self.rules.iter().zip(on).filter(|x| *x.1) {
            tie(r.a.body, r.b.body, &mut up);
        }
        for g in &self.gears {
            let l = [self.rules[g.a].a.body, self.rules[g.a].b.body, self.rules[g.b].a.body, self.rules[g.b].b.body];
            let l: Vec<usize> = l.into_iter().filter(|b| free(*b)).collect();
            l.windows(2).for_each(|p| tie(p[0], p[1], &mut up));
        }
        let mut hurt: Vec<usize> = Vec::new();
        for i in (0..self.rules.len()).filter(|i| on[*i] && self.miss(w, *i) > NEAR * 0.3) {
            hurt.extend([self.rules[i].a.body, self.rules[i].b.body].into_iter().filter(|b| free(*b)).map(|b| root(&mut up, b)));
        }
        for g in self.gears.iter().filter(|g| w.geared(g, &self.rules).r.abs() > NEAR * 0.3) {
            hurt.extend([self.rules[g.a].a.body, self.rules[g.b].a.body, self.rules[g.b].b.body].into_iter().filter(|b| free(*b)).map(|b| root(&mut up, b)));
        }
        hurt.sort_unstable();
        hurt.dedup();
        hurt.into_iter().map(|h| (0..n).filter(|b| free(*b) && root(&mut up, *b) == h).collect()).collect()
    }

    pub fn drag(&self, w: World) -> World {
        let on = vec![true; self.rules.len()];
        let all: Vec<usize> = (0..w.bodies.len()).collect();
        let copy = |w: &World| World { bodies: w.bodies.clone(), size: w.size };
        let own = |w: &World, b: usize, p: P3| { let m = &w.bodies[b]; let q = app(&m.m, p); [0, 1, 2].map(|k| q[k] + m.t[k]) };
        let from: Vec<P3> = self.pull.iter().map(|(b, p, _)| own(&w, *b, *p)).collect();
        let firm = |x: &World, pins: &[usize]| self.hard(x, &on, &|_| true, pins);
        let over = |x: &World| self.over(x);
        let toward = |s: f64, round: f64| -> Vec<P3> {
            self.pull.iter().zip(&from).map(|((_, _, to), a)| {
                let line = [0, 1, 2].map(|k| a[k] + (to[k] - a[k]) * s);
                if round == 0.0 {
                    return line;
                }
                let (ra, rb) = ((a[0] * a[0] + a[2] * a[2]).sqrt(), (to[0] * to[0] + to[2] * to[2]).sqrt());
                let (ta, tb) = (engine_core_base::fm::atan2(a[2], a[0]), engine_core_base::fm::atan2(to[2], to[0]));
                let turn = ta + (crate::mate::wrap(tb - ta) + if round < 0.0 { std::f64::consts::TAU * if tb > ta { -1.0 } else { 1.0 } } else { 0.0 }) * s;
                let r = ra + (rb - ra) * s;
                [r * engine_core_base::fm::cos(turn), line[1], r * engine_core_base::fm::sin(turn)]
            }).collect()
        };
        let mut best: Option<(World, f64)> = None;
        for round in [1.0, 0.0, -1.0] {
            let mut v = copy(&w);
            for k in 1..=48 {
                let to = toward(k as f64 / 48.0, round);
                let rows = |x: &World, pins: &[usize]| {
                    let mut out = firm(x, pins);
                    out.iter_mut().for_each(|r| {
                        r.r *= 30.0;
                        r.g.iter_mut().for_each(|g| g.1.iter_mut().for_each(|v| *v *= 30.0));
                    });
                    for ((b, p, _), to) in self.pull.iter().zip(&to) {
                        out.extend(x.pulled(*b, *p, *to, 1.0));
                    }
                    out
                };
                v = relax(v, &Ask { pick: &all, rows: &rows, over: &over, turns: if k == 48 { 300 } else { 24 }, leap: 0.06 }).0;
                v = relax(v, &Ask { pick: &all, rows: &firm, over: &over, turns: 40, leap: 0.06 }).0;
            }
            let e = cost(&firm(&v, &[]));
            let miss: f64 = self.pull.iter().map(|(b, p, to)| cost(&v.pulled(*b, *p, *to, 1.0))).sum();
            let score = miss + if e < NEAR * NEAR { 0.0 } else { 1e3 + e };
            if best.as_ref().is_none_or(|x| score < x.1 * 0.98 - 1e-12) {
                best = Some((v, score));
            }
            if best.as_ref().is_some_and(|x| x.1 < 1e-10) {
                break;
            }
        }
        best.map_or(w, |x| x.0)
    }
}
