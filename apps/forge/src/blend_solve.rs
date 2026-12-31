use crate::blend_bpt::{Bpt, Vals, bpt};
use crate::blend_drv::Prop;
use crate::blend_con::{Con, Data};
use crate::blend_coneval::{Outcome, TarMat, eval};
use crate::blend_iktree::Plan;
use crate::blend_m4::inv;
use crate::blend_mesh::{self as bm, ID4, M4};
use crate::blend_rig::Arm;
use crate::blend_space::{self as sp, BoneSpace, ObjSpace, OwnerSpace};
use std::collections::{BTreeMap, HashMap};

pub struct OutBone {
    pub world: M4,
    pub pose: M4,
    pub arm: M4,
    pub bpt: Bpt,
    pub length: f32,
    pub rotmode: i64,
    pub segments: i64,
    pub doubt: bool,
}

pub struct OutObj {
    pub world: M4,
    pub space: ObjSpace,
    pub rotmode: i64,
    pub doubt: bool,
}

pub trait Outside {
    fn bone(&self, ob: u64, name: &str) -> Option<OutBone>;
    fn object(&self, ob: u64) -> Option<OutObj>;
    fn action_chan(&self, _act: u64, _slot: i64, _bone: &str, _frame: f32) -> Option<Vals> {
        None
    }
    fn curve(&self, _ob: u64) -> Option<std::rc::Rc<crate::blend_concurve::CurveNow>> {
        None
    }
}

#[derive(Default, Clone)]
pub struct Stats {
    pub unsupported: BTreeMap<i64, usize>,
    pub missing: usize,
    pub cycles: usize,
    pub ik_unsolved: usize,
    pub bbone_targets: usize,
    pub dq_armature: usize,
    pub drivers_failed: usize,
    pub outside_doubt: usize,
    pub python_bones: usize,
}

pub(crate) const NEW: u8 = 0;
const BUSY: u8 = 1;
pub(crate) const READY: u8 = 2;
pub(crate) const DONE: u8 = 3;

pub struct Solver<'a> {
    pub a: &'a Arm,
    pub plan: &'a Plan,
    pub world: M4,
    pub vals: Vec<Vals>,
    pub(crate) chan: Vec<M4>,
    pub(crate) chan_ok: Vec<bool>,
    pub(crate) anim: HashMap<Prop, f32>,
    pub(crate) frame: f32,
    pub(crate) dstate: Vec<u8>,
    pub(crate) dval: Vec<Option<f32>>,
    pub(crate) dyn_con: Vec<bool>,
    pub(crate) dyn_ik: Vec<bool>,
    pub pose: Vec<M4>,
    pub(crate) state: Vec<u8>,
    pub(crate) spl_done: Vec<bool>,
    pub(crate) cuts: HashMap<u64, Option<std::rc::Rc<crate::blend_concurve::Cut>>>,
    tree_done: Vec<bool>,
    pub(crate) tree_busy: Vec<bool>,
    pub(crate) index: HashMap<&'a str, usize>,
    pub(crate) out: &'a dyn Outside,
    pin: Option<&'a [M4]>,
    pub err: Vec<f32>,
    pub taint: Vec<bool>,
    pub deps: Vec<Vec<usize>>,
    pub(crate) bb: HashMap<usize, (Vec<M4>, bool)>,
    pub lag: HashMap<usize, f32>,
    pub stats: Stats,
}

