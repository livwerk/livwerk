use crate::bool_isect::{P3, cross, dot, norm, sub};
use crate::bool_net::{Net, area, len};
use engine_core_mesh::Mesh;
use engine_core_mesh::v::mul;

const FLAT: f64 = 2e-5;

pub struct Cloth<'a> {
    pub a: &'a Mesh,
    pub b: &'a Mesh,
    pub sa: &'a [u32],
    pub sb: &'a [u32],
    pub map: Vec<u16>,
    pub turn: [f32; 2],
}

pub type Attr = [f32; 9];

pub struct Plane {
    p: [P3; 3],
    attr: [Attr; 3],
    thin: bool,
}

pub fn low(p: [P3; 3]) -> f64 {
    let wide = [0, 1, 2].map(|k| len(sub(p[(k + 1) % 3], p[k])));
    len(area(p)) / wide[0].max(wide[1]).max(wide[2]).max(1e-300)
}

impl Plane {
    pub fn at(&self, q: P3) -> Attr {
        let [a, b, c] = self.p;
        if self.thin {
            let near = |k: usize| { let d = sub(q, self.p[k]); dot(d, d) };
            return self.attr[(0..3).min_by(|i, j| near(*i).total_cmp(&near(*j))).unwrap_or(0)];
        }
        let (u, v, o) = (sub(b, a), sub(c, a), sub(q, a));
        let n = cross(u, v);
        let d = dot(n, n);
        let (s, t) = (dot(cross(o, v), n) / d, dot(cross(u, o), n) / d);
        std::array::from_fn(|k| (self.attr[0][k] as f64 * (1.0 - s - t) + self.attr[1][k] as f64 * s + self.attr[2][k] as f64 * t) as f32)
    }
}

impl Cloth<'_> {
    pub fn first(&self, face: u32) -> bool {
        (face as usize) < self.sa.len()
    }

    pub fn front(&self, face: u32) -> P3 {
        let (m, t) = self.from(face);
        norm(area(m.tri(t).map(|i| m.pos[i].map(|x| x as f64))).map(|x| x * self.turn[!self.first(face) as usize] as f64))
    }

    fn from(&self, face: u32) -> (&Mesh, usize) {
        let n = self.sa.len();
        if self.first(face) { (self.a, self.sa[face as usize] as usize) } else { (self.b, self.sb[face as usize - n] as usize) }
    }

    pub fn mat(&self, face: u32) -> u16 {
        let (m, t) = self.from(face);
        if self.first(face) { m.tri_mat[t] } else { self.map[m.tri_mat[t] as usize] }
    }

    pub fn plane(&self, face: u32) -> Plane {
        let (m, t) = self.from(face);
        let v = m.tri(t);
        let p = v.map(|i| m.pos[i].map(|x| x as f64));
        let turn = self.turn[!self.first(face) as usize];
        let attr = v.map(|i| { let (c, n) = (m.col[i], mul(m.nrm[i], turn)); [m.uv[i][0], m.uv[i][1], c[0] as f32, c[1] as f32, c[2] as f32, c[3] as f32, n[0], n[1], n[2]] });
        let wide = [0, 1, 2].map(|k| len(sub(p[(k + 1) % 3], p[k])));
        Plane { p, attr, thin: low(p) <= wide[0].max(wide[1]).max(wide[2]) * 1e-4 }
    }
}

pub fn zones(net: &mut Net, cloth: &Cloth) {
    let mut order: Vec<(f64, u32)> = net.live().filter(|t| net.hot[*t as usize]).map(|t| (len(area(net.corners(t))), t)).collect();
    order.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut own = vec![false; net.tri.len()];
    for (_, t) in order {
        if own[t as usize] {
            continue;
        }
        own[t as usize] = true;
        let (seed, p) = (net.tag[t as usize], net.corners(t));
        let (plane, mat, n) = (cloth.plane(seed), cloth.mat(seed), norm(area(p)));
        let fits = |net: &Net, o: u32| {
            let (q, tag) = (net.corners(o), net.tag[o as usize]);
            if cloth.mat(tag) != mat || q.iter().any(|x| dot(n, sub(*x, p[0])).abs() > FLAT) {
                return false;
            }
            let c = area(q);
            if low(q) < 1.2e-5 {
                return true;
            }
            let own = cloth.plane(tag);
            dot(c, n) > len(c) * (1.0 - 5e-7) && (own.thin || plane.thin || q.iter().all(|x| {
                let (a, b) = (own.at(*x), plane.at(*x));
                (0..9).all(|k| (a[k] - b[k]).abs() < if k < 2 { 2e-4 * (1.0 + a[k].abs()) } else if k < 6 { 2.5 } else { 0.03 })
            }))
        };
        let (mut l, mut k) = (vec![t], 0);
        while k < l.len() {
            for i in 0..3 {
                let o = net.twin(l[k] * 3 + i) / 3;
                if !own[o as usize] && net.hot[o as usize] && fits(net, o) {
                    own[o as usize] = true;
                    net.tag[o as usize] = seed;
                    l.push(o);
                }
            }
            k += 1;
        }
    }
}
