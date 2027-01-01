use crate::cloth_net::{Net, Sheet};
use engine_core_mesh::Xf;
use engine_core_mesh::v::*;
use std::collections::BTreeMap;

pub struct Shape {
    pub outline: Vec<V2>,
    pub cuts: Vec<usize>,
    pub place: Xf,
    pub wrap: V2,
    pub grade: V2,
}

struct Edge {
    a: u32,
    b: u32,
    rest: f32,
    soft: f32,
}

struct Hinge {
    v: [u32; 4],
    k: [f32; 4],
    soft: f32,
}

pub struct Patch {
    edges: Vec<Edge>,
    hinges: Vec<Hinge>,
    leash: Vec<(u32, u32, f32)>,
    pub tris: Vec<[u32; 3]>,
    pub sides: Vec<Vec<u32>>,
    pub uv: Vec<V2>,
}

impl Shape {
    pub fn counts(&self, cell: f32) -> Vec<usize> {
        (0..self.cuts.len()).map(|k| ((crate::sew_panel::poly_len(&crate::sew_panel::edge_poly(&self.outline, &self.cuts, k)) / cell).ceil() as usize + 1).max(2)).collect()
    }

    fn put(&self, q: V2) -> V3 {
        if self.wrap[0] < 1e-6 {
            return self.place.point([q[0], q[1], 0.0]);
        }
        let (lo, hi) = self.outline.iter().fold((f32::MAX, f32::MIN), |s, p| (s.0.min(p[1]), s.1.max(p[1])));
        let r = self.wrap[0] + (self.wrap[1] - self.wrap[0]) * (hi - q[1]) / (hi - lo).max(1e-6);
        let a = q[0] / r;
        self.place.point([r * engine_core_base::fm::sinf(a), q[1], r * engine_core_base::fm::cosf(a) - self.wrap[0]])
    }
}

fn flat(a: V2, b: V2) -> V2 {
    [b[0] - a[0], b[1] - a[1]]
}

fn size(d: V2) -> f32 {
    (d[0] * d[0] + d[1] * d[1]).sqrt()
}

fn cot(a: V2, b: V2) -> f32 {
    (a[0] * b[0] + a[1] * b[1]) / (a[0] * b[1] - a[1] * b[0]).abs().max(1e-12)
}

impl Patch {
    pub fn new(shape: &Shape, cell: f32, counts: &[usize], pull: V2, shear: f32, bend: V2) -> Result<(Patch, Vec<V3>, Vec<f32>), String> {
        let m = crate::sew_panel::mesh(&shape.outline, &shape.cuts, counts, cell)?;
        let (xmin, ymax) = m.flat.iter().fold((f32::MAX, f32::MIN), |s, q| (s.0.min(q[0]), s.1.max(q[1])));
        let rest: Vec<V2> = m.flat.iter().map(|q| [q[0] * shape.grade[0], q[1] * shape.grade[1]]).collect();
        let area = |t: &[u32; 3]| { let (p, q) = (flat(rest[t[0] as usize], rest[t[1] as usize]), flat(rest[t[0] as usize], rest[t[2] as usize])); (p[0] * q[1] - p[1] * q[0]).abs() * 0.5 };
        let mut own = vec![0f32; rest.len()];
        let mut sides: BTreeMap<(u32, u32), Vec<(u32, f32)>> = BTreeMap::new();
        for t in &m.tris {
            let a = area(t);
            for k in 0..3 {
                own[t[k] as usize] += a / 3.0;
                let (p, q) = (t[k], t[(k + 1) % 3]);
                sides.entry((p.min(q), p.max(q))).or_default().push((t[(k + 2) % 3], a));
            }
        }
        let (mut edges, mut hinges) = (Vec::new(), Vec::new());
        for ((a, b), opp) in &sides {
            let d = flat(rest[*a as usize], rest[*b as usize]);
            let l = size(d).max(1e-6);
            let (c2, s2) = ((d[0] / l).powi(2), (d[1] / l).powi(2));
            let give = c2 * c2 / pull[0] + s2 * s2 / pull[1] + c2 * s2 / shear;
            edges.push(Edge { a: *a, b: *b, rest: l, soft: give * l * l / opp.iter().map(|o| o.1).sum::<f32>().max(1e-9) });
            if let [(c, ac), (e, ae)] = opp[..] {
                let (p0, p1, p2, p3) = (rest[*a as usize], rest[*b as usize], rest[c as usize], rest[e as usize]);
                let (c01, c02, c03, c04) = (cot(flat(p0, p1), flat(p0, p2)), cot(flat(p0, p1), flat(p0, p3)), cot(flat(p1, p0), flat(p1, p2)), cot(flat(p1, p0), flat(p1, p3)));
                let stiff = bend[0] * s2 + bend[1] * c2;
                hinges.push(Hinge { v: [*a, *b, c, e], k: [c03 + c04, c01 + c02, -c01 - c03, -c02 - c04], soft: (ac + ae) / (3.0 * stiff.max(1e-9)) });
            }
        }
        edges.sort_by(|x, y| { let h = |e: &Edge| rest[e.a as usize][1].max(rest[e.b as usize][1]); h(y).total_cmp(&h(x)) });
        let pos = m.flat.iter().map(|q| shape.put(*q)).collect();
        let sides = m.sides.iter().map(|s| s.iter().map(|v| *v as u32).collect()).collect();
        Ok((Patch { edges, hinges, leash: Vec::new(), tris: m.tris.iter().map(|t| [t[0], t[1], t[2]]).collect(), sides, uv: m.flat.iter().map(|q| [q[0] - xmin, ymax - q[1]]).collect() }, pos, own))
    }

