use crate::blend_bbone as bb;
use crate::blend_con::{Con, Data, F_BBONE_FULL, F_BBONE_SHAPE, Tar};
use crate::blend_drv::Prop;
use crate::blend_coneval::TarMat;
use crate::blend_m4::{inv, mul3x};
use crate::blend_mesh::{self as bm, ID4, M4};
use crate::blend_solve::Solver;
use crate::blend_space::{self as sp, BoneNow, BoneSpace, ObjSpace, OwnerSpace};

impl Solver<'_> {
    pub(crate) fn target(&mut self, i: usize, t: &Tar, to: i64, headtail: f32, flag: i64, own: &OwnerSpace) -> Option<TarMat> {
        if t.ob == self.a.ob {
            if t.sub.is_empty() {
                let space = ObjSpace { parent: None, own: self.world };
                return Some(TarMat { m: sp::convert_obj(&self.world, to, &space, own.custom), order: 1 });
            }
            let Some(&j) = self.index.get(t.sub.as_str()) else {
                return Some(TarMat { m: self.world, order: 1 });
            };
            let a = self.a;
            let (y, order) = (&a.bones[j], a.chans[j].as_ref().map_or(1, |c| c.rotmode));
            if bendy(y.segments, flag, headtail) {
                let m = self.bbone_target(i, j, headtail, flag & F_BBONE_FULL != 0);
                let bp = self.bpt_of(j);
                let space = BoneSpace { world: &self.world, bpt: &bp, arm: &y.arm };
                return Some(TarMat { m: sp::convert(&bm::mul(&self.world, &m), sp::WORLD, to, &space, own), order });
            }
            if j != i {
                self.need(i, j);
            }
            let bp = self.bpt_of(j);
            let now = BoneNow { sp: BoneSpace { world: &self.world, bpt: &bp, arm: &y.arm }, pose: &self.pose[j], length: y.length };
            return Some(TarMat { m: sp::bone_target(&now, headtail, to, own), order });
        }
        let (mut doubt, mut bent) = (false, false);
        let got = if t.sub.is_empty() {
            self.out.object(t.ob).map(|o| {
                doubt = o.doubt;
                TarMat { m: sp::convert_obj(&o.world, to, &o.space, own.custom), order: o.rotmode }
            })
        } else {
            self.out.bone(t.ob, &t.sub).map(|b| {
                bent = bendy(b.segments, flag, headtail);
                doubt = b.doubt;
                let now = BoneNow { sp: BoneSpace { world: &b.world, bpt: &b.bpt, arm: &b.arm }, pose: &b.pose, length: b.length };
                TarMat { m: sp::bone_target(&now, headtail, to, own), order: b.rotmode }
            })
        };
        if doubt {
            self.stats.outside_doubt += 1;
            self.taint[i] = true;
        }
        if bent {
            self.stats.bbone_targets += 1;
            self.taint[i] = true;
        }
        if got.is_none() {
            self.stats.missing += 1;
            self.taint[i] = true;
        }
        got
    }

    pub(crate) fn armature_sum(&mut self, i: usize, con: &Con) -> Option<TarMat> {
        let (mut sum, mut total) = ([[0f32; 4]; 4], 0f32);
        for t in con.tars.iter().filter(|t| t.weight > 0.0) {
            let m = if t.ob == self.a.ob {
                let j = *self.index.get(t.sub.as_str())?;
                if j != i {
                    self.need(i, j);
                }
                mul3x(&self.world, &bm::mul(&self.pose[j], &inv(&self.a.bones[j].arm)), &inv(&self.world))
            } else {
                let b = self.out.bone(t.ob, &t.sub)?;
                mul3x(&b.world, &bm::mul(&b.pose, &inv(&b.arm)), &inv(&b.world))
            };
            for c in 0..4 {
                for r in 0..4 {
                    sum[c][r] += m[c][r] * t.weight;
                }
            }
            total += t.weight;
        }
        (total > 0.0).then(|| TarMat { m: sum.map(|c| c.map(|x| x * (1.0 / total))), order: 1 })
    }

    pub fn ik_target(&mut self, bone: usize, con: &Con, which: usize) -> Option<M4> {
        let Data::Ik(d) = &con.data else { return None };
        let t = if which == 0 { &con.tars[0] } else { &d.pole };
        if t.ob == 0 {
            if which == 0 && d.flag & (1 << 2) != 0 {
                let mut m = self.world;
                let p = bm::apply(&self.world, d.grab);
                m[3] = [p[0], p[1], p[2], 1.0];
                return Some(m);
            }
            return None;
        }
        let a = self.a;
        if t.ob == a.ob {
            if let Some(&j) = self.index.get(t.sub.as_str()) {
                if !self.plan.member[j].iter().any(|u| self.tree_busy[*u]) {
                    self.done(j);
                }
            }
        }
        let own = OwnerSpace { arm: Some(&a.bones[bone].arm), custom: &ID4 };
        let (space, ht) = if which == 0 { (con.tar_space, con.headtail) } else { (sp::WORLD, 0.0) };
        self.target(bone, t, space, ht, con.flag, &own).map(|t| t.m)
    }

    pub(crate) fn need_done(&mut self, i: usize, j: usize) {
        if !self.deps[i].contains(&j) {
            self.deps[i].push(j);
        }
        if self.is_busy(j) {
            self.stats.cycles += 1;
            self.taint[i] = true;
            return;
        }
        self.done(j);
    }

    fn bend_now(&mut self, j: usize) -> (bb::Shape, bool) {
        let a = self.a;
        let mut s = a.chans[j].as_ref().map_or(bb::SHAPE0, |c| c.bend);
        let mut doubt = a.drv.python_bend.get(j).copied().unwrap_or(false);
        for k in 0..14u8 {
            let p = Prop::Bend(j, k);
            let driven = match a.drv.by_prop.get(&p) {
                Some(&d) => {
                    let v = self.drive(d);
                    doubt |= v.is_none();
                    if a.drv.list[d].lag { Some(self.lag.get(&d).copied().unwrap_or(s[k as usize])) } else { v }
                }
                None => None,
            };
            if let Some(v) = driven.or_else(|| self.anim.get(&p).copied()) {
                s[k as usize] = v;
            }
        }
        (s, doubt)
    }

    fn handle(&mut self, h: usize, flag: i64, roll: bool) -> (bb::Handle, bool) {
        let a = self.a;
        let y = &a.bones[h];
        let local_scale = if flag & 15 != 0 { crate::blend_m4::size(&self.bpt_of(h).invert().apply(&self.pose[h])) } else { [1.0; 3] };
        let (roll2, doubt) = if roll {
            let (s, d) = self.bend_now(h);
            (y.bend.rest[3] + s[3], d)
        } else {
            (0.0, false)
        };
        (bb::Handle { pose: self.pose[h], head: y.head, length: y.length, segments: y.segments, local_scale, roll2 }, doubt)
    }

    fn bbone_target(&mut self, i: usize, j: usize, headtail: f32, full: bool) -> M4 {
        let a = self.a;
        let (prev, next) = bb::handles(&a.bones, j);
        for h in [Some(j), prev, next].into_iter().flatten() {
            self.need_done(i, h);
        }
        self.bbone_fill(j);
        let (mats, doubt) = &self.bb[&j];
        if *doubt {
            self.stats.bbone_targets += 1;
            self.taint[i] = true;
        }
        bb::target(&self.pose[j], mats, headtail, full)
    }

    fn bbone_fill(&mut self, j: usize) {
        if self.bb.contains_key(&j) {
            return;
        }
        let a = self.a;
        let (x, (prev, next)) = (&a.bones[j], bb::handles(&a.bones, j));
        let (now, mut doubt) = self.bend_now(j);
        let hp = prev.map(|h| self.handle(h, x.bend.prev_flag, x.bend.flag & 1 != 0));
        let hn = next.map(|h| self.handle(h, x.bend.next_flag, false));
        doubt |= hp.as_ref().is_some_and(|h| h.1) || hn.as_ref().is_some_and(|h| h.1);
        let mats = bb::pose_mats(x, &self.pose[j], &now, hp.as_ref().map(|h| &h.0), hn.as_ref().map(|h| &h.0));
        self.bb.insert(j, (mats, doubt));
    }

    pub fn bbone_now(&mut self, j: usize) -> Vec<M4> {
        self.bbone_fill(j);
        self.bb[&j].0.iter().map(|m| bm::mul(&self.pose[j], m)).collect()
    }
}

fn bendy(segments: i64, flag: i64, headtail: f32) -> bool {
    segments > 1 && flag & F_BBONE_SHAPE != 0 && (headtail >= 0.000001 || flag & F_BBONE_FULL != 0)
}
