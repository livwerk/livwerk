use crate::blend_bpt::chan_mat;
use crate::blend_con::{Con, Data, F_OFF};
use crate::blend_drv::{DTar, DVar, Prop};
use crate::blend_m4::{col, det3, m3};
use crate::blend_mesh::{self as bm, M4};
use crate::blend_rot as rot;
use crate::blend_solve::Solver;
use engine_core_mesh::v::*;
use std::borrow::Cow;

impl<'a> Solver<'a> {
    pub fn prop(&mut self, p: &Prop) -> f32 {
        if let Some(&d) = self.a.drv.by_prop.get(p) {
            if let Some(v) = self.drive(d) {
                return v;
            }
        }
        if let Some(v) = self.anim.get(p) {
            return *v;
        }
        self.stored(p)
    }

    fn stored(&self, p: &Prop) -> f32 {
        let a = self.a;
        let con = |b: usize, k: usize| a.chans[b].as_ref().and_then(|c| c.cons.get(k));
        match p {
            Prop::Loc(b, k) => self.vals[*b].loc[*k as usize],
            Prop::Eul(b, k) => self.vals[*b].eul[*k as usize],
            Prop::Quat(b, k) => self.vals[*b].quat[*k as usize],
            Prop::AxisAngle(b, 0) => self.vals[*b].angle,
            Prop::AxisAngle(b, k) => self.vals[*b].axis[*k as usize - 1],
            Prop::Scale(b, k) => self.vals[*b].size[*k as usize],
            Prop::Custom(b, name) => a.chans[*b].as_ref().and_then(|c| c.props.iter().find(|x| &x.0 == name)).map_or(0.0, |x| x.1),
            Prop::ConInfluence(b, k) => con(*b, *k).map_or(0.0, |c| c.enforce),
            Prop::ConMute(b, k) => con(*b, *k).map_or(0.0, |c| (c.flag & F_OFF != 0) as u8 as f32),
            Prop::ConEnabled(b, k) => con(*b, *k).map_or(0.0, |c| (c.flag & F_OFF == 0) as u8 as f32),
            Prop::ConPole(b, k) => con(*b, *k).map_or(0.0, |c| if let Data::Ik(d) = &c.data { d.pole_angle } else { 0.0 }),
            Prop::ConHeadTail(b, k) => con(*b, *k).map_or(0.0, |c| c.headtail),
            Prop::ConWeight(b, k, t) => con(*b, *k).and_then(|c| c.tars.get(*t)).map_or(0.0, |t| t.weight),
            Prop::IkLock(b, k) => a.chans[*b].as_ref().map_or(0.0, |c| (c.ik_flag & (1 << k) != 0) as u8 as f32),
            Prop::IkStiff(b, k) => a.chans[*b].as_ref().map_or(0.0, |c| c.ik_stiff[*k as usize]),
            Prop::IkStretch(b) => a.chans[*b].as_ref().map_or(0.0, |c| c.ik_stretch),
            Prop::Bend(b, k) => a.chans[*b].as_ref().map_or(crate::blend_bbone::SHAPE0, |c| c.bend)[*k as usize],
            Prop::Other => 0.0,
        }
    }

    pub fn drive(&mut self, d: usize) -> Option<f32> {
        match self.dstate[d] {
            2 => return self.dval[d],
            1 => {
                self.stats.cycles += 1;
                return None;
            }
            _ => {}
        }
        self.dstate[d] = 1;
        let v = self.drive_now(d);
        if v.is_none() {
            self.stats.drivers_failed += 1;
        }
        (self.dstate[d], self.dval[d]) = (2, v);
        v
    }

    fn drive_now(&mut self, d: usize) -> Option<f32> {
        let a = self.a;
        self.drive_with(&a.drv.list[d])
    }

