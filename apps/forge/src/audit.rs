use crate::kin::{crews, flood, held, parted};
use crate::space::{Ties, World, bare, heads};
use crate::stage::{Alpha, Stage};
use crate::bite::graze;
use crate::touch::{Meet, tol};
use engine_core_mesh::v::*;
use std::collections::{BTreeMap, BTreeSet, HashSet};

#[derive(Clone, Default)]
pub struct Issue {
    pub kind: &'static str,
    pub who: Vec<String>,
    pub by: Option<String>,
    pub text: String,
    pub at: V3,
    pub reach: f32,
    pub weight: f32,
    pub deep: f32,
    pub fix: Option<V3>,
    pub hot: [Vec<u32>; 2],
}

pub fn cm(x: f32) -> String {
    if x >= 1.0 { format!("{x:.2} m") } else if x >= 0.01 { format!("{:.1} cm", x * 100.0) } else { format!("{:.1} mm", x * 1000.0) }
}

pub fn shift(v: V3) -> String {
    let l: Vec<String> = [(0, "left", "right"), (1, "up", "down"), (2, "front", "back")].iter().filter(|(k, ..)| v[*k].abs() > 5e-5).map(|(k, a, b)| format!("{}: {}", if v[*k] > 0.0 { a } else { b }, (v[*k].abs() * 1e4).ceil() / 1e4)).collect();
    format!("shift({{ {} }})", l.join(", "))
}

pub fn clear(st: &Stage, id: &str) -> bool {
    st.objs.peek(id).is_some_and(|o| o.mesh.mats.iter().any(|m| st.mats.peek(m).is_some_and(|m| m.alpha != Alpha::Opaque || m.num("surf.transmit") > 0.05)))
}

pub struct Rule<'a> {
    pub w: &'a World,
    st: &'a Stage,
    ties: Ties<'a>,
    through: HashSet<u32>,
    afloat: HashSet<u32>,
    pub ground: Vec<bool>,
    pub held: Vec<bool>,
    firm: Vec<bool>,
    under: Vec<HashSet<u32>>,
    next: Vec<Vec<u32>>,
    crews: Vec<Vec<[u32; 2]>>,
    whole: Vec<(V3, V3)>,
    herd: Vec<bool>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Touch,
    Seat,
    Clash,
    Hidden,
}