impl<'a> Solver<'a> {
    pub fn new(a: &'a Arm, plan: &'a Plan, world: M4, vals: Vec<Vals>, anim: HashMap<Prop, f32>, frame: f32, out: &'a dyn Outside, pin: Option<&'a [M4]>) -> Solver<'a> {
        let n = a.bones.len();
        let (mut dyn_con, mut dyn_ik) = (a.drv.con.clone(), a.drv.ik.clone());
        for p in anim.keys() {
            if let Some(b) = p.bone() {
                dyn_con[b] |= p.is_con();
                dyn_ik[b] |= matches!(p, Prop::IkLock(..) | Prop::IkStiff(..) | Prop::IkStretch(..));
            }
        }
        let nd = a.drv.list.len();
        Solver { a, plan, world, vals, chan: vec![ID4; n], chan_ok: vec![false; n], anim, frame, dstate: vec![0; nd], dval: vec![None; nd], dyn_con, dyn_ik, pose: a.bones.iter().map(|x| x.arm).collect(), state: vec![NEW; n], spl_done: vec![false; plan.splines.len()], cuts: HashMap::new(), tree_done: vec![false; plan.trees.len()], tree_busy: vec![false; plan.trees.len()], index: a.bones.iter().enumerate().map(|(i, x)| (x.name.as_str(), i)).collect(), out, pin, err: vec![0.0; n], taint: vec![false; n], deps: vec![Vec::new(); n], bb: HashMap::new(), lag: HashMap::new(), stats: Stats::default() }
    }

    pub fn run(&mut self) {
        for i in 0..self.a.bones.len() {
            self.done(i);
        }
    }

    pub fn lag_next(&self) -> HashMap<usize, f32> {
        let mut m = self.lag.clone();
        for (d, x) in self.a.drv.list.iter().enumerate() {
            if let (true, 2, Some(v)) = (x.lag, self.dstate[d], self.dval[d]) {
                m.insert(d, v);
            }
        }
        m
    }

    pub(crate) fn is_busy(&self, j: usize) -> bool {
        self.state[j] == BUSY
    }

    pub(crate) fn settle_bone(&mut self, j: usize) {
        self.done(j);
    }

    pub(crate) fn bpt_of(&self, i: usize) -> Bpt {
        let x = &self.a.bones[i];
        bpt(x, (x.parent >= 0).then(|| (&self.a.bones[x.parent as usize].arm, &self.pose[x.parent as usize])))
    }

    pub(crate) fn need(&mut self, i: usize, j: usize) {
        if !self.deps[i].contains(&j) {
            self.deps[i].push(j);
        }
        if self.state[j] == BUSY {
            self.stats.cycles += 1;
            self.taint[i] = true;
            return;
        }
        if self.plan.common(i, j) { self.ready(j) } else { self.done(j) }
    }

    fn ready(&mut self, i: usize) {
        if self.state[i] >= BUSY {
            return;
        }
        self.where_is(i);
        self.state[i] = READY;
    }

    pub(crate) fn where_is(&mut self, i: usize) {
        self.state[i] = BUSY;
        if let Some(c) = &self.a.chans[i] {
            self.pose[i] = c.pose;
        }
        let a = self.a;
        let x = &a.bones[i];
        if x.parent >= 0 {
            self.need(i, x.parent as usize);
        }
        let chan = self.chan_of(i);
        if a.drv.python_bones.get(i).copied().unwrap_or(false) {
            self.stats.python_bones += 1;
            self.taint[i] = true;
        }
        let mut pose = self.bpt_of(i).apply(&chan);
        if let Some(c) = a.chans[i].as_ref().filter(|c| !c.cons.is_empty()) {
            let keep = pose[3];
            let mut cob = bm::mul(&self.world, &pose);
            self.pose[i] = pose;
            for k in 0..c.cons.len() {
                let con = self.con_now(i, k);
                if con.on() {
                    self.one(i, &con, &mut cob);
                }
            }
            pose = bm::mul(&inv(&self.world), &cob);
            if x.connected() {
                pose[3] = keep;
            }
        }
        self.pose[i] = pose;
    }

    fn one(&mut self, i: usize, con: &Con, cob: &mut M4) {
        if matches!(con.data, Data::Ik(_) | Data::SplineIk { .. }) {
            return;
        }
        if matches!(con.data, Data::Other) {
            *self.stats.unsupported.entry(con.ty).or_default() += 1;
            self.taint[i] = true;
            return;
        }
        if matches!(con.data, Data::Action { .. }) {
            return self.action(i, con, cob);
        }
        if matches!(con.data, Data::FollowPath { .. } | Data::ClampTo { .. }) {
            return self.on_curve(i, con, cob);
        }
        let a = self.a;
        let x = &a.bones[i];
        let order = a.chans[i].as_ref().map_or(1, |c| if c.rotmode > 0 { c.rotmode } else { 1 });
        let custom = if (con.own_space == sp::CUSTOM || con.tar_space == sp::CUSTOM) && con.space.ob != 0 {
            let own = OwnerSpace { arm: None, custom: &ID4 };
            self.target(i, &con.space, sp::WORLD, 0.0, 0, &own).map_or(ID4, |t| t.m)
        } else {
            ID4
        };
        let own = OwnerSpace { arm: Some(&x.arm), custom: &custom };
        let tars: Vec<Option<TarMat>> = if let Data::Armature { flag } = &con.data {
            if flag & 1 != 0 {
                self.stats.dq_armature += 1;
                self.taint[i] = true;
            }
            vec![self.armature_sum(i, con)]
        } else {
            let flag = if matches!(con.data, Data::TransLike { .. }) { con.flag | crate::blend_con::F_BBONE_FULL } else { con.flag };
            con.tars.iter().map(|t| if t.ob == 0 { None } else { self.target(i, t, con.tar_space, con.headtail, flag, &own) }).collect()
        };
        let old = *cob;
        let my = self.bpt_of(i);
        let space = BoneSpace { world: &self.world, bpt: &my, arm: &x.arm };
        let mut m = sp::convert(cob, sp::WORLD, con.own_space, &space, &own);
        let back = match eval(con, &mut m, &tars, order, &self.world) {
            Outcome::Done => con.flag & (1 << 6) == 0,
            Outcome::WorldOnce => false,
            Outcome::Unsupported => {
                *self.stats.unsupported.entry(con.ty).or_default() += 1;
                self.taint[i] = true;
                return;
            }
        };
        *cob = if back { sp::convert(&m, con.own_space, sp::WORLD, &space, &own) } else { m };
        if con.enforce < 1.0 {
            *cob = crate::blend_m4::interp(&old, cob, con.enforce);
        }
    }

    pub(crate) fn done(&mut self, i: usize) {
        if self.state[i] == DONE || self.state[i] == BUSY {
            return;
        }
        let trees = self.plan.member[i].clone();
        if trees.iter().any(|t| self.tree_busy[*t]) {
            self.stats.cycles += 1;
            self.ready(i);
            return;
        }
        if trees.is_empty() {
            self.ready(i);
        } else {
            for t in trees {
                self.tree(t);
            }
        }
        if let Some(t) = self.plan.spline_of[i] {
            self.spline(t);
        } else if self.plan.spline[i] {
            *self.stats.unsupported.entry(crate::blend_con::SPLINE_IK).or_default() += 1;
            self.taint[i] = true;
        }
        self.finish(i);
    }

    pub(crate) fn finish(&mut self, i: usize) {
        if self.state[i] == DONE {
            return;
        }
        self.state[i] = DONE;
        if let Some(truth) = self.pin {
            let (got, want) = (&self.pose[i], &truth[i]);
            self.err[i] = got.iter().flatten().zip(want.iter().flatten()).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
            self.pose[i] = *want;
        }
    }

    fn tree(&mut self, t: usize) {
        if self.tree_done[t] {
            return;
        }
        self.tree_done[t] = true;
        self.tree_busy[t] = true;
        let plan = self.plan;
        let tr = &plan.trees[t];
        for u in 0..t {
            if plan.trees[u].root == tr.root {
                self.tree(u);
            }
        }
        let a = self.a;
        let mut has = false;
        for g in &tr.targets {
            if a.chans[g.bone].is_some() {
                has |= self.con_now(g.bone, g.con).on();
            }
        }
        for &b in &tr.chans {
            if self.state[b] != DONE {
                self.state[b] = NEW;
                self.where_is(b);
                self.state[b] = READY;
            }
        }
        if has {
            if !crate::blend_ikrun::execute(self, tr) {
                self.stats.ik_unsolved += 1;
                for &b in &tr.chans {
                    self.taint[b] = true;
                }
            }
        }
        self.tree_busy[t] = false;
        for &b in &tr.chans {
            self.finish(b);
        }
    }

}
