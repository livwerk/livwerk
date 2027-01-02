use crate::scene::Geo;
use crate::tri::tri_hit;
use engine_core_base::fm;
use engine_core_mesh::v::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Feel {
    pub long: f32,
    pub round: f32,
    pub tilt: f32,
    pub gloss: f32,
}

impl Default for Feel {
    fn default() -> Feel {
        Feel { long: 0.35, round: 0.35, tilt: 2.0, gloss: 1.0 }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Coat {
    pub segs: u32,
    pub pts: Vec<[f32; 4]>,
    pub tint: Vec<[[u8; 4]; 2]>,
    pub mat: u32,
    pub obj: u32,
    pub feel: Feel,
}

#[derive(Clone, Copy, Debug)]
pub struct Fiber {
    pub t: V3,
    pub off: V3,
    pub r: f32,
    pub wet: f32,
    pub feel: Feel,
}

pub const TRIS: usize = 4;

fn xyz(p: [f32; 4]) -> V3 {
    [p[0], p[1], p[2]]
}

pub fn twist(strand: u32) -> f32 {
    (strand.wrapping_mul(0x9e37_79b9) >> 16) as f32 * (fm::PIF / 65536.0)
}

impl Coat {
    pub fn strands(&self) -> usize {
        self.tint.len()
    }

    pub fn bare(&self) -> Coat {
        Coat { segs: self.segs, pts: Vec::new(), tint: self.tint.clone(), mat: self.mat, obj: self.obj, feel: self.feel }
    }

    pub fn parts(&self) -> usize {
        self.strands() * self.segs as usize
    }

    fn at(&self, strand: usize, i: usize) -> [f32; 4] {
        self.pts[strand * (self.segs as usize + 1) + i]
    }

    pub fn along(&self, strand: usize, i: usize) -> V3 {
        let n = self.segs as usize;
        norm_or(sub(xyz(self.at(strand, (i + 1).min(n))), xyz(self.at(strand, i.saturating_sub(1)))), Y)
    }

    fn sides(&self, strand: usize, i: usize) -> (V3, V3) {
        let (t0, t) = (self.along(strand, 0), self.along(strand, i));
        let (a, q) = (twist(strand as u32), perp(t0));
        let to = add(mul(q, fm::cosf(a)), mul(cross(t0, q), fm::sinf(a)));
        let s = madd(to, t, -dot(to, t));
        let s = if len(s) < 0.05 { perp(t) } else { norm(s) };
        (s, cross(t, s))
    }

    pub fn corners(&self, strand: usize, i: usize) -> [V3; 4] {
        let (p, (s, c)) = (self.at(strand, i), self.sides(strand, i));
        let o = xyz(p);
        [madd(o, s, -p[3]), madd(o, s, p[3]), madd(o, c, -p[3]), madd(o, c, p[3])]
    }

    fn quads(&self, part: usize) -> [[V3; 3]; TRIS] {
        let (s, i) = (part / self.segs as usize, part % self.segs as usize);
        let (a, b) = (self.corners(s, i), self.corners(s, i + 1));
        [[a[0], a[1], b[1]], [a[0], b[1], b[0]], [a[2], a[3], b[3]], [a[2], b[3], b[2]]]
    }

    pub fn bounds(&self) -> Option<(V3, V3)> {
        self.pts.iter().fold(None, |b: Option<(V3, V3)>, p| {
            let (l, h) = ([p[0] - p[3], p[1] - p[3], p[2] - p[3]], [p[0] + p[3], p[1] + p[3], p[2] + p[3]]);
            Some(b.map_or((l, h), |(a, c)| (vmin(a, l), vmax(c, h))))
        })
    }

    fn spot(&self, tri: usize, u: f32, v: f32) -> (usize, f32, f32, V3) {
        let part = tri / TRIS;
        let (s, i) = (part / self.segs as usize, part % self.segs as usize);
        let q = self.quads(part)[tri % TRIS];
        let p = add(add(mul(q[0], 1.0 - u - v), mul(q[1], u)), mul(q[2], v));
        let k = if tri % 2 == 0 { v } else { u + v };
        (s, i as f32 + k.clamp(0.0, 1.0), k.clamp(0.0, 1.0), p)
    }
}

impl Geo for Coat {
    fn tris(&self) -> usize {
        self.parts() * TRIS
    }
    fn tri(&self, k: usize) -> [usize; 3] {
        [k * 3, k * 3 + 1, k * 3 + 2]
    }
    fn pos(&self, i: usize) -> V3 {
        self.quads(i / 3 / TRIS)[i / 3 % TRIS][i % 3]
    }
    fn nrm(&self, i: usize) -> V3 {
        let q = self.quads(i / 3 / TRIS)[i / 3 % TRIS];
        norm_or(cross(sub(q[1], q[0]), sub(q[2], q[0])), Y)
    }
    fn uv(&self, i: usize) -> V2 {
        let n = self.segs as usize;
        let (part, k) = (i / 3 / TRIS, i / 3 % 2);
        let up = if k == 0 { i % 3 == 2 } else { i % 3 > 0 };
        [0.5, (part % n + up as usize) as f32 / n as f32]
    }
    fn col(&self, i: usize) -> [f32; 4] {
        let c = self.tone(i / 3 / TRIS / self.segs as usize, self.uv(i)[1]);
        [c[0], c[1], c[2], 1.0]
    }
    fn mat(&self, _: usize) -> u32 {
        self.mat
    }
    fn obj(&self, _: usize) -> u32 {
        self.obj
    }
    fn tri_pos(&self, k: usize) -> [V3; 3] {
        self.quads(k / TRIS)[k % TRIS]
    }
    fn items(&self) -> usize {
        self.parts()
    }
    fn item_box(&self, k: usize) -> (V3, V3) {
        let (s, i) = (k / self.segs as usize, k % self.segs as usize);
        let (a, b) = (self.corners(s, i), self.corners(s, i + 1));
        a.iter().chain(&b).skip(1).fold((a[0], a[0]), |(l, h), p| (vmin(l, *p), vmax(h, *p)))
    }
    fn strike(&self, k: usize, o: V3, d: V3, tmin: f32, tmax: f32) -> Option<(usize, f32, f32, f32)> {
        let mut best = None;
        let mut far = tmax;
        for (j, q) in self.quads(k).iter().enumerate() {
            if let Some((t, u, v)) = tri_hit(q, o, d)
                && t > tmin
                && t < far
            {
                far = t;
                best = Some((k * TRIS + j, t, u, v));
            }
        }
        best
    }
    fn fiber(&self, tri: usize, u: f32, v: f32) -> Option<Fiber> {
        let (s, at, k, p) = self.spot(tri, u, v);
        let i = (at as usize).min(self.segs as usize - 1);
        let (a, b) = (self.at(s, i), self.at(s, i + 1));
        let t = norm_or(lerp(self.along(s, i), self.along(s, i + 1), k), Y);
        Some(Fiber { t, off: sub(p, lerp(xyz(a), xyz(b), k)), r: a[3] + (b[3] - a[3]) * k, wet: self.tint[s][1][3] as f32 / 255.0, feel: self.feel })
    }
}

impl crate::Scene {
    pub fn dress(&mut self, coats: &[std::sync::Arc<Coat>]) {
        use crate::scene::{Blas, IDENT, Inst};
        for c in coats.iter().filter(|c| c.parts() > 0) {
            self.inst.push(Inst::at(self.blas.len() as u32, IDENT, 0, [1.0; 3], 0));
            self.blas.push(Blas::new(c.clone()));
        }
        let (lo, hi) = (self.lo, self.hi);
        let boxes: Vec<(V3, V3)> = self.inst.iter().map(|i| crate::scene::hull(&self.blas[i.blas as usize], i)).collect();
        self.top = crate::bvh::Bvh::build(&boxes);
        (self.lo, self.hi) = coats.iter().filter_map(|c| c.bounds()).fold((lo, hi), |(l, h), (a, b)| (vmin(l, a), vmax(h, b)));
    }
}

impl Coat {
    pub fn tone(&self, strand: usize, along: f32) -> V3 {
        let [a, b] = self.tint[strand];
        let q = |c: u8| (c as f32 / 255.0) * (c as f32 / 255.0);
        let along = along * (1.7 - 0.7 * along);
        [0, 1, 2].map(|k| q(a[k]) + (q(b[k]) - q(a[k])) * along)
    }
}

pub fn code(c: V3) -> [u8; 3] {
    c.map(|x| (fm::sqrtf(x.clamp(0.0, 1.0)) * 255.0 + 0.5) as u8)
}