impl<'a> Rule<'a> {
    pub fn new(w: &'a World, st: &'a Stage) -> Rule<'a> {
        let marked = |l: &[String]| -> HashSet<u32> {
            let l: HashSet<&str> = l.iter().map(String::as_str).collect();
            let own: Vec<bool> = w.names.iter().map(|n| !l.is_empty() && heads(n).any(|x| l.contains(x))).collect();
            (0..w.nodes.len() as u32).filter(|i| own[w.nodes[*i as usize].name as usize]).collect()
        };
        let (big, low) = (sub(w.hi, w.lo), w.lo[1] + (dist(w.lo, w.hi) * 2e-4).clamp(1e-3, 0.01));
        let earth = |n: &crate::space::Node| { let d = sub(n.put.hi, n.put.lo); d[0] * d[2] > big[0] * big[2] * 0.4 && n.put.lo[1] < w.lo[1] + big[1] * 0.3 && d[1] < d[0].max(d[2]) * 0.3 };
        let low = if w.nodes.iter().any(earth) { low } else { low.max(low - w.lo[1]) };
        let ground: Vec<bool> = w.nodes.iter().map(|n| n.put.lo[1] <= low || earth(n)).collect();
        let mut next = vec![Vec::new(); w.nodes.len()];
        for (a, b, _) in w.meets() {
            next[*a as usize].push(*b);
            next[*b as usize].push(*a);
        }
        let crews = crews(w, st);
        let held = held(w, st, &crews, &ground, &mut next);
        let mut whole = vec![([f32::MAX; 3], [f32::MIN; 3]); w.roots.len()];
        w.nodes.iter().for_each(|n| { let b = &mut whole[n.root as usize]; *b = (vmin(b.0, n.put.lo), vmax(b.1, n.put.hi)) });
        let herd = w.ids.iter().map(|i| st.objs.peek(i).is_some_and(|o| o.inst.len() >= 8)).collect();
        let (mut firm, mut under) = (vec![false; w.roots.len()], vec![HashSet::new(); w.roots.len()]);
        (0..w.nodes.len()).filter(|i| ground[*i]).for_each(|i| firm[w.nodes[i].root as usize] = true);
        for (a, b, m) in w.meets().iter().filter(|x| x.2.axis == 1 && !x.2.through) {
            let (top, low) = if m.side > 0.0 { (*a as usize, *b as usize) } else { (*b as usize, *a as usize) };
            if w.nodes[top].root != w.nodes[low].root && held[low] && m.part.iter().all(|p| *p < 0.99) {
                under[w.nodes[top].root as usize].insert(w.nodes[low].root);
            }
        }
        Rule { w, st, ties: Ties::new(st), through: marked(&st.through), afloat: marked(&st.afloat), ground, held, firm, under, next, crews, whole, herd }
    }

    pub fn kin(&self, a: u32, b: u32) -> bool {
        self.w.nodes[a as usize].root == self.w.nodes[b as usize].root
    }

    fn stuck(&self, a: u32, b: u32, m: &Meet) -> bool {
        let (p, q) = (&self.w.nodes[a as usize].put, &self.w.nodes[b as usize].put);
        p.s.closed && q.s.closed && (m.through || m.deep > (p.size().min(q.size()) * 0.08).max(0.001))
    }

    fn teams(&self, a: u32, b: u32) -> bool {
        let [p, q] = [a, b].map(|i| self.w.name(i as usize).split('.').collect::<Vec<_>>());
        let same = p.iter().zip(&q).take_while(|x| x.0 == x.1).count();
        same > 0 && p.len() > same + 1 && q.len() > same + 1
    }

    pub fn joints(&self) -> Vec<(String, String, f32)> {
        let mut by: BTreeMap<(u32, u32), f32> = BTreeMap::new();
        for (a, b, m) in self.w.meets().iter().filter(|(a, b, m)| self.kin(*a, *b) && self.stuck(*a, *b, m) && self.kind(*a, *b, m) == Kind::Seat) {
            let (x, y) = (self.w.nodes[*a as usize].name, self.w.nodes[*b as usize].name);
            if x != y && !self.through.contains(a) && !self.through.contains(b) && !self.ties.tied(self.w.name(*a as usize), self.w.name(*b as usize)) {
                let d = by.entry((x.min(y), x.max(y))).or_insert(0.0);
                *d = d.max(m.deep);
            }
        }
        let mut l: Vec<_> = by.into_iter().map(|((x, y), d)| (self.w.names[x as usize].clone(), self.w.names[y as usize].clone(), d)).collect();
        l.sort_by(|a, b| b.2.total_cmp(&a.2));
        l
    }

    fn split(&self, a: u32, b: u32) -> Option<(u32, u32)> {
        parted(self.w, &self.crews, a, b)
    }

    pub fn kind(&self, a: u32, b: u32, m: &Meet) -> Kind {
        let (x, y) = (&self.w.nodes[a as usize], &self.w.nodes[b as usize]);
        let small = x.put.size().min(y.put.size());
        if m.cut.contains(&1.0) && m.part.contains(&1.0) && !m.through {
            return Kind::Hidden;
        }
        let rests = if self.afloat.contains(&a) && self.afloat.contains(&b) && self.split(a, b).is_none() { (small * 0.04).min(0.004) } else { 0.0 };
        if if m.thick.is_finite() { m.thick < graze(&x.put, &y.put).max(rests) } else { m.deep < (small * 0.03).clamp(tol(&x.put, &y.put) * 2.0, 0.012) } {
            return Kind::Touch;
        }
        if self.split(a, b).is_some() {
            return if self.through.contains(&a) || self.through.contains(&b) { Kind::Seat } else { Kind::Clash };
        }
        let wide = |g: &crate::space::Node| { let d = sub(g.put.hi, g.put.lo); d[1] < d[0].max(d[2]) * 0.15 };
        let earth = |g: &crate::space::Node, p: &crate::space::Node, k: usize| {
            let (d, e, all) = (sub(g.put.hi, g.put.lo), sub(p.put.hi, p.put.lo), self.whole[p.root as usize]);
            wide(g) && (d[0] * d[2] > 20.0 * e[0] * e[2] && (!g.put.s.closed || m.part[k] < 0.85 && (all.0[1] + all.1[1]) * 0.5 > m.at[1]) || !g.put.s.closed && wide(p))
        };
        let paved = |s: &crate::space::Node, p: &crate::space::Node| {
            let (lo, hi) = self.whole[p.root as usize];
            self.herd[s.id as usize] && s.put.hi[1] < lo[1] + (hi[1] - lo[1]) * 0.5 && (lo[1] > s.put.lo[1] || s.put.size() < dist(lo, hi) * 0.1)
        };
        if earth(y, x, 0) || earth(x, y, 1) || !self.kin(a, b) && (paved(x, y) || paved(y, x)) {
            return Kind::Seat;
        }
        if self.ties.tied(self.w.name(a as usize), self.w.name(b as usize)) || self.through.contains(&a) || self.through.contains(&b) {
            return Kind::Seat;
        }
        if self.kin(a, b) {
            return if self.stuck(a, b, m) && self.teams(a, b) { Kind::Clash } else { Kind::Seat };
        }
        let free = |r: u32, o: u32| self.firm[r as usize] || self.under[r as usize].iter().any(|s| *s != o);
        if !free(x.root, y.root) || !free(y.root, x.root) {
            return Kind::Seat;
        }
        let rug = |p: &crate::solid::Put, q: &crate::solid::Put| { let (d, e) = (sub(p.hi, p.lo), sub(q.hi, q.lo)); d[1] < 0.025 && d[0] * d[2] > 5.0 * e[0] * e[2] };
        if m.axis == 1 && !m.through && (m.cut[0].max(m.cut[1]) >= 0.3 && m.bury[0].max(m.bury[1]) < 0.9 || rug(&x.put, &y.put) || rug(&y.put, &x.put)) {
            return Kind::Seat;
        }
        Kind::Clash
    }

    fn sum(&self, l: &[u32]) -> String {
        self.w.sum(l)
    }

    pub fn clashes(&self) -> Vec<Issue> {
        let mut by: BTreeMap<(u32, u32, u32), Vec<(u32, u32, &Meet, f32)>> = BTreeMap::new();
        for (a, b, m) in self.w.meets() {
            if self.kind(*a, *b, m) == Kind::Clash {
                let (x, y) = (&self.w.nodes[*a as usize], &self.w.nodes[*b as usize]);
                let key = match self.split(*a, *b) { Some((p, q)) => (2, p, q), None if self.kin(*a, *b) => (1, x.name.min(y.name), x.name.max(y.name)), None => (0, x.root.min(y.root), x.root.max(y.root)) };
                by.entry(key).or_default().push((*a, *b, m, m.deep / x.put.size().min(y.put.size())));
            }
        }
        by.into_values().map(|l| {
            let (a, b, m, k) = l.iter().max_by(|x, y| (x.2.deep.min(0.3) + x.3).total_cmp(&(y.2.deep.min(0.3) + y.3))).copied().expect("at least one match");
            let (x, y) = (&self.w.nodes[a as usize].put, &self.w.nodes[b as usize].put);
            let whole = |r: u32| self.w.nodes.iter().filter(|n| n.root == r).fold(0f32, |s, n| s.max(n.put.size()));
            let first = whole(self.w.nodes[a as usize].root) <= whole(self.w.nodes[b as usize].root);
            let (p, q) = if first { (a, b) } else { (b, a) };
            let mut fix = [0.0; 3];
            fix[m.axis as usize] = m.side * if first { 1.0 } else { -1.0 } * m.deep * 1.02;
            let more = if l.len() > 1 { format!(" ({} total)", l.len()) } else { String::new() };
            let (text, fix) = if m.through { (format!("{} passes through {}{more}", self.w.name(p as usize), self.w.name(q as usize)), None) } else { (format!("{} penetrates {} by {}{more}", self.w.name(p as usize), self.w.name(q as usize), cm(m.deep)), Some(fix)) };
            Issue { kind: "Intersection", who: vec![self.w.name(p as usize).into()], by: Some(self.w.name(q as usize).into()), text, at: m.at, reach: (x.size().min(y.size()) * 0.55).max(m.deep), weight: 60.0 + (k * 20.0).min(20.0), deep: m.deep, fix, hot: [vec![p], vec![q]] }
        }).collect()
    }

    pub fn floats(&self) -> Vec<Issue> {
        let (w, n) = (self.w, self.w.nodes.len());
        let mut left: BTreeSet<usize> = (0..n).filter(|i| !self.held[*i]).collect();
        let rooted: HashSet<(u32, u32)> = w.nodes.iter().zip(&self.held).filter(|x| *x.1).map(|(n, _)| (n.id, n.nth)).collect();
        let mut groups = Vec::new();
        while let Some(i) = left.first().copied() {
            let on = flood(&self.next, [i].into_iter());
            let mine: Vec<u32> = left.iter().filter(|k| on[**k]).map(|k| *k as u32).collect();
            mine.iter().for_each(|k| drop(left.remove(&(*k as usize))));
            let sprig = |k: &u32| { let n = &w.nodes[*k as usize]; self.herd[n.id as usize] && rooted.contains(&(n.id, n.nth)) };
            if !mine.iter().any(|k| self.afloat.contains(k)) && !mine.iter().all(sprig) {
                groups.push(mine);
            }
        }
        let any = self.held.contains(&true);
        let whole: HashSet<(u32, u32, u32)> = w.nodes.iter().zip(&self.held).filter(|x| *x.1).map(|(n, _)| (n.id, n.nth, n.span)).collect();
        crate::par::rows(groups.len() as u32, &|g| {
            let mine = &groups[g as usize];
            let own: HashSet<u32> = mine.iter().copied().collect();
            let mut best = (dist(w.lo, w.hi), None::<(u32, u32, V3, V3)>);
            let mut near: Vec<(f32, u32, u32)> = Vec::new();
            for r in [0.02f32, 0.2, 2.0, 20.0, 1e9] {
                near.clear();
                let mut wide = f32::MAX;
                for k in mine {
                    let p = &w.nodes[*k as usize].put;
                    let e = [(p.size() * 0.3).max(0.01) * r.min(1e6) / 0.2; 3];
                    wide = wide.min(e[0]);
                    w.near(sub(p.lo, e), add(p.hi, e), |j| if !own.contains(&j) && (self.held[j as usize] || !any) { near.push((p.far(&w.nodes[j as usize].put), *k, j)) });
                }
                near.sort_by(|a, b| a.0.total_cmp(&b.0));
                for (far, k, j) in near.iter().take(400) {
                    if *far >= best.0 {
                        break;
                    }
                    if let Some(g) = crate::gap::gap(&w.nodes[*k as usize].put, &w.nodes[*j as usize].put, best.0)
                        && g.d < best.0
                    {
                        best = (g.d, Some((*k, *j, g.a, g.b)));
                    }
                }
                if best.1.is_some() && best.0 <= wide {
                    break;
                }
            }
            let (lo, hi) = mine.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(a, b), k| (vmin(a, w.nodes[*k as usize].put.lo), vmax(b, w.nodes[*k as usize].put.hi)));
            let snug = best.0 < dist(lo, hi) * 0.015 && (0..6).filter(|k| {
                let (u, s) = (k / 2, if k % 2 == 0 { 1.0 } else { -1.0 });
                let (mut p, mut d) = (mul(add(lo, hi), 0.5), [0.0; 3]);
                (p[u], d[u]) = (if s > 0.0 { hi[u] } else { lo[u] } - s * best.0, s);
                w.cast(p, d, 0.0, best.0 * 5.0, |j| !own.contains(&j)).is_some()
            }).count() >= 3;
            let scrap = mine.iter().all(|k| { let n = &w.nodes[*k as usize]; whole.contains(&(n.id, n.nth, n.span)) });
            let name = self.sum(mine);
            let size = dist(lo, hi);
            let mut is = Issue { kind: if scrap { "Detached fragment" } else { "Floating" }, who: vec![name.clone()], at: mul(add(lo, hi), 0.5), reach: size * 0.7, weight: if scrap { 30.0 } else { 100.0 }, hot: [mine.clone(), Vec::new()], ..Default::default() };
            match best.1 {
                Some((_, j, a, b)) => {
                    let to = w.name(j as usize).to_string();
                    is.fix = Some(sub(b, a));
                    is.text = if scrap { format!("{name} has a detached fragment; distance to {to}: {}", cm(best.0)) } else { format!("{name} is floating; distance to {to}: {}", cm(best.0)) };
                    (is.by, is.at, is.deep, is.reach) = (Some(to), mul(add(a, b), 0.5), best.0, (size * 0.6).max(best.0 * 1.5));
                    is.hot[1].push(j);
                }
                None => is.text = format!("{name} does not touch anything"),
            }
            (!snug).then_some(is)
        }).into_iter().flatten().collect()
    }

    pub fn hidden(&self) -> Vec<Issue> {
        let w = self.w;
        let mut inside: BTreeMap<u32, u32> = BTreeMap::new();
        for (a, b, m) in w.meets() {
            for (x, y, k) in [(*a, *b, 0), (*b, *a, 1)] {
                if m.part[k] >= 0.995 && w.nodes[y as usize].put.s.closed && !self.ties.tied(w.name(x as usize), w.name(y as usize)) {
                    let (p, q) = (&w.nodes[x as usize].put, &w.nodes[y as usize].put);
                    if (0..3).all(|k| p.lo[k] >= q.lo[k] - 1e-4 && p.hi[k] <= q.hi[k] + 1e-4) && p.s.tris.iter().step_by((p.s.tris.len() / 40).max(1)).all(|t| q.within(madd(p.x.point(t[0]), sub(p.mid(), p.x.point(t[0])), 1e-3))) {
                        inside.insert(x, y);
                    }
                }
            }
        }
        let mut all: BTreeMap<u32, (usize, Vec<u32>)> = BTreeMap::new();
        w.nodes.iter().for_each(|n| all.entry(n.name).or_default().0 += 1);
        inside.keys().for_each(|i| all.entry(w.nodes[*i as usize].name).or_default().1.push(*i));
        all.into_values().filter(|(n, l)| *n == l.len()).filter_map(|(_, l)| {
            let (x, y) = (l[0], inside[&l[0]]);
            let (a, b) = (&w.nodes[x as usize], &w.nodes[y as usize]);
            if self.afloat.contains(&x) || clear(self.st, &w.ids[b.id as usize]) {
                return None;
            }
            let (p, q) = (w.name(x as usize).to_string(), w.name(y as usize).to_string());
            let twin = dist(a.put.lo, b.put.lo) + dist(a.put.hi, b.put.hi) < 1e-3;
            Some(Issue { kind: "Hidden", who: vec![p.clone()], text: if twin { format!("{p} and {q} coincide. Move them apart or put them in a group") } else { format!("{p} is entirely inside {q}") }, by: Some(q), at: a.put.mid(), reach: b.put.size() * 0.5, weight: 40.0, hot: [l, vec![y]], ..Default::default() })
        }).collect()
    }

    pub fn flush(&self) -> Vec<Issue> {
        let w = self.w;
        let mat = |i: u32, p: V3| {
            let n = &w.nodes[i as usize];
            let t = n.put.s.bvh.nearest(n.put.inv.point(p), 1.0)?.0;
            let m = &self.st.objs.peek(&w.ids[n.id as usize])?.mesh;
            m.mats.get(m.tri_mat[n.put.s.from[t as usize] as usize] as usize).map(|m| m.split(crate::wear::OWN).next().unwrap_or_default().to_string())
        };
        let seen = |p: V3, face: V3, a: u32, reach: f32| {
            let (o, i) = (madd(p, face, w.flush * 3.0), madd(p, face, -w.flush * 2.0));
            let mut shut = w.cast(o, face, 0.0, reach, |_| true).is_some();
            w.near(vmin(o, i), vmax(o, i), |k| shut |= w.nodes[k as usize].put.within(o));
            let root = w.nodes[a as usize].root as usize;
            let under = face[1] < -0.9 && p[1] < self.whole[root].0[1] + 0.02;
            let deep = || w.cast(o, Y, 1e-3, 1e6, |j| !w.nodes[j as usize].put.s.closed).and_then(|(_, j)| w.nodes[j as usize].put.hit(o, Y, 1e-3, 1e6)).is_some_and(|h| h.1[1] > 0.0);
            !shut && !under && !deep()
        };
        w.meets().iter().filter(|x| x.2.flush > 1e-4 && x.2.flush > w.nodes[x.0 as usize].put.s.area.min(w.nodes[x.1 as usize].put.s.area) * 0.02).filter_map(|(a, b, m)| {
            if self.through.contains(a) || self.through.contains(b) {
                return None;
            }
            let r = m.flush.sqrt();
            let at = m.spots.iter().copied().find(|p| seen(*p, m.face, *a, (r * 0.2).clamp(0.005, 0.15)))?;
            if mat(*a, at) == mat(*b, at) {
                return None;
            }
            let (x, y) = (w.name(*a as usize).to_string(), w.name(*b as usize).to_string());
            Some(Issue { kind: "Overlapping faces", who: vec![x.clone()], text: format!("{x} and {y} overlap by {:.0} cm² and may flicker. Separate them by at least {}", m.flush * 1e4, cm(w.flush * 2.0)), by: Some(y), at, reach: (r * 1.2).max(0.02), weight: 35.0 + r.min(4.0), fix: None, deep: 0.0, hot: [vec![*a], vec![*b]] })
        }).collect()
    }

    pub fn wobbly(&self) -> Vec<Issue> {
        let w = self.w;
        let mut under: Vec<(Vec<V3>, bool, u32)> = vec![(Vec::new(), false, u32::MAX); w.roots.len()];
        for (a, b, m) in w.meets().iter().filter(|x| !self.kin(x.0, x.1)) {
            let (ra, rb) = (w.nodes[*a as usize].root as usize, w.nodes[*b as usize].root as usize);
            if m.axis == 1 && !m.through {
                let (top, low, k) = if m.side > 0.0 { (ra, *b, 0) } else { (rb, *a, 1) };
                under[top].1 |= m.deep > 0.01 && m.bury[k] > 0.02 || self.herd[w.nodes[low as usize].id as usize];
                under[top].0.extend(&m.rest);
                under[top].2 = low;
            } else if m.deep > 0.0 {
                (under[ra].1, under[rb].1) = (true, true);
            }
        }
        let mut own: Vec<Vec<u32>> = vec![Vec::new(); w.roots.len()];
        w.nodes.iter().enumerate().for_each(|(i, n)| own[n.root as usize].push(i as u32));
        let linked: HashSet<&str> = self.st.links.iter().flat_map(|x| [x.0.as_str(), x.1.as_str()]).collect();
        own.iter().zip(&under).filter(|(l, u)| !u.1 && !l.iter().any(|i| self.herd[w.nodes[*i as usize].id as usize]) && !u.0.is_empty() && !l.iter().any(|i| self.ground[*i as usize] || self.afloat.contains(i) || heads(w.name(*i as usize)).any(|n| linked.contains(n)))).filter_map(|(l, (pts, _, low))| {
            let (mut c, mut sum) = ([0f32; 3], 0f32);
            for i in l {
                let p = &w.nodes[*i as usize].put;
                let v = if p.s.closed { p.s.vol.abs() * p.k.powi(3) } else { p.s.area * p.k * p.k * 0.002 };
                (c, sum) = (madd(c, p.mid(), v), sum + v);
            }
            c = mul(c, 1.0 / sum.max(1e-12));
            let (lo, hi) = l.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(a, b), k| (vmin(a, w.nodes[*k as usize].put.lo), vmax(b, w.nodes[*k as usize].put.hi)));
            let (wide, near) = ((hi[0] - lo[0]).max(hi[2] - lo[2]), dist(lo, hi) * 0.02);
            if hi[1] - lo[1] < wide * 0.06 || pts.iter().any(|p| p[1] - lo[1] > (hi[1] - lo[1]) * 0.02 + 0.004) {
                return None;
            }
            let feet = l.iter().map(|i| &w.nodes[*i as usize].put).filter(|p| p.lo[1] < lo[1] + near).map(|p| [(p.lo[0] + p.hi[0]) * 0.5, p.lo[1], (p.lo[2] + p.hi[2]) * 0.5]).filter(|p| w.cast(madd(*p, Y, near), [0.0, -1.0, 0.0], 0.0, near * 2.0, |i| !l.contains(&i)).is_some());
            let stand: Vec<V3> = pts.iter().copied().chain(feet).collect();
            let out = (0..24).map(|k| {
                let (s, t) = (engine_core_base::fm::sinf(rad(k as f32 * 15.0)), engine_core_base::fm::cosf(rad(k as f32 * 15.0)));
                c[0] * s + c[2] * t - stand.iter().map(|p| p[0] * s + p[2] * t).fold(f32::MIN, f32::max)
            }).fold(f32::MIN, f32::max);
            if out < wide * 0.08 || out < 0.004 {
                return None;
            }
            let (p, q) = (self.sum(l), w.name(*low as usize).to_string());
            Some(Issue { kind: "Unstable", who: vec![p.clone()], text: format!("The center of mass of {p} is {} outside its support. It will tip over", cm(out)), by: Some(q), at: [c[0], lo[1], c[2]], reach: dist(lo, hi) * 0.7, weight: 45.0, deep: out, fix: None, hot: [l.clone(), vec![*low]] })
        }).collect()
    }
}

