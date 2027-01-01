use engine_core_base::fm;
use engine_core_mesh::Mesh;
use engine_core_mesh::v::*;

#[derive(Clone, Copy)]
pub struct Frame {
    pub at: V3,
    pub along: V3,
    pub up: V3,
}

#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub radius: f32,
    pub twist: f32,
    pub link: Option<[f32; 2]>,
}

pub struct Skin {
    rings: Vec<(u32, f32)>,
    verts: Vec<(u32, V3)>,
    nrm: Vec<V3>,
    uv: Vec<V2>,
    idx: Vec<u32>,
}

fn strips(n: usize, joints: &[usize]) -> Vec<(usize, usize)> {
    let mut from = 0;
    joints.iter().copied().chain([n - 1]).map(|to| {
        let size = to - from + 1 + (from > 0) as usize + (to < n - 1) as usize;
        let out = (from, size);
        from = to + 1;
        out
    }).collect()
}

fn blend(l: &[Frame], u: f32) -> Frame {
    let i = (u as usize).min(l.len() - 2);
    let t = u - i as f32;
    let at = |k: isize| l[(i as isize + k).clamp(0, l.len() as isize - 1) as usize].at;
    let (a, b, c, d) = (at(-1), at(0), at(1), at(2));
    let p = [0, 1, 2].map(|k| 0.5 * (2.0 * b[k] + (c[k] - a[k]) * t + (2.0 * a[k] - 5.0 * b[k] + 4.0 * c[k] - d[k]) * t * t + (3.0 * b[k] - a[k] - 3.0 * c[k] + d[k]) * t * t * t));
    let q = [0, 1, 2].map(|k| 0.5 * ((c[k] - a[k]) + 2.0 * (2.0 * a[k] - 5.0 * b[k] + 4.0 * c[k] - d[k]) * t + 3.0 * (3.0 * b[k] - a[k] - 3.0 * c[k] + d[k]) * t * t));
    let along = norm_or(q, l[i].along);
    let up = lerp(l[i].up, l[i + 1].up, t);
    Frame { at: p, along, up: norm_or(sub(up, mul(along, dot(up, along))), perp(along)) }
}

impl Skin {
    pub fn new(n: usize, rest: f32, joints: &[usize], look: Look) -> Skin {
        let mut s = Skin { rings: Vec::new(), verts: Vec::new(), nrm: Vec::new(), uv: Vec::new(), idx: Vec::new() };
        let mut done = 0.0;
        for (k, (_, size)) in strips(n, joints).into_iter().enumerate() {
            match look.link {
                Some(l) => (0..size - 1).for_each(|i| s.link(k as u32, i as f32 + 0.5, l, i % 2 == 1)),
                None => done += s.tube(k as u32, size, rest, look, done),
            }
        }
        s
    }

    fn put(&mut self, ring: u32, p: V3, n: V3, uv: V2) -> u32 {
        self.verts.push((ring, p));
        self.nrm.push(n);
        self.uv.push(uv);
        self.verts.len() as u32 - 1
    }

    fn tube(&mut self, strip: u32, size: usize, rest: f32, look: Look, from: f32) -> f32 {
        let (r, long) = (look.radius, (size - 1) as f32 * rest);
        let sides = if look.twist > 0.0 { 18 } else { 12 };
        let gap = if look.twist > 0.0 { r * 0.8 } else { rest };
        let m = ((long / gap).ceil() as usize).clamp(size - 1, 1400);
        let bow = |a: f32| if look.twist > 0.0 { 0.86 + 0.14 * fm::absf(fm::cosf(a * 1.5)) } else { 1.0 };
        let first = self.verts.len() as u32;
        for i in 0..=m {
            let (u, ring) = ((size - 1) as f32 * i as f32 / m as f32, self.rings.len() as u32);
            self.rings.push((strip, u));
            let s = from + long * i as f32 / m as f32;
            let lean = s / r * look.twist;
            for k in 0..=sides {
                let a = std::f32::consts::TAU * k as f32 / sides as f32;
                let (c, d) = (fm::cosf(a), fm::sinf(a));
                let slope = (bow(a + 0.05 - lean) - bow(a - 0.05 - lean)) / 0.1;
                let n = norm([0.0, c + slope * d, d - slope * c]);
                self.put(ring, [0.0, c * r * bow(a - lean), d * r * bow(a - lean)], n, [k as f32 / sides as f32, s / (r * std::f32::consts::TAU)]);
            }
        }
        let wide = sides as u32 + 1;
        for i in 0..m as u32 {
            for k in 0..sides as u32 {
                let (a, b) = (first + i * wide + k, first + (i + 1) * wide + k);
                self.idx.extend([a, a + 1, b, b, a + 1, b + 1]);
            }
        }
        for end in [0, m as u32] {
            let (ring, n) = (self.verts[(first + end * wide) as usize].0, [if end == 0 { -1.0 } else { 1.0 }, 0.0, 0.0]);
            let c = self.put(ring, [0.0; 3], n, [0.5; 2]);
            for k in 0..sides {
                let p = self.verts[(first + end * wide) as usize + k].1;
                self.put(ring, p, n, [0.0; 2]);
            }
            for k in 0..sides as u32 {
                let (a, b) = (c + 1 + k, c + 1 + (k + 1) % sides as u32);
                self.idx.extend(if end == 0 { [c, b, a] } else { [c, a, b] });
            }
        }
        long
    }

