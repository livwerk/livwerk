use crate::bool_isect::P3;
use std::collections::HashMap;

#[derive(Clone, Copy)]
pub struct Half {
    pub a: u32,
    pub b: u32,
    pub pair: u32,
}

impl Half {
    pub fn ahead(&self) -> bool {
        self.a < self.b
    }
}

pub struct Solid {
    pub pos: Vec<P3>,
    pub nrm: Vec<P3>,
    pub half: Vec<Half>,
}

pub struct Tree {
    lo: Vec<P3>,
    hi: Vec<P3>,
    kid: Vec<(u32, u32)>,
    idx: Vec<u32>,
}

impl Tree {
    pub fn new(boxes: &[(P3, P3)]) -> Tree {
        let mut t = Tree { lo: vec![[0.0; 3]], hi: vec![[0.0; 3]], kid: vec![(0, 0)], idx: (0..boxes.len() as u32).collect() };
        let mut stack = vec![(0usize, 0usize, boxes.len())];
        while let Some((node, s, e)) = stack.pop() {
            let (lo, hi) = t.idx[s..e].iter().fold(([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]), |(lo, hi), i| { let b = &boxes[*i as usize]; ([0, 1, 2].map(|k| lo[k].min(b.0[k])), [0, 1, 2].map(|k| hi[k].max(b.1[k]))) });
            (t.lo[node], t.hi[node]) = (lo, hi);
            if e - s <= 4 {
                t.kid[node] = (s as u32, (e - s) as u32);
                continue;
            }
            let ax = (0..3).max_by(|x, y| (hi[*x] - lo[*x]).total_cmp(&(hi[*y] - lo[*y]))).unwrap_or(0);
            let c = |i: &u32| boxes[*i as usize].0[ax] + boxes[*i as usize].1[ax];
            let m = (s + e) / 2;
            t.idx[s..e].select_nth_unstable_by(m - s, |x, y| c(x).total_cmp(&c(y)).then(x.cmp(y)));
            let left = t.lo.len();
            for _ in 0..2 {
                t.lo.push([0.0; 3]);
                t.hi.push([0.0; 3]);
                t.kid.push((0, 0));
            }
            t.kid[node] = (left as u32, 0);
            stack.push((left + 1, m, e));
            stack.push((left, s, m));
        }
        t
    }

    pub fn query(&self, lo: P3, hi: P3, out: &mut Vec<u32>) {
        out.clear();
        if self.idx.is_empty() {
            return;
        }
        let mut stack = vec![0usize];
        while let Some(i) = stack.pop() {
            if (0..3).any(|k| self.lo[i][k] > hi[k] || self.hi[i][k] < lo[k]) {
                continue;
            }
            let (a, n) = self.kid[i];
            if n > 0 {
                out.extend_from_slice(&self.idx[a as usize..(a + n) as usize]);
            } else {
                stack.extend([a as usize + 1, a as usize]);
            }
        }
    }
}

fn shadows(p: f64, q: f64, dir: f64) -> bool {
    if p == q { dir < 0.0 } else { p < q }
}

fn along(l: P3, r: P3, x: f64) -> [f64; 2] {
    let (dl, dr) = (x - l[0], x - r[0]);
    let left = dl.abs() < dr.abs();
    let k = if left { dl } else { dr } / (r[0] - l[0]);
    if !k.is_finite() {
        return [l[1], l[2]];
    }
    let from = if left { l } else { r };
    [k * (r[1] - l[1]) + from[1], k * (r[2] - l[2]) + from[2]]
}

fn meet(pl: P3, pr: P3, ql: P3, qr: P3) -> [f64; 4] {
    let (dl, dr) = (ql[1] - pl[1], qr[1] - pr[1]);
    let left = dl.abs() < dr.abs();
    let k = if left { dl } else { dr } / (dl - dr);
    let k = if k.is_finite() { k } else { 0.0 };
    let (pd, qd) = (pr[1] - pl[1], qr[1] - ql[1]);
    let own = pd.abs() < qd.abs();
    let (p, q) = if left { (pl, ql) } else { (pr, qr) };
    [k * (pr[0] - pl[0]) + p[0], k * if own { pd } else { qd } + if own { p[1] } else { q[1] }, k * (pr[2] - pl[2]) + p[2], k * (qr[2] - ql[2]) + q[2]]
}

fn far(a: P3, b: P3) -> f64 {
    (0..3).map(|k| (a[k] - b[k]) * (a[k] - b[k])).sum()
}

struct Pick {
    k: usize,
    on: bool,
}

impl Pick {
    fn take(&mut self, on: bool) -> Option<usize> {
        if self.k < 2 && (self.k == 0 || on != self.on) {
            self.on = on;
            self.k += 1;
            return Some(self.k - 1);
        }
        None
    }
}

