use crate::bvh::{Bvh, recip};
use crate::coat::Fiber;
use crate::mat::{Alpha, Mat};
use crate::tex::{Texels, sample};
use crate::tri::tri_hit;
use engine_core_mesh::v::*;
use std::sync::Arc;

pub trait Geo: Send + Sync {
    fn tris(&self) -> usize;
    fn tri(&self, k: usize) -> [usize; 3];
    fn pos(&self, i: usize) -> V3;
    fn nrm(&self, i: usize) -> V3;
    fn uv(&self, i: usize) -> V2;
    fn col(&self, i: usize) -> [f32; 4];
    fn mat(&self, k: usize) -> u32;
    fn obj(&self, _k: usize) -> u32 {
        0
    }
    fn tri_pos(&self, k: usize) -> [V3; 3] {
        let t = self.tri(k);
        [self.pos(t[0]), self.pos(t[1]), self.pos(t[2])]
    }
    fn items(&self) -> usize {
        self.tris()
    }
    fn item_box(&self, k: usize) -> (V3, V3) {
        let p = self.tri_pos(k);
        (vmin(vmin(p[0], p[1]), p[2]), vmax(vmax(p[0], p[1]), p[2]))
    }
    fn strike(&self, k: usize, o: V3, d: V3, tmin: f32, tmax: f32) -> Option<(usize, f32, f32, f32)> {
        tri_hit(&self.tri_pos(k), o, d).filter(|h| h.0 > tmin && h.0 < tmax).map(|(t, u, v)| (k, t, u, v))
    }
    fn fiber(&self, _k: usize, _u: f32, _v: f32) -> Option<Fiber> {
        None
    }
}

pub struct Blas {
    pub geo: Arc<dyn Geo>,
    pub bvh: Arc<Bvh>,
}

impl Blas {
    pub fn new(geo: Arc<dyn Geo>) -> Blas {
        let boxes: Vec<(V3, V3)> = (0..geo.items()).map(|k| geo.item_box(k)).collect();
        Blas { bvh: Arc::new(Bvh::build(&boxes)), geo }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Inst {
    pub blas: u32,
    pub xf: [[f32; 4]; 3],
    pub inv: [[f32; 4]; 3],
    pub ident: bool,
    pub mat: u32,
    pub tint: V3,
    pub obj: u32,
}

pub const IDENT: [[f32; 4]; 3] = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]];

impl Inst {
    pub fn at(blas: u32, xf: [[f32; 4]; 3], mat: u32, tint: V3, obj: u32) -> Inst {
        let ident = xf == IDENT;
        Inst { blas, xf, inv: if ident { IDENT } else { inverse(&xf) }, ident, mat, tint, obj }
    }
}

pub(crate) fn hull(b: &Blas, i: &Inst) -> (V3, V3) {
    let (lo, hi) = b.bvh.bounds();
    (0..8).fold(([f32::MAX; 3], [f32::MIN; 3]), |(a, b), c| {
        let q = [if c & 1 == 0 { lo[0] } else { hi[0] }, if c & 2 == 0 { lo[1] } else { hi[1] }, if c & 4 == 0 { lo[2] } else { hi[2] }];
        let p = xf_point(&i.xf, q);
        (vmin(a, p), vmax(b, p))
    })
}

pub fn inverse(m: &[[f32; 4]; 3]) -> [[f32; 4]; 3] {
    let a = [[m[0][0], m[0][1], m[0][2]], [m[1][0], m[1][1], m[1][2]], [m[2][0], m[2][1], m[2][2]]];
    let c = |r: usize, k: usize| a[(r + 1) % 3][(k + 1) % 3] * a[(r + 2) % 3][(k + 2) % 3] - a[(r + 1) % 3][(k + 2) % 3] * a[(r + 2) % 3][(k + 1) % 3];
    let det = a[0][0] * c(0, 0) + a[0][1] * c(0, 1) + a[0][2] * c(0, 2);
    let k = if det.abs() > 1e-30 { 1.0 / det } else { 0.0 };
    let i: [[f32; 3]; 3] = core::array::from_fn(|r| core::array::from_fn(|q| c(q, r) * k));
    let t = [m[0][3], m[1][3], m[2][3]];
    core::array::from_fn(|r| [i[r][0], i[r][1], i[r][2], -(i[r][0] * t[0] + i[r][1] * t[1] + i[r][2] * t[2])])
}

pub fn xf_point(m: &[[f32; 4]; 3], p: V3) -> V3 {
    [m[0][0] * p[0] + m[0][1] * p[1] + m[0][2] * p[2] + m[0][3], m[1][0] * p[0] + m[1][1] * p[1] + m[1][2] * p[2] + m[1][3], m[2][0] * p[0] + m[2][1] * p[1] + m[2][2] * p[2] + m[2][3]]
}

pub fn xf_dir(m: &[[f32; 4]; 3], d: V3) -> V3 {
    [m[0][0] * d[0] + m[0][1] * d[1] + m[0][2] * d[2], m[1][0] * d[0] + m[1][1] * d[1] + m[1][2] * d[2], m[2][0] * d[0] + m[2][1] * d[1] + m[2][2] * d[2]]
}