pub fn audit(st: &Stage, rough: bool) -> Vec<Issue> {
    let w = World::of(st);
    if w.nodes.is_empty() {
        return Vec::new();
    }
    let r = Rule::new(&w, st);
    crate::voice::lap("audit setup");
    let mut out = r.floats();
    crate::voice::lap("audit floating");
    if rough {
        out.retain(|i| i.kind != "Detached fragment");
    }
    out.extend(r.clashes());
    crate::voice::lap("audit intersections");
    out.extend(crate::zone::issues(&w, &st.zones));
    out.extend(r.hidden());
    crate::voice::lap("audit hidden");
    out.extend(r.wobbly());
    out.extend(r.flush());
    crate::voice::lap("audit overlaps");
    out.extend(crate::flaw::flaws(&w, st));
    crate::voice::lap("audit mesh");
    let bare: Vec<String> = st.objs.iter().filter(|(_, o)| o.mesh.mats.iter().any(|m| m == "default" || st.mats.peek(m).is_none())).map(|x| x.0.clone()).collect();
    if !bare.is_empty() {
        out.push(Issue { kind: "Missing material", text: format!("No material assigned to {}", bare.iter().take(8).cloned().collect::<Vec<_>>().join(", ")), who: bare, weight: 10.0, ..Default::default() });
    }
    strange(&mut out, &r);
    out.sort_by(|a, b| b.weight.total_cmp(&a.weight).then(b.deep.total_cmp(&a.deep)));
    out
}

include!("audit_report.rs");