pub struct Kernel<'a> {
    pub p: &'a Solid,
    pub q: &'a Solid,
    pub grow: f64,
}

type Hit4 = Option<(i32, [f64; 4])>;

impl Kernel<'_> {
    fn point_edge(&self, vert: P3, own: usize, e: &Solid, at: usize, back: bool) -> Option<(i32, [f64; 2])> {
        let h = e.half[at];
        let (s, t) = (e.pos[h.a as usize], e.pos[h.b as usize]);
        let n = &self.p.nrm;
        let mut k = if back {
            shadows(s[0], vert[0], self.grow * n[h.a as usize][0]) as i32 - shadows(t[0], vert[0], self.grow * n[h.b as usize][0]) as i32
        } else {
            shadows(vert[0], t[0], self.grow * n[own][0]) as i32 - shadows(vert[0], s[0], self.grow * n[own][0]) as i32
        };
        if k == 0 {
            return None;
        }
        let yz = along(s, t, vert[0]);
        if back {
            let dir = if far(s, vert) < far(t, vert) { n[h.a as usize][1] } else { n[h.b as usize][1] };
            if !shadows(yz[0], vert[1], self.grow * dir) {
                k = 0;
            }
        } else if !shadows(vert[1], yz[0], self.grow * n[own][1]) {
            k = 0;
        }
        Some((k, yz))
    }

    fn edge_edge(&self, p1: usize, q1: usize) -> Hit4 {
        let (hp, hq) = (self.p.half[p1], self.q.half[q1]);
        let (mut s, mut pick) = (0, Pick { k: 0, on: false });
        let (mut pp, mut qq) = ([[0.0; 3]; 2], [[0.0; 3]; 2]);
        for (i, v) in [hp.a, hp.b].into_iter().enumerate() {
            let at = self.p.pos[v as usize];
            if let Some((k, yz)) = self.point_edge(at, v as usize, self.q, q1, false) {
                s += if i == 0 { -k } else { k };
                if let Some(j) = pick.take(k != 0) {
                    (pp[j], qq[j]) = (at, [at[0], yz[0], yz[1]]);
                }
            }
        }
        for (i, v) in [hq.a, hq.b].into_iter().enumerate() {
            let at = self.q.pos[v as usize];
            if let Some((k, yz)) = self.point_edge(at, 0, self.p, p1, true) {
                s += if i == 0 { -k } else { k };
                if let Some(j) = pick.take(k != 0) {
                    (qq[j], pp[j]) = (at, [at[0], yz[0], yz[1]]);
                }
            }
        }
        if s == 0 {
            return None;
        }
        let x = meet(pp[0], pp[1], qq[0], qq[1]);
        let m = [x[0], x[1], x[2]];
        let dir = if far(self.p.pos[hp.a as usize], m) < far(self.p.pos[hp.b as usize], m) { self.p.nrm[hp.a as usize][2] } else { self.p.nrm[hp.b as usize][2] };
        Some((if shadows(x[2], x[3], self.grow * dir) { s } else { 0 }, x))
    }

    pub fn point_face(&self, v: usize, face: usize, ahead: bool) -> Option<(i32, f64)> {
        let (own, other) = if ahead { (self.p, self.q) } else { (self.q, self.p) };
        let at = own.pos[v];
        let (mut s, mut pick, mut lr) = (0, Pick { k: 0, on: false }, [[0.0; 3]; 2]);
        let (mut near, mut least) = (0usize, f64::INFINITY);
        for i in 0..3 {
            let e = face * 3 + i;
            let h = other.half[e];
            let f = if h.ahead() { e } else { h.pair as usize };
            if !ahead {
                let c = h.a as usize;
                let d = far(at, other.pos[c]);
                if d < least {
                    (near, least) = (c, d);
                }
            }
            if let Some((k, yz)) = self.point_edge(at, v, other, f, !ahead) {
                s += if ahead == h.ahead() { -k } else { k };
                if let Some(j) = pick.take(k != 0) {
                    lr[j] = [yz[0], yz[1], yz[1]];
                }
            }
        }
        if s == 0 {
            return None;
        }
        let z = along(lr[0], lr[1], at[1])[1];
        let hit = if ahead { shadows(at[2], z, self.grow * self.p.nrm[v][2]) } else { shadows(z, at[2], self.grow * self.p.nrm[near][2]) };
        Some((if hit { s } else { 0 }, z))
    }

    pub fn edge_face(&self, edge: usize, face: usize, ahead: bool) -> Option<(i32, P3)> {
        let (own, other) = if ahead { (self.p, self.q) } else { (self.q, self.p) };
        let h = own.half[edge];
        let (mut x, mut pick) = (0, Pick { k: 0, on: false });
        let (mut l, mut r) = ([[0.0; 3]; 2], [[0.0; 3]; 2]);
        for v in [h.a, h.b] {
            if let Some((s, z)) = self.point_face(v as usize, face, ahead) {
                x += if (v == h.a) == ahead { s } else { -s };
                if let Some(j) = pick.take(s != 0) {
                    let p = own.pos[v as usize];
                    (l[j], r[j]) = ([p[0], p[2], p[1]], [p[0], z, p[1]]);
                }
            }
        }
        for i in 0..3 {
            let e = face * 3 + i;
            let g = other.half[e];
            let f = if g.ahead() { e } else { g.pair as usize };
            if let Some((s, m)) = if ahead { self.edge_edge(edge, f) } else { self.edge_edge(f, edge) } {
                x -= if g.ahead() { s } else { -s };
                if let Some(j) = pick.take(s != 0) {
                    (l[j], r[j]) = ([m[0], m[2], m[1]], [m[0], m[3], m[1]]);
                    if !ahead {
                        (l[j][1], r[j][1]) = (r[j][1], l[j][1]);
                    }
                }
            }
        }
        if x == 0 {
            return None;
        }
        let m = meet(l[0], l[1], r[0], r[1]);
        Some((x, [m[0], m[3], m[1]]))
    }
}