pub fn xf_normal(inv: &[[f32; 4]; 3], n: V3) -> V3 {
    [inv[0][0] * n[0] + inv[1][0] * n[1] + inv[2][0] * n[2], inv[0][1] * n[0] + inv[1][1] * n[1] + inv[2][1] * n[2], inv[0][2] * n[0] + inv[1][2] * n[1] + inv[2][2] * n[2]]
}

#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub t: f32,
    pub inst: u32,
    pub tri: u32,
    pub u: f32,
    pub v: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Seen,
    Shadow,
    Solid,
}

pub const THIN: f32 = 0.3;

pub struct Scene {
    pub blas: Vec<Blas>,
    pub inst: Vec<Inst>,
    pub top: Bvh,
    pub mats: Vec<Mat>,
    pub texs: Vec<Arc<dyn Texels>>,
    pub names: Vec<String>,
    pub lo: V3,
    pub hi: V3,
    pub bump: bool,
}

impl Scene {
    pub fn new(blas: Vec<Blas>, inst: Vec<Inst>, mats: Vec<Mat>, texs: Vec<Arc<dyn Texels>>, names: Vec<String>) -> Scene {
        let boxes: Vec<(V3, V3)> = inst.iter().map(|i| hull(&blas[i.blas as usize], i)).collect();
        let top = Bvh::build(&boxes);
        let (lo, hi) = if inst.is_empty() { ([-0.5; 3], [0.5; 3]) } else { top.bounds() };
        Scene { blas, inst, top, mats, texs, names, lo, hi, bump: true }
    }

    pub fn set_thin(&mut self, thin: f32) {
        for m in &mut self.mats {
            if m.two_sided && (m.sss > 0.0 || matches!(m.alpha, Alpha::Mask(_))) {
                if m.sss > 0.0 {
                    let [r, g, b] = m.sss_color;
                    (m.thin, m.sss, m.tone) = (m.sss, 0.0, m.sss_color.map(|c| c / (0.2126 * r + 0.7152 * g + 0.0722 * b).max(0.05)));
                } else if m.tone == [1.0; 3] {
                    m.thin = thin;
                }
            }
        }
    }

    pub fn tri_count(&self) -> usize {
        self.inst.iter().map(|i| self.blas[i.blas as usize].geo.tris()).sum()
    }

    pub fn mat_of(&self, inst: &Inst, k: usize) -> &Mat {
        &self.mats[(inst.mat + self.blas[inst.blas as usize].geo.mat(k)) as usize]
    }

    fn accept(&self, inst: &Inst, k: usize, u: f32, v: f32, kind: Kind, seed: u32) -> bool {
        let m = self.mat_of(inst, k);
        let glows = m.emit > 0.0 || m.emit_rgb.iter().any(|x| *x > 0.0);
        if m.hidden || (kind != Kind::Seen && !m.casts) || (kind == Kind::Seen && !m.casts && !glows) {
            return false;
        }
        match m.alpha {
            Alpha::Mask(cut) => kind != Kind::Solid && self.alpha_at(inst, k, u, v, m) >= cut,
            Alpha::Blend if kind == Kind::Shadow => {
                let a = self.alpha_at(inst, k, u, v, m) * m.shadow_sheer;
                a >= 1.0 || (a > 0.0 && hash01(seed ^ (k as u32).wrapping_mul(0x9e37_79b9)) < a)
            }
            _ => true,
        }
    }

    pub fn alpha_at(&self, inst: &Inst, k: usize, u: f32, v: f32, m: &Mat) -> f32 {
        let Some(t) = m.base_tex else { return m.base[3] };
        let g = &self.blas[inst.blas as usize].geo;
        let i = g.tri(k);
        let (a, b, c) = (g.uv(i[0]), g.uv(i[1]), g.uv(i[2]));
        let w = 1.0 - u - v;
        let uv = [a[0] * w + b[0] * u + c[0] * v, a[1] * w + b[1] * u + c[1] * v];
        sample(self.texs[t as usize].as_ref(), uv)[3] * m.base[3]
    }

    pub fn cast(&self, o: V3, d: V3, tmin: f32, tmax: f32, kind: Kind) -> Option<Hit> {
        let shadow = kind == Kind::Shadow;
        let seed = if shadow { ray_seed(o, d) } else { 0 };
        let mut best: Option<Hit> = None;
        self.top.walk_from(o, recip(d), tmin, tmax, |ii, tmax| {
            let inst = &self.inst[ii as usize];
            let b = &self.blas[inst.blas as usize];
            let (ol, dl) = if inst.ident { (o, d) } else { (xf_point(&inst.inv, o), xf_dir(&inst.inv, d)) };
            let mut got = None;
            let t = b.bvh.walk_from(ol, recip(dl), tmin, tmax, |k, tmax| {
                let (k, t, u, v) = b.geo.strike(k as usize, ol, dl, tmin, tmax)?;
                if !self.accept(inst, k, u, v, kind, seed) {
                    return None;
                }
                got = Some(Hit { t, inst: ii, tri: k as u32, u, v });
                Some(if shadow { f32::NEG_INFINITY } else { t })
            });
            got.map(|h| {
                best = Some(h);
                if shadow { f32::NEG_INFINITY } else { t }
            })
        });
        best
    }

