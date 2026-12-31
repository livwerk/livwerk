use crate::bool_class::Op;
use crate::bool_ears::{Out, Rim};
use crate::bool_isect::{P3, dot, sub};
use crate::bool_kernel::{Cuts, Half, Kernel, Solid, cuts};
use crate::bool_net::Net;
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
struct Mark {
    v: u32,
    s: f64,
    id: u32,
    start: bool,
}

type Marks<K> = BTreeMap<K, Vec<Mark>>;

struct Kept {
    inc: Vec<i32>,
    to: Vec<u32>,
}

fn pairs(mut l: Vec<Mark>) -> Vec<(u32, u32)> {
    l.sort_by(|a, b| b.start.cmp(&a.start).then(a.s.total_cmp(&b.s)).then(a.id.cmp(&b.id)).then(a.v.cmp(&b.v)));
    let n = l.len() / 2;
    (0..n).map(|i| (l[i].v, l[i + n].v)).collect()
}

struct Loom<'a> {
    pos: Vec<P3>,
    rims: Vec<Vec<Rim>>,
    whole: Vec<u8>,
    out: Out,
    news: Marks<(u32, u32)>,
    p: &'a Solid,
    q: &'a Solid,
}

impl Loom<'_> {
    fn keep(&mut self, s: &Solid, wind: &[i32], base: i32, sign: i32) -> Kept {
        let inc: Vec<i32> = wind.iter().map(|w| base + sign * w).collect();
        let to = inc.iter().zip(&s.pos).map(|(n, p)| { let at = self.pos.len() as u32; self.pos.extend((0..n.unsigned_abs()).map(|_| *p)); at }).collect();
        Kept { inc, to }
    }

    fn mark(&mut self, c: &Cuts, half: &[Half], sign: i32, ahead: bool) -> Marks<u32> {
        let mut edges: Marks<u32> = BTreeMap::new();
        for (i, (e, f, x, p)) in c.hits.iter().enumerate() {
            let inc = sign * x;
            let start = inc < 0;
            let key = |t: u32| if ahead { (t, *f) } else { (*f, t) };
            let (right, left) = (key(half[*e as usize].pair / 3), key(e / 3));
            for _ in 0..inc.unsigned_abs() {
                let m = Mark { v: self.pos.len() as u32, s: 0.0, id: i as u32 * 2 + ahead as u32, start };
                self.pos.push(*p);
                edges.entry(*e).or_default().push(m);
                self.news.entry(right).or_default().push(Mark { start: start != !ahead, ..m });
                self.news.entry(left).or_default().push(Mark { start: start != ahead, ..m });
            }
        }
        edges
    }

    fn lay(&mut self, a: u32, b: u32, left: u32, right: u32) {
        let [x, y] = self.out.edge();
        self.rims[left as usize].push(Rim { a, b, end: x });
        self.rims[right as usize].push(Rim { a: b, b: a, end: y });
    }

    fn edges(&mut self, s: &Solid, k: &Kept, cut: Marks<u32>, base: u32) {
        let mut done = vec![false; s.half.len()];
        for (e, mut l) in cut {
            let h = s.half[e as usize];
            done[e as usize] = true;
            let dir = sub(s.pos[h.b as usize], s.pos[h.a as usize]);
            l.iter_mut().for_each(|m| m.s = dot(self.pos[m.v as usize], dir));
            for (v, first) in [(h.a, true), (h.b, false)] {
                let (n, to) = (k.inc[v as usize], k.to[v as usize]);
                l.extend((0..n.unsigned_abs()).map(|j| Mark { v: to + j, s: dot(s.pos[v as usize], dir), id: u32::MAX, start: (n > 0) == first }));
            }
            for (a, b) in pairs(l) {
                self.lay(a, b, base + e / 3, base + h.pair / 3);
            }
        }
        for (e, h) in s.half.iter().enumerate().filter(|x| x.1.ahead()) {
            let n = k.inc[h.a as usize];
            if done[e] {
                continue;
            }
            for f in [e as u32 / 3, h.pair / 3] {
                self.whole[(base + f) as usize] += 1;
            }
            let (a, b) = if n < 0 { (h.b, h.a) } else { (h.a, h.b) };
            for j in 0..n.unsigned_abs() {
                self.lay(k.to[a as usize] + j, k.to[b as usize] + j, base + e as u32 / 3, base + h.pair / 3);
            }
        }
    }

    fn seams(&mut self, base: u32) {
        for ((f, g), mut l) in std::mem::take(&mut self.news) {
            let (lo, hi) = l.iter().fold(([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]), |(lo, hi), m| { let p = self.pos[m.v as usize]; ([0, 1, 2].map(|k| lo[k].min(p[k])), [0, 1, 2].map(|k| hi[k].max(p[k]))) });
            let d = sub(hi, lo);
            let k = if d[0] > d[1] && d[0] > d[2] { 0 } else if d[1] > d[2] { 1 } else { 2 };
            l.iter_mut().for_each(|m| m.s = self.pos[m.v as usize][k]);
            for (a, b) in pairs(l) {
                self.lay(a, b, f, base + g);
            }
        }
    }

    fn flat(&self, f: usize, turned: bool) -> (usize, usize) {
        let (s, t) = if f < self.p.faces() { (self.p, f) } else { (self.q, f - self.p.faces()) };
        let p = [0, 1, 2].map(|k| s.pos[s.half[t * 3 + k].a as usize]);
        let n = crate::bool_net::area(p);
        let k = (0..3).max_by(|a, b| n[*a].abs().total_cmp(&n[*b].abs())).unwrap_or(2);
        if (n[k] > 0.0) != turned { ((k + 1) % 3, (k + 2) % 3) } else { ((k + 2) % 3, (k + 1) % 3) }
    }
}