pub struct Cuts {
    pub hits: Vec<(u32, u32, i32, P3)>,
    pub wind: Vec<i32>,
}

impl Solid {
    fn face(&self, f: usize) -> (P3, P3) {
        let p = [0, 1, 2].map(|k| self.pos[self.half[f * 3 + k].a as usize]);
        ([0, 1, 2].map(|k| p[0][k].min(p[1][k]).min(p[2][k])), [0, 1, 2].map(|k| p[0][k].max(p[1][k]).max(p[2][k])))
    }

    pub fn faces(&self) -> usize {
        self.half.len() / 3
    }

    pub fn tree(&self) -> Tree {
        Tree::new(&(0..self.faces()).map(|f| self.face(f)).collect::<Vec<_>>())
    }
}

fn root(p: &mut [u32], mut x: u32) -> u32 {
    while p[x as usize] != x {
        p[x as usize] = p[p[x as usize] as usize];
        x = p[x as usize];
    }
    x
}

pub fn cuts(k: &Kernel, tree: &Tree, ahead: bool) -> Cuts {
    let own = if ahead { k.p } else { k.q };
    let edges: Vec<usize> = (0..own.half.len()).filter(|i| own.half[*i].ahead()).collect();
    let hits: Vec<(u32, u32, i32, P3)> = crate::par::rows(edges.len().div_ceil(256) as u32, &|r| {
        let (mut out, mut near) = (Vec::new(), Vec::new());
        for &e in &edges[r as usize * 256..((r as usize + 1) * 256).min(edges.len())] {
            let (a, b) = (own.pos[own.half[e].a as usize], own.pos[own.half[e].b as usize]);
            tree.query([0, 1, 2].map(|i| a[i].min(b[i])), [0, 1, 2].map(|i| a[i].max(b[i])), &mut near);
            near.sort_unstable();
            out.extend(near.iter().filter_map(|f| k.edge_face(e, *f as usize, ahead).map(|(x, p)| (e as u32, *f, x, p))));
        }
        out
    }).into_iter().flatten().collect();
    let broken: std::collections::HashSet<u32> = hits.iter().map(|h| h.0).collect();
    let mut up: Vec<u32> = (0..own.pos.len() as u32).collect();
    for &e in edges.iter().filter(|e| !broken.contains(&(**e as u32))) {
        let (a, b) = (root(&mut up, own.half[e].a), root(&mut up, own.half[e].b));
        up[a.max(b) as usize] = a.min(b);
    }
    let of: Vec<u32> = (0..own.pos.len() as u32).map(|v| root(&mut up, v)).collect();
    let heads: Vec<u32> = (0..of.len() as u32).filter(|v| of[*v as usize] == *v).collect();
    let told: HashMap<u32, i32> = heads.iter().copied().zip(crate::par::rows(heads.len() as u32, &|i| {
        let v = heads[i as usize] as usize;
        let (p, mut near) = (own.pos[v], Vec::new());
        tree.query([p[0], p[1], f64::NEG_INFINITY], [p[0], p[1], f64::INFINITY], &mut near);
        near.iter().filter_map(|f| k.point_face(v, *f as usize, ahead)).map(|x| if ahead { x.0 } else { -x.0 }).sum::<i32>()
    })).collect();
    Cuts { hits, wind: of.iter().map(|r| told[r]).collect() }
}
