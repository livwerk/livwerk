use crate::blend::Blend;
use crate::blend_anim::{Act, Curve};
use crate::blend_bpt::{Vals, bpt};
use crate::blend_iktree::{Plan, plan};
use crate::blend_m4::inv;
use crate::blend_mesh::{self as bm, ID4, M4};
use crate::blend_pose::{Bound, bind, stored};
use crate::blend_rig::Arm;
use crate::blend_solve::{OutBone, OutObj, Outside, Solver, Stats};
use crate::blend_space::ObjSpace;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

pub struct Ob {
    pub name: String,
    pub v: [[f32; 3]; 6],
    pub quat: [[f32; 4]; 2],
    pub axis: [[f32; 4]; 2],
    pub rotmode: i64,
    pub parent: u64,
    pub partype: i64,
    pub parsub: String,
    pub parentinv: M4,
    pub action: Option<(u64, i64)>,
    pub constraints: usize,
}

#[derive(Default)]
pub struct Report {
    pub err: Vec<f32>,
    pub taint: Vec<bool>,
    pub bad: Vec<bool>,
    pub stats: Stats,
}

pub struct Scene<'a> {
    pub(crate) b: &'a Blend,
    pub arms: &'a [Arm],
    pub plans: Vec<Plan>,
    pub(crate) acts: &'a [Act],
    obs: RefCell<HashMap<u64, Option<Rc<Ob>>>>,
    pub(crate) frame: Cell<f32>,
    pub(crate) curves: RefCell<HashMap<u64, Option<Rc<crate::blend_concurve::CurveShape>>>>,
    poses: RefCell<HashMap<usize, Rc<Vec<M4>>>>,
    busy: RefCell<Vec<usize>>,
    worlds: RefCell<HashMap<u64, Option<M4>>>,
    wbusy: RefCell<Vec<u64>>,
    binds: RefCell<Vec<Option<Bound<'a>>>>,
    base: RefCell<Vec<Vec<Vals>>>,
    ob_act: RefCell<HashMap<u64, Option<(&'a Act, Option<i64>)>>>,
    pub pins: RefCell<HashMap<usize, Vec<M4>>>,
    pub last: RefCell<HashMap<usize, Report>>,
    lag: RefCell<HashMap<usize, HashMap<usize, f32>>>,
    guests: RefCell<HashMap<usize, Vec<&'a crate::blend_drv::Driver>>>,
    guest_out: RefCell<HashMap<usize, Vec<Option<f32>>>>,
    bb_out: RefCell<HashMap<usize, Vec<M4>>>,
    pub odd: RefCell<std::collections::BTreeSet<String>>,
}

fn v3(a: &[f32]) -> [f32; 3] {
    [a[0], a[1], a[2]]
}

impl<'a> Scene<'a> {
    pub fn new(b: &'a Blend, arms: &'a [Arm], acts: &'a [Act]) -> Scene<'a> {
        let s = Scene { b, arms, plans: arms.iter().map(plan).collect(), acts, curves: RefCell::default(), obs: RefCell::default(), frame: Cell::new(0.0), poses: RefCell::default(), busy: RefCell::default(), worlds: RefCell::default(), wbusy: RefCell::default(), binds: RefCell::new(Vec::new()), base: RefCell::new(arms.iter().map(stored).collect()), ob_act: RefCell::default(), pins: RefCell::default(), last: RefCell::default(), lag: RefCell::default(), guests: RefCell::default(), guest_out: RefCell::default(), bb_out: RefCell::default(), odd: RefCell::default() };
        let binds = (0..arms.len()).map(|k| s.assigned(k)).collect();
        *s.binds.borrow_mut() = binds;
        s
    }

    fn assigned(&self, k: usize) -> Option<Bound<'a>> {
        let (addr, slot) = self.arms[k].action?;
        let act: &'a Act = self.acts.iter().find(|c| c.addr == addr)?;
        Some(bind(&self.arms[k], act, Some(slot).filter(|_| act.layered)))
    }