pub fn weave(p: &Solid, q: &Solid, op: Op) -> Net {
    let (a, b, sign) = match op { Op::Union => (1, 1, -1), Op::Subtract => (1, 0, -1), Op::Intersect => (0, 0, 1) };
    let k = Kernel { p, q, grow: if op == Op::Union { 1.0 } else { -1.0 } };
    let (f, g) = (cuts(&k, &q.tree(), true), cuts(&k, &p.tree(), false));
    let (np, nq) = (p.faces(), q.faces());
    let mut l = Loom { pos: Vec::new(), rims: (0..np + nq).map(|_| Vec::new()).collect(), whole: vec![0; np + nq], out: Out { twin: Vec::new(), tris: Vec::new() }, news: BTreeMap::new(), p, q };
    let (kp, kq) = (l.keep(p, &f.wind, a, sign), l.keep(q, &g.wind, b, sign));
    let (ep, eq) = (l.mark(&f, &p.half, sign, true), l.mark(&g, &q.half, sign, false));
    l.edges(p, &kp, ep, 0);
    l.edges(q, &kq, eq, np as u32);
    l.seams(np as u32);
    let (mut tag, mut hot) = (Vec::new(), Vec::new());
    for f in 0..np + nq {
        let rim = std::mem::take(&mut l.rims[f]);
        if rim.is_empty() {
            continue;
        }
        let whole = l.whole[f] == 3 && rim.len() == 3;
        if whole && rim[0].b == rim[1].a && rim[1].b == rim[2].a {
            l.out.tris.push(([rim[0].a, rim[1].a, rim[2].a], [rim[0].end, rim[1].end, rim[2].end]));
        } else if whole && rim[0].b == rim[2].a && rim[2].b == rim[1].a {
            l.out.tris.push(([rim[0].a, rim[2].a, rim[1].a], [rim[0].end, rim[2].end, rim[1].end]));
        } else {
            let (x, y) = l.flat(f, f >= np && op == Op::Subtract);
            let pos = &l.pos;
            l.out.fill(&|v| { let p = pos[v as usize]; [p[x], p[y]] }, &rim);
        }
        tag.resize(l.out.tris.len(), f as u32);
        hot.resize(l.out.tris.len(), !whole);
    }
    let mut at = vec![u32::MAX; l.out.twin.len()];
    l.out.tris.iter().enumerate().for_each(|(t, x)| (0..3).for_each(|k| at[x.1[k] as usize] = (t * 3 + k) as u32));
    let mut pair = vec![u32::MAX; l.out.tris.len() * 3];
    for (e, h) in at.iter().enumerate().filter(|x| *x.1 != u32::MAX) {
        pair[*h as usize] = at[l.out.twin[e] as usize];
    }
    Net::new(l.pos, l.out.tris.into_iter().map(|t| t.0).collect(), pair, tag, hot)
}