    pub fn draw_in(&mut self, pull: &crate::cloth_shirr::Shirr) {
        let line: Vec<V2> = self.sides[pull.side].iter().map(|i| self.uv[*i as usize]).collect();
        let to = |p: V2| crate::cloth_shirr::along(&line, p);
        for e in &mut self.edges {
            let (p, q) = (self.uv[e.a as usize], self.uv[e.b as usize]);
            let (d, s) = to([(p[0] + q[0]) * 0.5, (p[1] + q[1]) * 0.5]);
            if d < pull.fade {
                let run = ((to(q).1 - to(p).1).abs() / size(flat(p, q)).max(1e-9)).min(1.0);
                let g = pull.tight(d);
                let _ = s;
                e.rest *= (run * run * g * g + 1.0 - run * run).sqrt();
            }
        }
    }

    pub fn tether(&mut self, held: &[u32]) {
        let pull: Vec<(u32, u32, f32)> = self.edges.iter().map(|e| (e.a, e.b, e.rest)).collect();
        let pins: Vec<(usize, V3)> = held.iter().map(|h| (*h as usize, [0.0; 3])).collect();
        self.leash = if pins.is_empty() { Vec::new() } else { engine_core_sim::cloth::far(self.uv.len(), &pull, pins.iter().map(|p| p.0 as u32)) };
    }

    pub fn solve(&self, net: &mut Net, from: usize, dt: f32, passes: usize, turn: bool) {
        let k = 1.0 / (dt * dt);
        let (hs, es) = (self.hinges.len(), self.edges.len());
        for i in 0..hs {
            let h = &self.hinges[if turn { hs - 1 - i } else { i }];
            let v = h.v.map(|i| i as usize + from);
            let mut e = [0f32; 3];
            (0..4).for_each(|i| e = madd(e, net.point(v[i]), h.k[i]));
            let ww: f32 = (0..4).map(|i| net.w[v[i]] * h.k[i] * h.k[i]).sum();
            let s = 1.0 / (ww + h.soft * k / net.stiff[v[0]].max(1e-3) + 1e-9);
            for i in 0..4 {
                for a in 0..3 {
                    net.p[a][v[i]] -= net.w[v[i]] * h.k[i] * e[a] * s;
                }
            }
        }
        for pass in 0..passes {
            let back = (pass % 2 == 1) != turn;
            for i in 0..es {
                let e = &self.edges[if back { es - 1 - i } else { i }];
                let (a, b) = (e.a as usize + from, e.b as usize + from);
                let ww = net.w[a] + net.w[b];
                if ww <= 0.0 {
                    continue;
                }
                let d = sub(net.point(b), net.point(a));
                let l = len(d).max(1e-9);
                let s = (l - e.rest * net.slack[0][a]) / l / (ww + e.soft * k / passes as f32);
                for q in 0..3 {
                    net.p[q][a] += net.w[a] * s * d[q];
                    net.p[q][b] -= net.w[b] * s * d[q];
                }
            }
        }
        for (i, p, most) in &self.leash {
            let (i, p) = (*i as usize + from, *p as usize + from);
            let d = sub(net.point(i), net.point(p));
            let l = len(d);
            if l > *most && net.w[i] > 0.0 {
                let to = madd(net.point(p), d, most / l);
                (0..3).for_each(|q| net.p[q][i] = to[q]);
            }
        }
    }
}

impl Patch {
    pub fn strain(&self, net: &Net, from: usize) -> Vec<f32> {
        self.edges.iter().map(|e| (dist(net.point(e.a as usize + from), net.point(e.b as usize + from)) / (e.rest * net.slack[0][e.a as usize + from]) - 1.0).abs()).collect()
    }
}

pub fn slab(n: usize, pull: V2, shear: f32, bend: V2, thick: f32, grip: f32, cell: f32, patch: usize) -> Sheet {
    Sheet { from: 0, h: 1, w: n, du: cell, dv: cell, pull, shear, bend, thick, grip, patch: Some(patch) }
}