    pub fn set_action(&self, k: usize, act: Option<(&'a Act, Option<i64>)>, base: Vec<Vals>) {
        self.binds.borrow_mut()[k] = act.map(|(c, slot)| bind(&self.arms[k], c, slot));
        self.base.borrow_mut()[k] = base;
        self.ob_act.borrow_mut().insert(self.arms[k].ob, act);
        self.lag.borrow_mut().remove(&k);
        self.set_frame(self.frame.get());
    }

    pub fn reset_action(&self, k: usize) {
        let bd = self.assigned(k);
        self.binds.borrow_mut()[k] = bd;
        self.base.borrow_mut()[k] = stored(&self.arms[k]);
        self.ob_act.borrow_mut().remove(&self.arms[k].ob);
        self.lag.borrow_mut().remove(&k);
        self.set_frame(self.frame.get());
    }

    pub fn set_guests(&self, k: usize, drivers: Vec<&'a crate::blend_drv::Driver>) {
        self.guests.borrow_mut().insert(k, drivers);
    }

    pub fn guest_vals(&self, k: usize) -> Option<Vec<Option<f32>>> {
        self.guest_out.borrow().get(&k).cloned()
    }

    pub fn bbone_extra(&self, k: usize) -> Vec<M4> {
        self.bb_out.borrow().get(&k).cloned().unwrap_or_default()
    }

    pub fn set_frame(&self, f: f32) {
        self.frame.set(f);
        self.poses.borrow_mut().clear();
        self.worlds.borrow_mut().clear();
    }

    pub fn arm_of(&self, ob: u64) -> Option<usize> {
        self.arms.iter().position(|a| a.ob == ob)
    }

    fn ob(&self, addr: u64) -> Option<Rc<Ob>> {
        if let Some(o) = self.obs.borrow().get(&addr) {
            return o.clone();
        }
        let got = self.read_ob(addr).ok().flatten().map(Rc::new);
        self.obs.borrow_mut().insert(addr, got.clone());
        got
    }

    fn read_ob(&self, addr: u64) -> Result<Option<Ob>, engine_api::ApiError> {
        let b = self.b;
        if b.block_at(addr).map(|k| &k.code[..2]) != Some(b"OB") {
            return Ok(None);
        }
        let Some(ob) = b.view_as(addr, "Object")? else { return Ok(None) };
        let f4 = |n: &str| -> Result<[f32; 4], engine_api::ApiError> {
            let v = ob.f32n(n, 4)?;
            Ok([v[0], v[1], v[2], v[3]])
        };
        let ax = |a: &str, g: &str| -> Result<[f32; 4], engine_api::ApiError> {
            let v = ob.f32n(a, 3)?;
            Ok([v[0], v[1], v[2], ob.f32(g)?])
        };
        let mut action = None;
        if ob.has("adt") {
            if let Some(adt) = ob.deref("adt", "AnimData")? {
                let a = adt.ptr("action")?;
                if a != 0 {
                    action = Some((a, if adt.has("slot_handle") { adt.int("slot_handle")? } else { 0 }));
                }
            }
        }
        let cons = crate::blend_con::read(b, &ob).map_or(0, |c| c.iter().filter(|c| c.on()).count());
        Ok(Some(Ob {
            name: crate::cmd_blend::id_name(&ob)?,
            v: [v3(&ob.f32n("loc", 3)?), v3(&ob.f32n("dloc", 3)?), v3(&ob.f32n("size", 3)?), v3(&ob.f32n(if ob.has("dscale") { "dscale" } else { "dsize" }, 3)?), v3(&ob.f32n("rot", 3)?), v3(&ob.f32n("drot", 3)?)],
            quat: [f4("quat")?, f4("dquat")?],
            axis: [ax("rotAxis", "rotAngle")?, ax("drotAxis", "drotAngle")?],
            rotmode: ob.int("rotmode")?,
            parent: ob.ptr("parent")?,
            partype: ob.int("partype")?,
            parsub: ob.text("parsubstr")?,
            parentinv: crate::blend_rig::m4(&ob.f32n("parentinv", 16)?),
            action,
            constraints: cons,
        }))
    }

    fn local(&self, addr: u64, o: &Ob) -> M4 {
        let (mut v, mut quat, mut axis) = (o.v, o.quat, o.axis);
        let over = self.ob_act.borrow().get(&addr).copied();
        let picked: Option<(&Act, Option<i64>)> = match over {
            Some(x) => x,
            None => o.action.and_then(|(a, s)| self.acts.iter().find(|c| c.addr == a).map(|c| (c, Some(s).filter(|_| c.layered)))),
        };
        if let Some((act, slot)) = picked {
            let f = self.frame.get();
            for c in act.curves.iter().filter(|c: &&Curve| !c.muted && slot.is_none_or(|s| c.slot == s)) {
                let i = c.index.clamp(0, 3) as usize;
                match c.path.as_str() {
                    "location" if i < 3 => v[0][i] = c.eval(f),
                    "delta_location" if i < 3 => v[1][i] = c.eval(f),
                    "scale" if i < 3 => v[2][i] = c.eval(f),
                    "delta_scale" if i < 3 => v[3][i] = c.eval(f),
                    "rotation_euler" if i < 3 => v[4][i] = c.eval(f),
                    "delta_rotation_euler" if i < 3 => v[5][i] = c.eval(f),
                    "rotation_quaternion" => quat[0][i] = c.eval(f),
                    "delta_rotation_quaternion" => quat[1][i] = c.eval(f),
                    "rotation_axis_angle" => axis[0][(i + 3) % 4] = c.eval(f),
                    _ => {}
                }
            }
        }
        let (r, d) = match o.rotmode {
            m if m > 0 => (bm::euler(&v[4], m), bm::euler(&v[5], m)),
            -1 => (bm::axis_angle(&axis[0][..3], axis[0][3]), bm::axis_angle(&axis[1][..3], axis[1][3])),
            _ => (bm::quat(&quat[0]), bm::quat(&quat[1])),
        };
        let mut m = bm::mul(&d, &r);
        crate::blend_m4::rescale(&mut m, [v[2][0] * v[3][0], v[2][1] * v[3][1], v[2][2] * v[3][2]]);
        m[3] = [v[0][0] + v[1][0], v[0][1] + v[1][1], v[0][2] + v[1][2], 1.0];
        m
    }

    fn parent_mat(&self, o: &Ob) -> Option<M4> {
        let pw = self.world(o.parent)?;
        match o.partype & 15 {
            0 | 4 => Some(pw),
            7 => {
                let k = self.arm_of(o.parent)?;
                let a = &self.arms[k];
                let j = a.bones.iter().position(|x| x.name == o.parsub)?;
                let (pose, x) = (self.pose(k)[j], &a.bones[j]);
                let mut t = pose;
                if x.flag & (1 << 23) != 0 {
                    t = bm::mul(&pose, &inv(&x.arm));
                    t[3] = pose[3];
                } else {
                    for r in 0..3 {
                        t[3][r] += pose[1][r] * x.length;
                    }
                }
                Some(bm::mul(&pw, &t))
            }
            _ => {
                self.odd.borrow_mut().insert(format!("{} (parented to a vertex)", o.name));
                None
            }
        }
    }

    pub fn world(&self, addr: u64) -> Option<M4> {
        if let Some(m) = self.worlds.borrow().get(&addr) {
            return *m;
        }
        if self.wbusy.borrow().contains(&addr) {
            return None;
        }
        let o = self.ob(addr)?;
        self.wbusy.borrow_mut().push(addr);
        if o.constraints > 0 {
            self.odd.borrow_mut().insert(format!("{} (has constraints of its own, not evaluated)", o.name));
        }
        let local = self.local(addr, &o);
        let m = if o.parent != 0 { self.parent_mat(&o).map(|p| bm::mul(&bm::mul(&p, &o.parentinv), &local)) } else { Some(local) };
        self.wbusy.borrow_mut().pop();
        self.worlds.borrow_mut().insert(addr, m);
        m
    }

    pub fn arm_world(&self, k: usize) -> M4 {
        self.world(self.arms[k].ob).or(self.arms[k].world).unwrap_or(ID4)
    }

    pub fn pose(&self, k: usize) -> Rc<Vec<M4>> {
        if let Some(p) = self.poses.borrow().get(&k) {
            return p.clone();
        }
        let a = &self.arms[k];
        if self.busy.borrow().contains(&k) {
            return Rc::new(a.chans.iter().zip(&a.bones).map(|(c, x)| c.as_ref().map_or(x.arm, |c| c.pose)).collect());
        }
        self.busy.borrow_mut().push(k);
        let (vals, anim) = {
            let (binds, base) = (self.binds.borrow(), self.base.borrow());
            match &binds[k] {
                Some(bd) => (bd.vals(&base[k], self.frame.get()), bd.extra_vals(self.frame.get())),
                None => (base[k].clone(), HashMap::new()),
            }
        };
        let world = self.arm_world(k);
        let pin = self.pins.borrow().get(&k).cloned();
        let mut s = Solver::new(a, &self.plans[k], world, vals, anim, self.frame.get(), self, pin.as_deref());
        s.lag = self.lag.borrow().get(&k).cloned().unwrap_or_default();
        s.run();
        let bendy: Vec<usize> = (0..a.bones.len()).filter(|j| a.bones[*j].deform() && a.bones[*j].segments > 1).collect();
        if !bendy.is_empty() {
            let extra = bendy.iter().flat_map(|j| s.bbone_now(*j)).collect();
            self.bb_out.borrow_mut().insert(k, extra);
        }
        if a.drv.list.iter().any(|d| d.lag) {
            let next = s.lag_next();
            self.lag.borrow_mut().insert(k, next);
        }
        if let Some(gs) = self.guests.borrow().get(&k) {
            let vals = gs.iter().map(|d| s.drive_with(d)).collect();
            self.guest_out.borrow_mut().insert(k, vals);
        }
        let out = Rc::new(std::mem::take(&mut s.pose));
        let (taint, deps) = (std::mem::take(&mut s.taint), std::mem::take(&mut s.deps));
        let bad = spread(a, &taint, &deps);
        self.last.borrow_mut().insert(k, Report { err: std::mem::take(&mut s.err), taint, bad, stats: s.stats.clone() });
        self.busy.borrow_mut().pop();
        self.poses.borrow_mut().insert(k, out.clone());
        out
    }
}

impl Outside for Scene<'_> {
    fn bone(&self, ob: u64, name: &str) -> Option<OutBone> {
        let k = self.arm_of(ob)?;
        let a = &self.arms[k];
        let j = a.bones.iter().position(|x| x.name == name)?;
        let (pose, x) = (self.pose(k), &a.bones[j]);
        let bp = bpt(x, (x.parent >= 0).then(|| (&a.bones[x.parent as usize].arm, &pose[x.parent as usize])));
        let doubt = self.last.borrow().get(&k).is_some_and(|r| r.bad.get(j).copied().unwrap_or(false));
        Some(OutBone { world: self.arm_world(k), pose: pose[j], arm: x.arm, bpt: bp, length: x.length, rotmode: a.chans[j].as_ref().map_or(1, |c| c.rotmode), segments: x.segments, doubt })
    }

