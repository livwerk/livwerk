use crate::rt_field::{compat_idx, compat_o};
use crate::rt_graph::Level;
use engine_core_mesh::v::*;
use std::collections::{BTreeMap, VecDeque};

type I2 = [i32; 2];

fn rot(v: I2, k: i32) -> I2 {
    match k.rem_euclid(4) {
        0 => v,
        1 => [-v[1], v[0]],
        2 => [-v[0], -v[1]],
        _ => [v[1], -v[0]],
    }
}

fn add2(a: I2, b: I2) -> I2 {
    [a[0] + b[0], a[1] + b[1]]
}

pub struct Offsets {
    pub edges: Vec<(u32, u32)>,
    pub t: Vec<I2>,
    pub r: Vec<i32>,
    index: BTreeMap<(u32, u32), usize>,
}

pub struct Stats {
    pub before: usize,
    pub after: usize,
    pub pairs: usize,
    pub left: [usize; 5],
}

impl Offsets {
    pub fn new(l: &Level, o: &[V3], q: &[V3], s: f32) -> Offsets {
        let (mut edges, mut t, mut r) = (Vec::new(), Vec::new(), Vec::new());
        for i in 0..l.len() {
            for &(j, _) in l.adj(i) {
                let j = j as usize;
                if j <= i {
                    continue;
                }
                let (oi, oj) = compat_o(o[i], l.n[i], o[j], l.n[j]);
                let (a, b, _) = compat_idx(l.p[i], l.n[i], q[i], oi, l.p[j], l.n[j], q[j], oj, s);
                let ki = if dot(oi, o[i]) > 0.5 { 0 } else { 1 };
                let bj = cross(l.n[j], o[j]);
                let kj = if dot(oj, o[j]) > 0.5 { 0 } else if dot(oj, bj) > 0.5 { 1 } else if dot(oj, o[j]) < -0.5 { 2 } else { 3 };
                edges.push((i as u32, j as u32));
                t.push(rot([a[0] - b[0], a[1] - b[1]], ki));
                r.push(ki - kj);
            }
        }
        let index = edges.iter().enumerate().map(|(k, e)| (*e, k)).collect();
        Offsets { edges, t, r, index }
    }

    fn tr(&self, v: I2, from: u32, to: u32) -> I2 {
        if from == to {
            return v;
        }
        let k = self.index[&(from.min(to), from.max(to))];
        if from > to { rot(v, self.r[k]) } else { rot(v, -self.r[k]) }
    }

    fn get(&self, u: u32, v: u32) -> I2 {
        let k = self.index[&(u.min(v), u.max(v))];
        if u < v { self.t[k] } else { let x = rot(self.t[k], -self.r[k]); [-x[0], -x[1]] }
    }

    fn bump(&mut self, u: u32, v: u32, d: I2) {
        let k = self.index[&(u.min(v), u.max(v))];
        let add = if u < v { d } else { let x = rot(d, self.r[k]); [-x[0], -x[1]] };
        self.t[k] = add2(self.t[k], add);
    }

    fn curl(&self, f: [u32; 3]) -> Option<I2> {
        let [a, b, c] = f;
        let s = add2(add2(self.get(a, b), self.tr(self.get(b, c), b, a)), self.tr(self.tr(self.get(c, a), c, b), b, a));
        let probe = self.tr(self.tr(self.tr([1, 0], a, c), c, b), b, a);
        (probe == [1, 0]).then_some(s)
    }

    pub fn class(&self) -> BTreeMap<(u32, u32), u8> {
        self.edges.iter().zip(&self.t).map(|(e, t)| (*e, match t[0].abs() + t[1].abs() { 0 => 0, 1 => 1, _ => 2 })).collect()
    }

