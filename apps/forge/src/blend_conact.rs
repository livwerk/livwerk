use crate::blend_bpt::chan_mat;
use crate::blend_con::{Con, Data};
use crate::blend_m4::{interp, mul_channels, size};
use crate::blend_mesh::{self as bm, ID4, M4};
use crate::blend_rot as rot;
use crate::blend_solve::Solver;
use crate::blend_space::{self as sp, BoneSpace, OwnerSpace};

impl Solver<'_> {
    pub(crate) fn action(&mut self, i: usize, con: &Con, cob: &mut M4) {
        let Data::Action { kind, start, end, min, max, flag, mix, eval_time, act, slot } = &con.data else { return };
        let a = self.a;
        let x = &a.bones[i];
        let unsupported = |s: &mut Self| {
            *s.stats.unsupported.entry(con.ty).or_default() += 1;
            s.taint[i] = true;
        };
        if *act == 0 {
            return;
        }
        if flag & 1 != 0 {
            return unsupported(self);
        }
        let custom = if (con.own_space == sp::CUSTOM || con.tar_space == sp::CUSTOM) && con.space.ob != 0 {
            let own = OwnerSpace { arm: None, custom: &ID4 };
            self.target(i, &con.space, sp::WORLD, 0.0, 0, &own).map_or(ID4, |t| t.m)
        } else {
            ID4
        };
        let own = OwnerSpace { arm: Some(&x.arm), custom: &custom };
        let s = if flag & 2 != 0 {
            *eval_time
        } else {
            let Some(t) = con.tars.first().filter(|t| t.ob != 0) else { return };
            let Some(tm) = self.target(i, t, con.tar_space, con.headtail, con.flag, &own) else { return };
            let (vec, axis) = match *kind {
                k if k < 10 => (rot::mat4_to_eul(&tm.m, 1).map(f32::to_degrees), k),
                k if k < 20 => (size(&tm.m), k - 10),
                k => ([tm.m[3][0], tm.m[3][1], tm.m[3][2]], k - 20),
            };
            let range = max - min;
            if range == 0.0 || !(0..3).contains(&axis) { 0.0 } else { (vec[axis as usize] - min) / range }
        };
        let frame = s.clamp(0.0, 1.0) * (end - start) + start;
        let Some(vals) = self.out.action_chan(*act, *slot, &x.name, frame) else { return unsupported(self) };
        let ct = chan_mat(&vals, a.chans[i].as_ref().map_or(0, |c| c.rotmode), x.flag);
        let old = *cob;
        let my = self.bpt_of(i);
        let space = BoneSpace { world: &self.world, bpt: &my, arm: &x.arm };
        let m = sp::convert(cob, sp::WORLD, con.own_space, &space, &own);
        let out = match *mix {
            6 => ct,
            3 => bm::mul(&ct, &m),
            2 => mul_channels(&ct, &m, false),
            1 => mul_channels(&m, &ct, false),
            5 => mul_channels(&ct, &m, true),
            4 => mul_channels(&m, &ct, true),
            _ => bm::mul(&m, &ct),
        };
        *cob = sp::convert(&out, con.own_space, sp::WORLD, &space, &own);
        if con.enforce < 1.0 {
            *cob = interp(&old, cob, con.enforce);
        }
    }
}