    pub fn sheds(&self, o: V3, d: V3, tmin: f32, tmax: f32) -> (V3, bool) {
        let seed = ray_seed(o, d);
        let (mut k, mut tau, mut through, mut shut) = ([1f32; 3], [0f32; 3], false, false);
        self.top.walk_from(o, recip(d), tmin, tmax, |ii, tmax| {
            let inst = &self.inst[ii as usize];
            let b = &self.blas[inst.blas as usize];
            let (ol, dl) = if inst.ident { (o, d) } else { (xf_point(&inst.inv, o), xf_dir(&inst.inv, d)) };
            b.bvh.walk_from(ol, recip(dl), tmin, tmax, |i, tmax| {
                let (i, t, u, v) = b.geo.strike(i as usize, ol, dl, tmin, tmax)?;
                if !self.accept(inst, i, u, v, Kind::Shadow, seed) {
                    return None;
                }
                let m = self.mat_of(inst, i);
                if m.transmit <= 0.0 {
                    shut = true;
                    return Some(f32::NEG_INFINITY);
                }
                let p = b.geo.tri_pos(i);
                let p = if inst.ident { p } else { p.map(|p| xf_point(&inst.xf, p)) };
                let n = norm_or(cross(sub(p[1], p[0]), sub(p[2], p[0])), Y);
                let f0 = ((1.0 - m.ior) / (1.0 + m.ior)) * ((1.0 - m.ior) / (1.0 + m.ior));
                let keep = m.transmit * (1.0 - m.metal) * (1.0 - crate::dirs::schlick(f0, dot(n, d).abs()));
                (k, through) = ([0, 1, 2].map(|c| k[c] * m.base[c] * m.tint[c] * keep), true);
                tau = madd(tau, m.absorb, if dot(n, d) < 0.0 { -t } else { t });
                None
            });
            shut.then_some(f32::NEG_INFINITY)
        });
        if shut { ([0.0; 3], through) } else { ([0, 1, 2].map(|c| k[c] * engine_core_base::fm::expf(-tau[c].max(0.0))), through) }
    }

    pub fn blocked(&self, o: V3, d: V3, tmin: f32, tmax: f32) -> bool {
        self.cast(o, d, tmin, tmax, Kind::Shadow).is_some()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Surf {
    pub p: V3,
    pub ng: V3,
    pub n: V3,
    pub uv: V2,
    pub col: [f32; 4],
    pub mat: usize,
    pub obj: u32,
    pub tint: V3,
    pub tp: [V3; 3],
    pub tuv: [V2; 3],
    pub fiber: Option<Fiber>,
}

impl Scene {
    pub fn surf(&self, h: &Hit) -> Surf {
        let inst = &self.inst[h.inst as usize];
        let g = &self.blas[inst.blas as usize].geo;
        let k = h.tri as usize;
        let i = g.tri(k);
        let w = [1.0 - h.u - h.v, h.u, h.v];
        let lp = g.tri_pos(k);
        let tp = if inst.ident { lp } else { lp.map(|p| xf_point(&inst.xf, p)) };
        let ng = norm_or(cross(sub(tp[1], tp[0]), sub(tp[2], tp[0])), Y);
        let ln = add(add(mul(g.nrm(i[0]), w[0]), mul(g.nrm(i[1]), w[1])), mul(g.nrm(i[2]), w[2]));
        let n = norm_or(if inst.ident { ln } else { xf_normal(&inst.inv, ln) }, ng);
        let tuv = [g.uv(i[0]), g.uv(i[1]), g.uv(i[2])];
        let uv = [0, 1].map(|c| tuv[0][c] * w[0] + tuv[1][c] * w[1] + tuv[2][c] * w[2]);
        let (ca, cb, cc) = (g.col(i[0]), g.col(i[1]), g.col(i[2]));
        let fiber = g.fiber(k, h.u, h.v);
        let mut col: [f32; 4] = core::array::from_fn(|c| ca[c] * w[0] + cb[c] * w[1] + cc[c] * w[2]);
        if let Some(f) = fiber.filter(|f| f.wet > 0.0) {
            let c = crate::fur::damp([col[0], col[1], col[2]], f.wet);
            col = [c[0], c[1], c[2], col[3]];
        }
        let p = add(add(mul(tp[0], w[0]), mul(tp[1], w[1])), mul(tp[2], w[2]));
        let mat = (inst.mat + g.mat(k)) as usize;
        Surf { p, ng, n, uv, col, mat, obj: inst.obj + g.obj(k), tint: inst.tint, tp, tuv, fiber }
    }
}

pub fn ray_seed(o: V3, d: V3) -> u32 {
    o.iter().chain(d.iter()).fold(0x811c_9dc5u32, |h, x| (h ^ x.to_bits()).wrapping_mul(0x0100_0193))
}

pub fn hash01(mut x: u32) -> f32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    (x >> 8) as f32 / 16_777_216.0
}