    pub fn drive_with(&mut self, drv: &crate::blend_drv::Driver) -> Option<f32> {
        let mut vals: Vec<f64> = vec![self.frame as f64];
        for v in &drv.vars {
            vals.push(self.var(v)? as f64);
        }
        let n = vals.len() - 1;
        let raw: f32 = match drv.ty {
            1 => crate::blend_expr::eval(drv.expr.as_ref()?, &vals)? as f32,
            0 | 2 if n == 1 => vals[1] as f32,
            0 | 2 => {
                let s: f32 = vals[1..].iter().map(|x| *x as f32).sum();
                if drv.ty == 0 { if n > 0 { s / n as f32 } else { 0.0 } } else { s }
            }
            3 | 4 => vals[1..].iter().map(|x| *x as f32).reduce(|acc, x| if drv.ty == 4 { acc.max(x) } else { acc.min(x) }).unwrap_or(0.0),
            _ => return None,
        };
        let c = &drv.curve;
        let linear = c.fmods.iter().all(|m| m.flag & (1 << 4) == 0 || (m.range[0] <= raw && m.range[1] >= raw));
        Some(c.eval_ex(raw, if c.keys.is_empty() && c.samples.is_empty() && linear { raw } else { 0.0 }))
    }

    fn var(&mut self, v: &DVar) -> Option<f32> {
        let me = self.a.ob;
        match v.ty {
            0 => {
                let t = v.tars.first()?;
                let p = t.prop.clone().filter(|p| t.ob == me && *p != Prop::Other)?;
                Some(self.prop(&p))
            }
            3 => self.trans_chan(v.tars.first()?),
            2 => {
                let (p, q) = (self.tar_loc(v.tars.first()?)?, self.tar_loc(v.tars.get(1)?)?);
                Some(dist(p, q))
            }
            1 => {
                let (i, j) = (self.tar_bone(v.tars.first()?)?, self.tar_bone(v.tars.get(1)?)?);
                self.settle(i)?;
                self.settle(j)?;
                let (q1, q2) = (rot::mat4_to_quat(&self.pose[i]), rot::mat4_to_quat(&self.pose[j]));
                let q = rot::mul_quat([q1[0], -q1[1], -q1[2], -q1[3]], q2);
                let ang = (2.0 * if q[0] <= -1.0 { std::f32::consts::PI } else if q[0] >= 1.0 { 0.0 } else { q[0].acos() }).abs();
                Some(if ang > std::f32::consts::PI { 2.0 * std::f32::consts::PI - ang } else { ang })
            }
            _ => None,
        }
    }

    fn tar_bone(&self, t: &DTar) -> Option<usize> {
        if t.ob != self.a.ob {
            return None;
        }
        t.bone
    }

    fn settle(&mut self, j: usize) -> Option<()> {
        if self.is_busy(j) {
            self.stats.cycles += 1;
            return None;
        }
        self.settle_bone(j);
        Some(())
    }

    fn cur(&mut self, j: usize) -> crate::blend_bpt::Vals {
        self.chan_of(j);
        self.vals[j]
    }

    fn tar_loc(&mut self, t: &DTar) -> Option<V3> {
        let j = self.tar_bone(t)?;
        if t.flag & 4 != 0 {
            if t.flag & 8 != 0 {
                self.settle(j)?;
                let m = self.bpt_of(j).invert().apply(&self.pose[j]);
                return Some([m[3][0], m[3][1], m[3][2]]);
            }
            return Some(self.cur(j).loc);
        }
        self.settle(j)?;
        let p = self.pose[j][3];
        Some(bm::apply(&self.world, [p[0], p[1], p[2]]))
    }

    fn trans_chan(&mut self, t: &DTar) -> Option<f32> {
        let j = self.tar_bone(t)?;
        let rotmode = self.a.chans[j].as_ref().map_or(0, |c| c.rotmode);
        let (use_eul, order) = (rotmode > 0, if rotmode > 0 { rotmode } else { 1 });
        let m: M4 = if t.flag & 4 != 0 {
            if t.flag & 8 != 0 {
                self.settle(j)?;
                self.bpt_of(j).invert().apply(&self.pose[j])
            } else {
                self.chan_of(j)
            }
        } else {
            self.settle(j)?;
            bm::mul(&self.world, &self.pose[j])
        };
        Some(match t.chan {
            0..=2 => m[3][t.chan as usize],
            6..=8 => len(col(&m, t.chan as usize - 6)),
            9 => det3(&m3(&m)).cbrt(),
            3..=5 | 10 => {
                let channel = if t.chan == 10 { 0 } else { 1 + t.chan as usize - 3 };
                let mut q = rot::rot_channels(&m, order, t.rot_mode, false);
                if use_eul && t.rot_mode == 0 {
                    let mut e = [q[1], q[2], q[3]];
                    rot::compatible_eul(&mut e, self.cur(j).eul);
                    (q[1], q[2], q[3]) = (e[0], e[1], e[2]);
                }
                q[channel]
            }
            _ => return None,
        })
    }

