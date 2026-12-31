use crate::blend::{Blend, View};
use engine_api::ApiError;

type V3 = [f32; 3];

#[derive(Clone)]
pub struct Bez {
    pub vec: [V3; 3],
    pub tilt: f32,
    pub weight: f32,
    pub radius: f32,
    pub h1: i64,
    pub h2: i64,
}

#[derive(Clone)]
pub struct Bp {
    pub vec: [f32; 4],
    pub tilt: f32,
    pub weight: f32,
    pub radius: f32,
}

#[derive(Clone)]
pub struct Nurb {
    pub ty: i64,
    pub cyclic: bool,
    pub pntsu: usize,
    pub pntsv: usize,
    pub resolu: usize,
    pub orderu: usize,
    pub tilt_interp: i64,
    pub radius_interp: i64,
    pub bezt: Vec<Bez>,
    pub bp: Vec<Bp>,
    pub knotsu: Vec<f32>,
}

#[derive(Clone)]
pub struct Curve {
    pub flag: i64,
    pub pathlen: f32,
    pub ctime: f32,
    pub do_radius: bool,
    pub nurbs: Vec<Nurb>,
}

#[derive(Clone, Copy, Default)]
pub struct Pt {
    pub vec: V3,
    pub tilt: f32,
    pub radius: f32,
    pub weight: f32,
}

pub struct Path {
    pub pts: Vec<Pt>,
    pub cyclic: bool,
    pub accum: Vec<f32>,
}

const CU_3D: i64 = 1;
const CU_PATH_RADIUS: i64 = 1 << 12;
const HD_VECT: i64 = 2;

fn floats(b: &Blend, addr: u64, n: usize) -> Result<Vec<f32>, ApiError> {
    let Some(blk) = b.block_at(addr).filter(|k| k.len >= n * 4) else { return Ok(Vec::new()) };
    (0..n).map(|i| b.f32_at(blk.start + i * 4)).collect()
}

