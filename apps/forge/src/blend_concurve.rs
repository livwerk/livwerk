use crate::blend_con::{Con, Data};
use crate::blend_curve::{Curve, Path};
use crate::blend_m4::{interp, mul3x, size};
use std::rc::Rc;
use crate::blend_mesh::{self as bm, ID4, M4};
use crate::blend_solve::Solver;
use crate::blend_space::{self as sp, BoneSpace, OwnerSpace};

pub struct CurveShape {
    pub path: Option<Path>,
    pub bounds: Option<([f32; 3], [f32; 3])>,
    pub pathlen: f32,
    pub cyclic: bool,
    pub clamp: bool,
    pub ctime: f32,
    pub time_action: Option<(u64, i64)>,
    pub curve: Curve,
    pub hooks: Vec<Hook>,
}

pub struct Hook {
    pub ob: u64,
    pub sub: String,
    pub parentinv: M4,
    pub force: f32,
    pub falloff: bool,
    pub index: Vec<u32>,
}

pub struct Cut {
    pub now: Rc<CurveNow>,
    hooked: Option<Path>,
    own: bool,
}

impl Cut {
    pub fn path(&self) -> Option<&Path> {
        if self.own { self.hooked.as_ref() } else { self.now.shape.path.as_ref() }
    }
}

pub struct CurveNow {
    pub shape: Rc<CurveShape>,
    pub world: M4,
    pub ctime: f32,
}

impl Solver<'_> {
    pub(crate) fn curve_of(&mut self, i: usize, ob: u64) -> Option<Rc<Cut>> {
        if let Some(c) = self.cuts.get(&ob) {
            return c.clone();
        }
        let got = self.cut_now(i, ob).map(Rc::new);
        self.cuts.insert(ob, got.clone());
        got
    }

    fn cut_now(&mut self, i: usize, ob: u64) -> Option<Cut> {
        let now = self.out.curve(ob)?;
        let sh = now.shape.clone();
        if sh.hooks.is_empty() {
            return Some(Cut { now, hooked: None, own: false });
        }
        let iw = bm::invert(&now.world)?;
        let mut cu = sh.curve.clone();
        for h in &sh.hooks {
            let dmat = if h.ob == self.a.ob {
                match self.index.get(h.sub.as_str()).copied().filter(|_| !h.sub.is_empty()) {
                    Some(j) => {
                        self.need_done(i, j);
                        Some(bm::mul(&self.world, &self.pose[j]))
                    }
                    None => Some(self.world),
                }
            } else if h.sub.is_empty() {
                self.out.object(h.ob).map(|o| o.world)
            } else {
                self.out.bone(h.ob, &h.sub).map(|b| bm::mul(&b.world, &b.pose)).or_else(|| self.out.object(h.ob).map(|o| o.world))
            };
            let Some(dmat) = dmat else {
                self.stats.missing += 1;
                self.taint[i] = true;
                continue;
            };
            if h.falloff {
                self.taint[i] = true;
            }
            let mat = mul3x(&iw, &dmat, &h.parentinv);
            cu.each_vert(|k, v| {
                if h.force != 0.0 && h.index.contains(&(k as u32)) {
                    let t = bm::apply(&mat, *v);
                    *v = [0, 1, 2].map(|c| v[c] + (t[c] - v[c]) * h.force);
                }
            });
        }
        Some(Cut { now, hooked: cu.path(), own: true })
    }

    pub(crate) fn on_curve(&mut self, i: usize, con: &Con, cob: &mut M4) {
        let a = self.a;
        let x = &a.bones[i];
        let fail = |s: &mut Self, missing: bool| {
            if missing {
                s.stats.missing += 1;
            } else {
                *s.stats.unsupported.entry(con.ty).or_default() += 1;
            }
            s.taint[i] = true;
        };
        let Some(t) = con.tars.first().filter(|t| t.ob != 0) else { return };
        let Some(cut) = self.curve_of(i, t.ob) else { return fail(self, true) };
        let (cu, sh) = (&cut.now, &cut.now.shape);
        let Some(path) = cut.path() else { return };
        let own = OwnerSpace { arm: Some(&x.arm), custom: &ID4 };
        let (old, my) = (*cob, self.bpt_of(i));
        let space = BoneSpace { world: &self.world, bpt: &my, arm: &x.arm };
        let mut m = sp::convert(cob, sp::WORLD, con.own_space, &space, &own);
        match &con.data {
            Data::FollowPath { flag, offset, offset_fac, .. } => {
                if flag & 1 != 0 {
                    return fail(self, false);
                }
                let mut ct = if flag & 2 != 0 {
                    *offset_fac
                } else {
                    let c = (cu.ctime - offset) / sh.pathlen;
                    if !sh.cyclic && sh.clamp { c.clamp(0.0, 1.0) } else { c }
                };
                if !ct.is_finite() {
                    ct = 0.0;
                }
                let (vec, _, pt) = path.at(ct);
                let mut tot = ID4;
                if flag & 4 != 0 {
                    for c in 0..3 {
                        tot[c][c] = pt.radius;
                    }
                }
                tot[3] = [vec[0], vec[1], vec[2], 1.0];
                let before = size(&m);
                m = bm::mul(&bm::mul(&cu.world, &tot), &m);
                if flag & 4 == 0 {
                    let after = size(&m);
                    for c in 0..3 {
                        if after[c] != 0.0 {
                            for r in 0..3 {
                                m[c][r] *= before[c] / after[c];
                            }
                        }
                    }
                }
            }
            Data::ClampTo { axis, cyclic } => {
                let (lo, hi) = sh.bounds.unwrap_or(([f32::MAX; 3], [f32::MIN; 3]));
                let ax = match *axis {
                    0 => {
                        let s = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]];
                        if s[2] > s[0] && s[2] > s[1] { 2 } else if s[1] > s[0] && s[1] > s[2] { 1 } else { 0 }
                    }
                    k => (k - 1).clamp(0, 2) as usize,
                };
                let (p, len) = (m[3][ax], hi[ax] - lo[ax]);
                let zero = len.abs() <= f32::EPSILON * 1.0f32.max(hi[ax].abs()).max(lo[ax].abs());
                let ct = if *cyclic {
                    if zero {
                        0.0
                    } else if p < lo[ax] {
                        (p - (lo[ax] - ((lo[ax] - p) / len).ceil() * len)) / len
                    } else if p > hi[ax] {
                        (p - (hi[ax] + ((p - hi[ax]) / len) as i32 as f32 * len)) / len
                    } else {
                        (p - lo[ax]) / len
                    }
                } else if p <= lo[ax] {
                    0.0
                } else if p >= hi[ax] {
                    1.0
                } else if !zero {
                    (p - lo[ax]) / len
                } else {
                    0.0
                };
                let (vec, _, _) = path.at(ct);
                let w = bm::apply(&cu.world, vec);
                m[3] = [w[0], w[1], w[2], m[3][3]];
            }
            _ => return,
        }
        *cob = sp::convert(&m, con.own_space, sp::WORLD, &space, &own);
        if con.enforce < 1.0 {
            *cob = interp(&old, cob, con.enforce);
        }
    }
}
