use crate::mesh::Mesh;
use crate::normals;
use crate::v::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Union,
    Subtract,
    Intersect,
}

type D3 = [f64; 3];

fn d3(v: V3) -> D3 {
    v.map(|x| x as f64)
}
fn dsub(a: D3, b: D3) -> D3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn ddot(a: D3, b: D3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn dcross(a: D3, b: D3) -> D3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

#[derive(Clone, Copy)]
struct Vx {
    p: D3,
    n: D3,
    uv: [f64; 2],
    col: [f64; 4],
}

impl Vx {
    fn lerp(&self, o: &Vx, t: f64) -> Vx {
        let l = |a: f64, b: f64| a + (b - a) * t;
        Vx { p: [0, 1, 2].map(|k| l(self.p[k], o.p[k])), n: [0, 1, 2].map(|k| l(self.n[k], o.n[k])), uv: [0, 1].map(|k| l(self.uv[k], o.uv[k])), col: [0, 1, 2, 3].map(|k| l(self.col[k], o.col[k])) }
    }
}

#[derive(Clone, Copy)]
struct Plane {
    n: D3,
    w: f64,
}

impl Plane {
    fn of(a: D3, b: D3, c: D3) -> Option<Plane> {
        let n = dcross(dsub(b, a), dsub(c, a));
        let l = ddot(n, n).sqrt();
        (l > 1e-300).then(|| {
            let n = n.map(|x| x / l);
            Plane { n, w: ddot(n, a) }
        })
    }
    fn flip(&mut self) {
        self.n = self.n.map(|x| -x);
        self.w = -self.w;
    }
}

#[derive(Clone)]
struct Poly {
    v: Vec<Vx>,
    plane: Plane,
    mat: u16,
}

impl Poly {
    fn flip(&mut self) {
        self.v.reverse();
        for v in &mut self.v {
            v.n = v.n.map(|x| -x);
        }
        self.plane.flip();
    }
}

enum Side {
    CoFront(Poly),
    CoBack(Poly),
    Front(Poly),
    Back(Poly),
    Split(Option<Poly>, Option<Poly>),
}

fn split(pl: &Plane, p: Poly, eps: f64) -> Side {
    const FRONT: u8 = 1;
    const BACK: u8 = 2;
    let ty: Vec<u8> = p.v.iter().map(|v| {
        let t = ddot(pl.n, v.p) - pl.w;
        if t < -eps { BACK } else if t > eps { FRONT } else { 0 }
    }).collect();
    match ty.iter().fold(0, |a, t| a | t) {
        0 => if ddot(pl.n, p.plane.n) > 0.0 { Side::CoFront(p) } else { Side::CoBack(p) },
        FRONT => Side::Front(p),
        BACK => Side::Back(p),
        _ => {
            let (mut f, mut b) = (Vec::new(), Vec::new());
            let n = p.v.len();
            for i in 0..n {
                let j = (i + 1) % n;
                let (ti, tj, vi, vj) = (ty[i], ty[j], &p.v[i], &p.v[j]);
                if ti != BACK {
                    f.push(*vi);
                }
                if ti != FRONT {
                    b.push(*vi);
                }
                if (ti | tj) == FRONT | BACK {
                    let t = (pl.w - ddot(pl.n, vi.p)) / ddot(pl.n, dsub(vj.p, vi.p));
                    let v = vi.lerp(vj, t);
                    f.push(v);
                    b.push(v);
                }
            }
            let mk = |v: Vec<Vx>| (v.len() >= 3).then(|| Poly { v, plane: p.plane, mat: p.mat });
            Side::Split(mk(f), mk(b))
        }
    }
}

const NONE: u32 = u32::MAX;

struct Node {
    plane: Option<Plane>,
    front: u32,
    back: u32,
    polys: Vec<Poly>,
}

struct Bsp {
    nodes: Vec<Node>,
    eps: f64,
}

impl Bsp {
    fn new(polys: Vec<Poly>, eps: f64) -> Bsp {
        let mut b = Bsp { nodes: vec![Node { plane: None, front: NONE, back: NONE, polys: Vec::new() }], eps };
        b.build(polys);
        b
    }

    fn child(&mut self, ni: usize, front: bool) -> usize {
        let c = if front { self.nodes[ni].front } else { self.nodes[ni].back };
        if c != NONE {
            return c as usize;
        }
        self.nodes.push(Node { plane: None, front: NONE, back: NONE, polys: Vec::new() });
        let c = (self.nodes.len() - 1) as u32;
        if front { self.nodes[ni].front = c } else { self.nodes[ni].back = c }
        c as usize
    }

    fn build(&mut self, polys: Vec<Poly>) {
        let mut stack = vec![(0usize, polys)];
        while let Some((ni, ps)) = stack.pop() {
            if ps.is_empty() {
                continue;
            }
            let pl = *self.nodes[ni].plane.get_or_insert(ps[0].plane);
            let (mut f, mut b) = (Vec::new(), Vec::new());
            for p in ps {
                match split(&pl, p, self.eps) {
                    Side::CoFront(p) | Side::CoBack(p) => self.nodes[ni].polys.push(p),
                    Side::Front(p) => f.push(p),
                    Side::Back(p) => b.push(p),
                    Side::Split(x, y) => {
                        f.extend(x);
                        b.extend(y);
                    }
                }
            }
            if !f.is_empty() {
                let c = self.child(ni, true);
                stack.push((c, f));
            }
            if !b.is_empty() {
                let c = self.child(ni, false);
                stack.push((c, b));
            }
        }
    }

    fn clip(&self, polys: Vec<Poly>) -> Vec<Poly> {
        let mut out = Vec::new();
        let mut stack = vec![(0usize, polys)];
        while let Some((ni, ps)) = stack.pop() {
            let node = &self.nodes[ni];
            let Some(pl) = node.plane else {
                out.extend(ps);
                continue;
            };
            let (mut f, mut b) = (Vec::new(), Vec::new());
            for p in ps {
                match split(&pl, p, self.eps) {
                    Side::CoFront(p) | Side::Front(p) => f.push(p),
                    Side::CoBack(p) | Side::Back(p) => b.push(p),
                    Side::Split(x, y) => {
                        f.extend(x);
                        b.extend(y);
                    }
                }
            }
            if node.front != NONE { stack.push((node.front as usize, f)) } else { out.extend(f) }
            if node.back != NONE {
                stack.push((node.back as usize, b));
            }
        }
        out
    }

    fn clip_to(&mut self, other: &Bsp) {
        for i in 0..self.nodes.len() {
            let ps = std::mem::take(&mut self.nodes[i].polys);
            self.nodes[i].polys = other.clip(ps);
        }
    }

    fn invert(&mut self) {
        for n in &mut self.nodes {
            n.polys.iter_mut().for_each(Poly::flip);
            if let Some(p) = &mut n.plane {
                p.flip();
            }
            std::mem::swap(&mut n.front, &mut n.back);
        }
    }

    fn all(&self) -> Vec<Poly> {
        self.nodes.iter().flat_map(|n| n.polys.iter().cloned()).collect()
    }
}

fn polys(m: &Mesh, mat_map: &[u16]) -> Vec<Poly> {
    let mut out = Vec::with_capacity(m.nt());
    for t in 0..m.nt() {
        let c = m.tri(t);
        let Some(plane) = Plane::of(d3(m.pos[c[0]]), d3(m.pos[c[1]]), d3(m.pos[c[2]])) else { continue };
        let v = c.iter().map(|&i| Vx { p: d3(m.pos[i]), n: d3(m.nrm[i]), uv: [m.uv[i][0] as f64, m.uv[i][1] as f64], col: m.col[i].map(|x| x as f64) }).collect();
        out.push(Poly { v, plane, mat: mat_map[m.tri_mat[t] as usize] });
    }
    out
}

pub fn boolean(a: &Mesh, b: &Mesh, op: Op, crease_deg: f32) -> Mesh {
    let mut out = Mesh::new();
    out.mats = a.mats.clone();
    let map_a: Vec<u16> = (0..a.mats.len().max(1) as u16).collect();
    let map_b: Vec<u16> = (0..b.mats.len().max(1)).map(|i| out.mat(b.mats.get(i).map_or("", |s| s.as_str()))).collect();
    let (lo, hi) = { let (a0, a1) = a.bounds(); let (b0, b1) = b.bounds(); (vmin(a0, b0), vmax(a1, b1)) };
    let eps = (dist(lo, hi) as f64 * 1e-7).max(1e-12);
    let mut x = Bsp::new(polys(a, &map_a), eps);
    let mut y = Bsp::new(polys(b, &map_b), eps);
    match op {
        Op::Union => {
            x.clip_to(&y);
            y.clip_to(&x);
            y.invert();
            y.clip_to(&x);
            y.invert();
            x.build(y.all());
        }
        Op::Subtract => {
            x.invert();
            x.clip_to(&y);
            y.clip_to(&x);
            y.invert();
            y.clip_to(&x);
            y.invert();
            x.build(y.all());
            x.invert();
        }
        Op::Intersect => {
            x.invert();
            y.clip_to(&x);
            y.invert();
            x.clip_to(&y);
            y.clip_to(&x);
            x.build(y.all());
            x.invert();
        }
    }
    for p in x.all() {
        let ids: Vec<u32> = p.v.iter().map(|v| out.push(v.p.map(|c| c as f32), norm_or(v.n.map(|c| c as f32), p.plane.n.map(|c| c as f32)), [v.uv[0] as f32, v.uv[1] as f32], v.col.map(|c| (c + 0.5).clamp(0.0, 255.0) as u8))).collect();
        for k in 1..ids.len() - 1 {
            let (pa, pb, pc) = (out.pos[ids[0] as usize], out.pos[ids[k] as usize], out.pos[ids[k + 1] as usize]);
            if len(cross(sub(pb, pa), sub(pc, pa))) > 1e-12 {
                out.push_tri(ids[0], ids[k], ids[k + 1], p.mat);
            }
        }
    }
    if out.mats.is_empty() {
        out.mats.push(String::new());
    }
    crate::tjunc::seal(&mut out, (eps * 10.0) as f32);
    normals::auto(&mut out, crease_deg);
    normals::merge_same(&mut out);
    out
}