pub fn read(b: &Blend, cu: &View) -> Result<Curve, ApiError> {
    let f = |names: &[&'static str]| -> Result<f32, ApiError> { cu.pick(names).map_or(Ok(0.0), |n| cu.f32(n)) };
    let flag = cu.int("flag")?;
    let do_radius = flag & (CU_PATH_RADIUS | CU_3D) != 0 || cu.ptr("bevobj")? != 0 || f(&["extrude", "ext1"])? != 0.0 || f(&["bevel_radius", "ext2"])? != 0.0;
    let mut nurbs = Vec::new();
    for nu in cu.list("nurb", "Nurb", 100_000)? {
        let (pntsu, pntsv) = (nu.int("pntsu")?.clamp(0, 1 << 20) as usize, nu.int("pntsv")?.clamp(0, 1 << 20) as usize);
        let (ty, cyclic, orderu) = (nu.int("type")? & 7, nu.int("flagu")? & 1 != 0, nu.int("orderu")?.clamp(0, 64) as usize);
        let tilt = |v: &View| v.pick(&["tilt", "alfa"]).map_or(Ok(0.0), |n| v.f32(n));
        let mut bezt = Vec::new();
        for z in nu.array("bezt", "BezTriple")?.into_iter().take(pntsu) {
            let v = z.f32n("vec", 9)?;
            bezt.push(Bez { vec: [[v[0], v[1], v[2]], [v[3], v[4], v[5]], [v[6], v[7], v[8]]], tilt: tilt(&z)?, weight: z.f32("weight")?, radius: z.f32("radius")?, h1: z.int("h1")?, h2: z.int("h2")? });
        }
        let mut bp = Vec::new();
        for p in nu.array("bp", "BPoint")?.into_iter().take(pntsu * pntsv.max(1)) {
            let v = p.f32n("vec", 4)?;
            bp.push(Bp { vec: [v[0], v[1], v[2], v[3]], tilt: tilt(&p)?, weight: p.f32("weight")?, radius: p.f32("radius")? });
        }
        let knots = orderu + pntsu + if cyclic { orderu.saturating_sub(1) } else { 0 };
        nurbs.push(Nurb { ty, cyclic, pntsu, pntsv, resolu: nu.int("resolu")?.clamp(1, 1024) as usize, orderu, tilt_interp: nu.int("tilt_interp")?, radius_interp: nu.int("radius_interp")?, bezt, bp, knotsu: floats(b, nu.ptr("knotsu")?, knots)? });
    }
    Ok(Curve { flag, pathlen: cu.int("pathlen")? as f32, ctime: cu.f32("ctime")?, do_radius, nurbs })
}

fn key_weights(t: f32, kind: i64) -> [f32; 4] {
    let (t2, t3) = (t * t, t * t * t);
    match kind {
        1 => {
            let fc = 0.71f32;
            [-fc * t3 + 2.0 * fc * t2 - fc * t, (2.0 - fc) * t3 + (fc - 3.0) * t2 + 1.0, (fc - 2.0) * t3 + (3.0 - 2.0 * fc) * t2 + fc * t, fc * t3 - fc * t2]
        }
        2 => [-0.16666666 * t3 + 0.5 * t2 - 0.5 * t + 0.16666666, 0.5 * t3 - t2 + 0.66666666, -0.5 * t3 + 0.5 * t2 + 0.5 * t + 0.16666666, 0.16666666 * t3],
        _ => [0.0, -t + 1.0, t, 0.0],
    }
}

fn forward_diff(q: [f32; 4], it: usize) -> Vec<f32> {
    let mut f = it as f32;
    let rt1 = 3.0 * (q[1] - q[0]) / f;
    f *= f;
    let rt2 = 3.0 * (q[0] - 2.0 * q[1] + q[2]) / f;
    f *= it as f32;
    let rt3 = (q[3] - q[0] + 3.0 * (q[1] - q[2])) / f;
    let (mut a, mut b, mut c, d) = (q[0], rt1 + rt2 + rt3, 2.0 * rt2 + 6.0 * rt3, 6.0 * rt3);
    (0..=it)
        .map(|_| {
            let v = a;
            a += b;
            b += c;
            c += d;
            v
        })
        .collect()
}

impl Curve {
    pub fn each_vert(&mut self, mut f: impl FnMut(usize, &mut V3)) {
        let mut k = 0;
        for nu in &mut self.nurbs {
            if nu.ty == 1 {
                for v in nu.bezt.iter_mut().flat_map(|z| z.vec.iter_mut()) {
                    f(k, v);
                    k += 1;
                }
            } else {
                for p in &mut nu.bp {
                    let mut v = [p.vec[0], p.vec[1], p.vec[2]];
                    f(k, &mut v);
                    (p.vec[0], p.vec[1], p.vec[2]) = (v[0], v[1], v[2]);
                    k += 1;
                }
            }
        }
    }

    pub fn bounds(&self) -> Option<(V3, V3)> {
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        let mut put = |p: V3| {
            for c in 0..3 {
                (lo[c], hi[c]) = (lo[c].min(p[c]), hi[c].max(p[c]));
            }
        };
        for nu in &self.nurbs {
            if nu.ty == 1 {
                for z in &nu.bezt {
                    put(z.vec[1].map(|c| c + z.radius));
                    put(z.vec[1].map(|c| c - z.radius));
                    put(z.vec[0]);
                    put(z.vec[2]);
                }
            } else {
                for p in &nu.bp {
                    let v = [p.vec[0], p.vec[1], p.vec[2]];
                    if nu.pntsv == 1 {
                        put(v.map(|c| c + p.radius));
                        put(v.map(|c| c - p.radius));
                    } else {
                        put(v);
                    }
                }
            }
        }
        (!self.nurbs.is_empty()).then_some((lo, hi))
    }

    pub fn path(&self) -> Option<Path> {
        let nu = self.nurbs.first()?;
        let (do_tilt, do_radius) = (self.flag & CU_3D != 0, self.do_radius);
        let resolu = nu.resolu;
        let segcount = if nu.cyclic { nu.pntsu } else { nu.pntsu.checked_sub(1)? };
        let mut pts: Vec<Pt> = Vec::new();
        match nu.ty {
            0 if nu.bp.len() >= nu.pntsu && nu.pntsu > 0 => {
                pts.extend(nu.bp[..nu.pntsu].iter().map(|p| Pt { vec: [p.vec[0], p.vec[1], p.vec[2]], tilt: p.tilt, radius: p.radius, weight: p.weight }));
            }
            1 if nu.bezt.len() >= nu.pntsu && nu.pntsu > 1 => {
                pts.resize(segcount * resolu + 1, Pt::default());
                let mut nr = 0usize;
                let (mut a, mut prev, mut cur) = if nu.cyclic { (nu.pntsu, nu.pntsu - 1, 0usize) } else { (nu.pntsu - 1, 0, 1) };
                while a > 0 {
                    a -= 1;
                    let (pz, z) = (&nu.bezt[prev], &nu.bezt[cur]);
                    if pz.h2 == HD_VECT && z.h1 == HD_VECT {
                        pts[nr] = Pt { vec: pz.vec[1], tilt: pz.tilt, radius: pz.radius, weight: pz.weight };
                        nr += 1;
                    } else {
                        for j in 0..3 {
                            for (k, v) in forward_diff([pz.vec[1][j], pz.vec[2][j], z.vec[0][j], z.vec[1][j]], resolu).into_iter().enumerate() {
                                pts[nr + k].vec[j] = v;
                            }
                        }
                        if do_tilt || do_radius {
                            let last = nu.pntsu - 1;
                            let pp = if prev == 0 { if nu.cyclic { last } else { prev } } else { prev - 1 };
                            let nx = if cur == last { if nu.cyclic { 0 } else { cur } } else { cur + 1 };
                            let (b0, b3) = (&nu.bezt[pp], &nu.bezt[nx]);
                            let (mut fac, dfac) = (0f32, 1.0 / resolu as f32);
                            for k in 0..resolu {
                                let ease = 3.0 * fac * fac - 2.0 * fac * fac * fac;
                                let mix = |kind: i64, g: &dyn Fn(&Bez) -> f32| {
                                    if kind == 3 {
                                        g(pz) + (g(z) - g(pz)) * ease
                                    } else {
                                        let t = key_weights(fac, kind);
                                        t[0] * g(b0) + t[1] * g(pz) + t[2] * g(z) + t[3] * g(b3)
                                    }
                                };
                                if do_tilt {
                                    pts[nr + k].tilt = mix(nu.tilt_interp, &|x| x.tilt);
                                }
                                if do_radius {
                                    pts[nr + k].radius = mix(nu.radius_interp, &|x| x.radius);
                                }
                                pts[nr + k].weight = pz.weight + (z.weight - pz.weight) * ease;
                                fac += dfac;
                            }
                        }
                        nr += resolu;
                    }
                    prev = cur;
                    cur = (cur + 1) % nu.pntsu;
                }
                if !nu.cyclic {
                    let pz = &nu.bezt[prev];
                    pts[nr] = Pt { vec: pz.vec[1], tilt: pz.tilt, radius: pz.radius, weight: pz.weight };
                    nr += 1;
                }
                pts.truncate(nr);
            }
            4 if nu.pntsv == 1 && nu.orderu <= nu.pntsu && nu.pntsu > 0 && nu.bp.len() >= nu.pntsu && nu.knotsu.len() >= nu.orderu + nu.pntsu + if nu.cyclic { nu.orderu - 1 } else { 0 } && nu.orderu > 0 => {
                let total = resolu * segcount;
                if total == 0 {
                    return None;
                }
                let k = &nu.knotsu;
                let ustart = k[nu.orderu - 1];
                let uend = if nu.cyclic { k[nu.pntsu + nu.orderu - 1] } else { k[nu.pntsu] };
                let ustep = (uend - ustart) / (total - if nu.cyclic { 0 } else { 1 }) as f32;
                let cycl = if nu.cyclic { nu.orderu - 1 } else { 0 };
                let mut basis = vec![0f32; k.len() + 1];
                let mut u = ustart;
                for _ in 0..total {
                    let (istart, iend) = crate::blend_nurbs::basis_nurb(u, nu.orderu, nu.pntsu + cycl, k, &mut basis);
                    let mut p = Pt::default();
                    if istart <= iend && istart != 1000 {
                        let at = |i: usize| &nu.bp[if i >= nu.pntsu { i - nu.pntsu } else { i }];
                        let mut sum: Vec<f32> = (istart..=iend).map(|i| basis[i] * at(i).vec[3]).collect();
                        let sumdiv: f32 = sum.iter().sum();
                        if sumdiv != 0.0 && !(1.0 - 1e-6..=1.0 + 1e-6).contains(&sumdiv) {
                            sum.iter_mut().for_each(|x| *x /= sumdiv);
                        }
                        for (i, w) in (istart..=iend).zip(&sum).filter(|(_, w)| **w != 0.0) {
                            let q = at(i);
                            for c in 0..3 {
                                p.vec[c] += q.vec[c] * w;
                            }
                            if do_tilt {
                                p.tilt += w * q.tilt;
                            }
                            if do_radius {
                                p.radius += w * q.radius;
                            }
                            p.weight += w * q.weight;
                        }
                    }
                    pts.push(p);
                    u += ustep;
                }
            }
            _ => return None,
        }
        let thr = 0.00001 / self.nurbs.last().map_or(resolu, |n| n.resolu) as f32;
        let nr = pts.len();
        let mut dupe = vec![false; nr];
        if nr > 1 {
            let same = |a: &Pt, b: &Pt| (0..3).all(|c| (a.vec[c] - b.vec[c]).abs() <= thr);
            let (mut p0, mut p1) = if nu.cyclic { (nr - 1, 0) } else { (0, 1) };
            for _ in 0..nr - 1 {
                dupe[p0] = same(&pts[p0], &pts[p1]);
                (p0, p1) = (p1, p1 + 1);
            }
        }
        let mut pts: Vec<Pt> = pts.into_iter().zip(dupe).filter(|(_, d)| !d).map(|(p, _)| p).collect();
        if self.flag & CU_3D == 0 && nu.cyclic && pts.len() > 2 {
            let n = pts.len();
            let l = (0..n).fold(0, |m, i| if pts[i].vec[0] < pts[m].vec[0] { i } else { m });
            let (a, b, c) = (pts[(l + n - 1) % n].vec, pts[l].vec, pts[(l + 1) % n].vec);
            if (b[0] - a[0]) * (a[1] - c[1]) + (a[1] - b[1]) * (a[0] - c[0]) <= 0.0 {
                pts.reverse();
            }
        }
        if pts.len() < 2 {
            return None;
        }
        let d = |a: &Pt, b: &Pt| (0..3).map(|c| (a.vec[c] - b.vec[c]) * (a.vec[c] - b.vec[c])).sum::<f32>().sqrt();
        let (mut accum, mut len) = (Vec::with_capacity(pts.len()), 0f32);
        for i in 0..pts.len() - 1 {
            len += d(&pts[i], &pts[i + 1]);
            accum.push(len);
        }
        if nu.cyclic {
            accum.push(len + d(&pts[0], &pts[pts.len() - 1]));
        }
        Some(Path { pts, cyclic: nu.cyclic, accum })
    }
}

impl Path {
    pub fn length(&self) -> f32 {
        self.accum.last().copied().unwrap_or(0.0)
    }

    pub fn at(&self, mut ctime: f32) -> (V3, V3, Pt) {
        let (nr, seg) = (self.pts.len(), self.accum.len());
        if self.cyclic && !(0.0..=1.0).contains(&ctime) {
            ctime -= ctime.floor();
        }
        let goal = ctime * self.accum[seg - 1];
        let first = |goal: f32| goal / self.accum[0];
        let (idx, frac) = if ctime <= 0.0 || ctime >= 1.0 {
            let idx = (ctime.clamp(0.0, 1.0) * (seg - 1) as f32) as usize;
            (idx, if idx == 0 { first(goal) } else { (goal - self.accum[idx - 1]) / (self.accum[idx] - self.accum[idx - 1]) })
        } else if seg == 1 {
            (0, first(goal))
        } else {
            let (mut base, mut step) = (0usize, seg - 1);
            loop {
                let cur = base + step / 2;
                let (l, r) = (self.accum[cur], self.accum[(cur + 1).min(seg - 1)]);
                if l <= goal && r > goal {
                    break (cur + 1, (goal - l) / (r - l));
                }
                if cur == 0 || step == 0 {
                    break (0, first(goal));
                }
                if l < goal {
                    base = cur + 1;
                    step -= 1;
                }
                step /= 2;
            }
        };
        let p = &self.pts;
        let (i0, i1, i2, i3) = if idx == 0 {
            (if self.cyclic { nr - 1 } else { 0 }, 0, 1, if nr > 2 { 2 } else { 1 })
        } else if idx == nr - 2 {
            (idx - 1, idx, idx + 1, if self.cyclic { 0 } else { idx + 1 })
        } else if idx == nr - 1 {
            (idx - 1, idx, 0, 1)
        } else {
            (idx - 1, idx, idx + 1, idx + 2)
        };
        let t2 = frac * frac;
        let tw = [-0.5 * t2 + frac - 0.5, 1.5 * t2 - frac * 2.0, -1.5 * t2 + frac + 0.5, 0.5 * t2];
        let dir = [0, 1, 2].map(|c| -(tw[0] * p[i0].vec[c] + tw[1] * p[i1].vec[c] + tw[2] * p[i2].vec[c] + tw[3] * p[i3].vec[c]));
        let w = key_weights(frac, 0);
        let vec = [0, 1, 2].map(|c| w[0] * p[i0].vec[c] + w[1] * p[i1].vec[c] + w[2] * p[i2].vec[c] + w[3] * p[i3].vec[c]);
        let w = w.map(|x| x.clamp(0.0, 1.0));
        let mix = |g: &dyn Fn(&Pt) -> f32| w[0] * g(&p[i0]) + w[1] * g(&p[i1]) + w[2] * g(&p[i2]) + w[3] * g(&p[i3]);
        (vec, dir, Pt { vec, tilt: mix(&|x| x.tilt), radius: mix(&|x| x.radius), weight: mix(&|x| x.weight) })
    }
}