    pub fn fix(&mut self, tris: &[[u32; 3]], reach: usize, sinks: bool) -> Stats {
        let tris: Vec<[u32; 3]> = tris.iter().copied().filter(|t| self.index.contains_key(&(t[0].min(t[1]), t[0].max(t[1]))) && self.index.contains_key(&(t[1].min(t[2]), t[1].max(t[2]))) && self.index.contains_key(&(t[2].min(t[0]), t[2].max(t[0])))).collect();
        let mut by_edge: BTreeMap<(u32, u32), Vec<u32>> = BTreeMap::new();
        for (f, t) in tris.iter().enumerate() {
            for k in 0..3 {
                let (u, v) = (t[k], t[(k + 1) % 3]);
                by_edge.entry((u.min(v), u.max(v))).or_default().push(f as u32);
            }
        }
        let curls: Vec<Option<I2>> = tris.iter().map(|t| self.curl(*t)).collect();
        let before = curls.iter().filter(|c| c.is_some_and(|x| x != [0, 0])).count();
        let mut cur = curls.clone();
        let mut pairs = 0;
        for pass in 0..(1 + sinks as usize) {
            for f0 in 0..tris.len() {
                let Some(s0) = cur[f0] else { continue };
                if s0 == [0, 0] {
                    continue;
                }
                let Some((g, from)) = self.route(&tris, &by_edge, &cur, f0 as u32, s0, reach, pass == 1) else { continue };
                let mut path = Vec::new();
                let mut x = g;
                while x != f0 as u32 {
                    let (prev, u, v, _) = from[&x];
                    path.push((prev, u, v));
                    x = prev;
                }
                for (prev, u, v) in path.into_iter().rev() {
                    let p = from[&prev].3;
                    let d = self.tr(p, tris[prev as usize][0], u);
                    self.bump(u, v, [-d[0], -d[1]]);
                }
                cur[f0] = Some([0, 0]);
                if cur[g as usize].is_some() {
                    cur[g as usize] = Some([0, 0]);
                }
                pairs += 1;
            }
        }
        let fin: Vec<Option<I2>> = tris.iter().map(|t| self.curl(*t)).collect();
        let after = fin.iter().filter(|c| c.is_some_and(|x| x != [0, 0])).count();
        let left = self.diagnose(&tris, &by_edge, &fin);
        Stats { before, after, pairs, left }
    }

    #[allow(clippy::type_complexity)]
    fn route(&self, tris: &[[u32; 3]], by_edge: &BTreeMap<(u32, u32), Vec<u32>>, cur: &[Option<I2>], f0: u32, s0: I2, reach: usize, sink: bool) -> Option<(u32, BTreeMap<u32, (u32, u32, u32, I2)>)> {
        let mut from: BTreeMap<u32, (u32, u32, u32, I2)> = BTreeMap::new();
        let mut queue = VecDeque::from([(f0, s0)]);
        from.insert(f0, (u32::MAX, 0, 0, s0));
        while let Some((f, p)) = queue.pop_front() {
            if from.len() > reach {
                return None;
            }
            let t = tris[f as usize];
            for k in 0..3 {
                let (u, v) = (t[k], t[(k + 1) % 3]);
                let Some(nb) = by_edge.get(&(u.min(v), u.max(v))).filter(|l| l.len() == 2) else { continue };
                let g = if nb[0] == f { nb[1] } else { nb[0] };
                if from.contains_key(&g) {
                    continue;
                }
                let a_g = tris[g as usize][0];
                let Some(sg) = cur[g as usize] else {
                    if sink {
                        from.insert(g, (f, u, v, [0, 0]));
                        return Some((g, from));
                    }
                    continue;
                };
                let pg = self.tr(self.tr(p, t[0], u), u, a_g);
                if sg != [0, 0] {
                    if add2(sg, pg) == [0, 0] {
                        from.insert(g, (f, u, v, pg));
                        return Some((g, from));
                    }
                    continue;
                }
                from.insert(g, (f, u, v, pg));
                queue.push_back((g, pg));
            }
        }
        None
    }

    fn diagnose(&self, tris: &[[u32; 3]], by_edge: &BTreeMap<(u32, u32), Vec<u32>>, fin: &[Option<I2>]) -> [usize; 5] {
        let mut out = [0usize; 5];
        for (f0, c) in fin.iter().enumerate() {
            let Some(s0) = *c else { continue };
            if s0 == [0, 0] {
                continue;
            }
            if s0[0].abs() + s0[1].abs() >= 2 {
                out[0] += 1;
                continue;
            }
            let (mut orient, mut open, mut partner) = (usize::MAX, usize::MAX, usize::MAX);
            let mut seen: BTreeMap<u32, ()> = BTreeMap::from([(f0 as u32, ())]);
            let mut ring = vec![(f0 as u32, s0)];
            for depth in 1..=30usize {
                let mut next = Vec::new();
                for &(f, p) in &ring {
                    let t = tris[f as usize];
                    for k in 0..3 {
                        let (u, v) = (t[k], t[(k + 1) % 3]);
                        let nb = &by_edge[&(u.min(v), u.max(v))];
                        if nb.len() != 2 {
                            open = open.min(depth);
                            continue;
                        }
                        let g = if nb[0] == f { nb[1] } else { nb[0] };
                        if seen.insert(g, ()).is_some() {
                            continue;
                        }
                        let Some(sg) = fin[g as usize] else {
                            orient = orient.min(depth);
                            continue;
                        };
                        let pg = self.tr(self.tr(p, t[0], u), u, tris[g as usize][0]);
                        if sg != [0, 0] && add2(sg, pg) == [0, 0] {
                            partner = partner.min(depth);
                        }
                        next.push((g, pg));
                    }
                }
                ring = next;
                if ring.is_empty() {
                    break;
                }
            }
            out[if orient <= 3 { 1 } else if open <= 3 { 2 } else if partner <= 30 { 3 } else { 4 }] += 1;
        }
        out
    }
}