    fn curve(&self, ob: u64) -> Option<Rc<crate::blend_concurve::CurveNow>> {
        self.curve_now(ob)
    }

    fn action_chan(&self, act: u64, slot: i64, bone: &str, frame: f32) -> Option<crate::blend_bpt::Vals> {
        let a = self.acts.iter().find(|a| a.addr == act)?;
        Some(crate::blend_pose::bone_vals(a, a.layered.then_some(slot), bone, frame))
    }

    fn object(&self, ob: u64) -> Option<OutObj> {
        let world = self.world(ob)?;
        let o = self.ob(ob)?;
        let parent = if o.parent != 0 { self.world(o.parent).map(|p| bm::mul(&p, &o.parentinv)) } else { None };
        let doubt = o.partype & 15 == 7 && self.arm_of(o.parent).is_some_and(|k| {
            let j = self.arms[k].bones.iter().position(|x| x.name == o.parsub);
            self.last.borrow().get(&k).is_some_and(|r| j.is_some_and(|j| r.bad.get(j).copied().unwrap_or(false)))
        });
        Some(OutObj { world, space: ObjSpace { parent, own: self.local(ob, &o) }, rotmode: o.rotmode, doubt })
    }
}

pub fn spread(a: &Arm, taint: &[bool], deps: &[Vec<usize>]) -> Vec<bool> {
    let n = a.bones.len();
    let mut bad = taint.to_vec();
    if bad.len() != n || !bad.iter().any(|b| *b) {
        return bad;
    }
    for _ in 0..n {
        let mut moved = false;
        for i in 0..n {
            if !bad[i] && (a.bones[i].parent >= 0 && bad[a.bones[i].parent as usize] || deps[i].iter().any(|d| bad[*d])) {
                bad[i] = true;
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
    bad
}