    fn link(&mut self, strip: u32, u: f32, [pitch, wire]: [f32; 2], odd: bool) {
        let ring = self.rings.len() as u32;
        self.rings.push((strip, u));
        let (bend, half) = (pitch * 0.36, pitch * 0.5 + wire - pitch * 0.36);
        let (round, sides) = (10usize, 8usize);
        let mut line: Vec<(V2, V2)> = Vec::new();
        for (c, from) in [(half, -90.0f32), (-half, 90.0)] {
            line.extend((0..=round).map(|i| { let a = rad(from + 180.0 * i as f32 / round as f32); let d = [fm::cosf(a), fm::sinf(a)]; ([c + d[0] * bend, d[1] * bend], d) }));
        }
        let first = self.verts.len() as u32;
        for (p, d) in &line {
            for k in 0..sides {
                let a = std::f32::consts::TAU * k as f32 / sides as f32;
                let (c, s) = (fm::cosf(a), fm::sinf(a));
                let n = [d[0] * c, d[1] * c, s];
                let q = [p[0] + n[0] * wire, p[1] + n[1] * wire, n[2] * wire];
                let t = |v: V3| if odd { [v[0], -v[2], v[1]] } else { v };
                self.put(ring, t(q), t(n), [k as f32 / sides as f32, 0.0]);
            }
        }
        let (m, w) = (line.len() as u32, sides as u32);
        for i in 0..m {
            for k in 0..w {
                let (a, b) = (first + i * w + k, first + i * w + (k + 1) % w);
                let (c, d) = (first + (i + 1) % m * w + k, first + (i + 1) % m * w + (k + 1) % w);
                self.idx.extend([a, c, b, b, c, d]);
            }
        }
    }

    pub fn rebind(&mut self, strips: &[Vec<Frame>], pos: &[V3]) {
        let own = self.pose(strips).0;
        if own.len() == pos.len() && own.iter().zip(pos).all(|(a, b)| dist(*a, *b) < 1e-5) {
            return;
        }
        let size = own.iter().zip(own.iter().skip(1)).map(|(a, b)| dist(*a, *b)).sum::<f32>() / own.len().max(1) as f32;
        let grid = crate::grid::Grid::new(&own, size.max(1e-4) * 2.0);
        let mut verts = Vec::with_capacity(pos.len());
        for p in pos {
            let (mut best, mut reach) = ((f32::MAX, 0u32), size.max(1e-4));
            while best.0 == f32::MAX && reach < 1e3 {
                reach *= 2.0;
                if reach > size * 9.0 {
                    best = own.iter().enumerate().map(|(i, q)| (dist(*p, *q), i as u32)).fold(best, |a, b| if b.0 < a.0 { b } else { a });
                } else {
                    grid.near(*p, reach.min(size.max(1e-4) * 2.0), |i| { let d = dist(*p, own[i as usize]); if d < best.0 || d == best.0 && i < best.1 { best = (d, i) } });
                }
            }
            let ring = self.verts[best.1 as usize].0;
            let (s, u) = self.rings[ring as usize];
            let f = blend(&strips[s as usize], u);
            let d = sub(*p, f.at);
            verts.push((ring, [dot(d, f.along), dot(d, f.up), dot(d, cross(f.along, f.up))]));
        }
        self.verts = verts;
    }

    pub fn pose(&self, strips: &[Vec<Frame>]) -> (Vec<V3>, Vec<V3>) {
        let rings: Vec<(Frame, V3)> = self.rings.iter().map(|(s, u)| { let f = blend(&strips[*s as usize], *u); (f, cross(f.along, f.up)) }).collect();
        let turn = |r: u32, v: V3| { let (f, side) = &rings[r as usize]; add(add(mul(f.along, v[0]), mul(f.up, v[1])), mul(*side, v[2])) };
        (self.verts.iter().map(|(r, p)| add(rings[*r as usize].0.at, turn(*r, *p))).collect(), self.verts.iter().zip(&self.nrm).map(|((r, _), n)| turn(*r, *n)).collect())
    }

    pub fn mesh(&self, strips: &[Vec<Frame>], mat: &str) -> Mesh {
        let (pos, nrm) = self.pose(strips);
        let mut m = Mesh::new();
        let k = m.mat(mat);
        pos.iter().zip(&nrm).zip(&self.uv).for_each(|((p, n), uv)| drop(m.push(*p, *n, *uv, [255; 4])));
        m.idx = self.idx.clone();
        m.tri_mat = vec![k; self.idx.len() / 3];
        m
    }
}