    pub fn chan_of(&mut self, i: usize) -> M4 {
        if !self.chan_ok[i] {
            self.chan_ok[i] = true;
            let a = self.a;
            for &d in &a.drv.chan[i] {
                let Some(x) = self.drive(d) else { continue };
                let v = &mut self.vals[i];
                match &a.drv.list[d].prop {
                    Prop::Loc(_, k) => v.loc[*k as usize] = x,
                    Prop::Eul(_, k) => v.eul[*k as usize] = x,
                    Prop::Quat(_, k) => v.quat[*k as usize] = x,
                    Prop::AxisAngle(_, 0) => v.angle = x,
                    Prop::AxisAngle(_, k) => v.axis[*k as usize - 1] = x,
                    Prop::Scale(_, k) => v.size[*k as usize] = x,
                    _ => {}
                }
            }
            self.chan[i] = chan_mat(&self.vals[i], a.chans[i].as_ref().map_or(0, |c| c.rotmode), a.bones[i].flag);
        }
        self.chan[i]
    }

    pub fn con_now(&mut self, i: usize, k: usize) -> Cow<'a, Con> {
        let a = self.a;
        let base = &a.chans[i].as_ref().unwrap().cons[k];
        if !self.dyn_con[i] {
            return Cow::Borrowed(base);
        }
        let mut c: Option<Con> = None;
        let live = |s: &Self, p: &Prop| a.drv.by_prop.contains_key(p) || s.anim.contains_key(p);
        for kind in 0..5 {
            let p = match kind {
                0 => Prop::ConInfluence(i, k),
                1 => Prop::ConMute(i, k),
                2 => Prop::ConEnabled(i, k),
                3 => Prop::ConPole(i, k),
                _ => Prop::ConHeadTail(i, k),
            };
            if !live(self, &p) {
                continue;
            }
            let v = self.prop(&p);
            let c = c.get_or_insert_with(|| base.clone());
            match kind {
                0 => c.enforce = v.clamp(0.0, 1.0),
                1 => c.flag = if v as i32 != 0 { c.flag | F_OFF } else { c.flag & !F_OFF },
                2 => c.flag = if v as i32 != 0 { c.flag & !F_OFF } else { c.flag | F_OFF },
                3 => {
                    if let Data::Ik(d) = &mut c.data {
                        d.pole_angle = v.clamp(-std::f32::consts::PI, std::f32::consts::PI);
                    }
                }
                _ => c.headtail = v.clamp(0.0, 1.0),
            }
        }
        for t in 0..base.tars.len() {
            let p = Prop::ConWeight(i, k, t);
            if live(self, &p) {
                let v = self.prop(&p);
                c.get_or_insert_with(|| base.clone()).tars[t].weight = v.clamp(0.0, 1.0);
            }
        }
        c.map_or(Cow::Borrowed(base), Cow::Owned)
    }

    pub fn ik_now(&mut self, b: usize) -> (i64, [f32; 3], f32) {
        let Some(c) = self.a.chans[b].as_ref() else { return (0, [0.0; 3], 0.0) };
        let (mut flag, mut stiff, mut stretch) = (c.ik_flag, c.ik_stiff, c.ik_stretch);
        if self.dyn_ik[b] {
            for ax in 0..3u8 {
                let lock = self.prop(&Prop::IkLock(b, ax)) as i32 != 0;
                flag = if lock { flag | (1 << ax) } else { flag & !(1 << ax) };
                stiff[ax as usize] = self.prop(&Prop::IkStiff(b, ax)).clamp(0.0, 0.99);
            }
            stretch = self.prop(&Prop::IkStretch(b)).clamp(0.0, 1.0);
        }
        (flag, stiff, stretch)
    }
}
