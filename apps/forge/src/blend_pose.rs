use crate::blend_anim::{Act, Curve};
use crate::blend_assets::to_engine;
use crate::blend_mesh::{self as bm, ID4, M4};
use crate::blend_drv::Prop;
use crate::blend_rig::Arm;
use std::collections::HashMap;
use crate::clip::{Chan, Clip, Track};
use crate::q::{self, Q};
use crate::rig::{Bone, Rig};
use engine_core_mesh::v::*;

fn conj_f(m: &M4) -> Xf {
    Xf { x: [m[0][0], -m[0][1], -m[0][2]], y: [-m[1][0], m[1][1], m[1][2]], z: [-m[2][0], m[2][1], m[2][2]], t: [-m[3][0], m[3][1], m[3][2]] }
}

fn world_cf(m: &M4) -> Xf {
    let c = |v: [f32; 4]| to_engine([v[0], v[1], v[2]]);
    Xf { x: mul(c(m[0]), -1.0), y: c(m[1]), z: c(m[2]), t: c(m[3]) }
}

fn trs(x: Xf) -> Option<(V3, Q, V3)> {
    q::decompose(x)
}

fn trs_loose(m: Xf) -> (V3, Q, V3) {
    let s = [len(m.x), len(m.y), len(m.z)];
    let y = norm_or(m.y, Y);
    let x = norm_or(madd(m.x, y, -dot(m.x, y)), X);
    let z = cross(x, y);
    (m.t, q::from_basis(x, y, z), if dot(z, m.z) < 0.0 { [s[0], s[1], -s[2]] } else { s })
}

fn locals(world: &[M4], parents: &[i32]) -> Vec<M4> {
    world.iter().zip(parents).map(|(w, p)| if *p < 0 { *w } else { bm::mul(&bm::invert(&world[*p as usize]).unwrap_or(ID4), w) }).collect()
}

pub fn root_name(a: &Arm) -> String {
    if a.bones.iter().any(|x| x.name == a.ob_name) { format!("{}.object", a.ob_name) } else { a.ob_name.clone() }
}

pub fn export_parents(a: &Arm, sets: &[&[Vec<M4>]]) -> (Vec<i32>, usize, usize) {
    let mut parents: Vec<i32> = a.bones.iter().map(|x| x.parent).collect();
    let ok = |m: &M4| trs(conj_f(m)).is_some();
    let (mut moved, mut stuck) = (0usize, 0usize);
    let mut approx = vec![false; a.bones.len()];
    for (i, x) in a.bones.iter().enumerate() {
        if x.parent < 0 {
            continue;
        }
        let p = x.parent as usize;
        let mut shear = approx[p];
        if !shear {
            'all: for frames in sets {
                for w in frames.iter() {
                    if !ok(&bm::mul(&bm::invert(&w[p]).unwrap_or(ID4), &w[i])) {
                        shear = true;
                        break 'all;
                    }
                }
            }
        }
        if !shear {
            continue;
        }
        if sets.iter().all(|frames| frames.iter().all(|w| ok(&w[i]))) && ok(&x.arm) {
            parents[i] = -1;
            moved += 1;
        } else {
            approx[i] = true;
            stuck += 1;
        }
    }
    (parents, moved, stuck)
}

pub fn rig(a: &Arm, parents: &[i32], notes: &mut Vec<String>) -> Rig {
    let world = a.world.unwrap_or(ID4);
    let mut out = Rig::default();
    let root = world_cf(&world);
    let (t, r, s) = trs(root).unwrap_or_else(|| {
        notes.push(format!("Armature object {} is sheared or mirrored. Only its position was used", a.ob_name));
        (root.t, q::QID, [1.0; 3])
    });
    out.bones.push(Bone { name: root_name(a), parent: -1, t, r, s, tail: add(root.t, [0.0, 0.1, 0.0]) });
    let rest: Vec<M4> = a.bones.iter().map(|x| x.arm).collect();
    let mut odd = 0;
    for ((x, l), p) in a.bones.iter().zip(locals(&rest, parents)).zip(parents) {
        let lx = conj_f(&l);
        let (t, r, s) = trs(lx).unwrap_or_else(|| {
            odd += 1;
            (lx.t, q::QID, [1.0; 3])
        });
        out.bones.push(Bone { name: x.name.clone(), parent: p + 1, t, r, s, tail: to_engine(bm::apply(&world, x.tail)) });
    }
    if odd > 0 {
        notes.push(format!("Armature {}: {odd} bones are sheared against their parent at rest. Only their positions were used", a.ob_name));
    }
    out
}

pub use crate::blend_bpt::{REST, Vals};

pub fn stored(a: &Arm) -> Vec<Vals> {
    a.chans.iter().map(|c| c.as_ref().map_or(REST, |c| Vals { loc: c.loc, quat: c.quat, eul: c.eul, axis: c.axis, angle: c.angle, size: c.size })).collect()
}

pub fn pose(a: &Arm, vals: &[Vals]) -> Vec<M4> {
    let mut out: Vec<M4> = Vec::with_capacity(a.bones.len());
    for (i, x) in a.bones.iter().enumerate() {
        let rotmode = a.chans[i].as_ref().map_or(0, |c| c.rotmode);
        let cm = crate::blend_bpt::chan_mat(&vals[i], rotmode, x.flag);
        let par = (x.parent >= 0).then(|| (&a.bones[x.parent as usize].arm, &out[x.parent as usize]));
        let m = crate::blend_bpt::bpt(x, par).apply(&cm);
        out.push(m);
    }
    out
}

pub struct Bound<'a> {
    per_bone: Vec<Vec<(&'a Curve, u8)>>,
    extra: Vec<(&'a Curve, Prop)>,
    pub used: usize,
    pub non_bone: usize,
    pub strangers: usize,
    pub other_props: usize,
    pub with_mods: usize,
    pub eased: usize,
    pub frames: Option<(f32, f32)>,
}

pub fn bind<'a>(a: &Arm, act: &'a Act, slot: Option<i64>) -> Bound<'a> {
    let index: std::collections::HashMap<&str, usize> = a.bones.iter().enumerate().map(|(i, x)| (x.name.as_str(), i)).collect();
    let mut b = Bound { per_bone: (0..a.bones.len()).map(|_| Vec::new()).collect(), extra: Vec::new(), used: 0, non_bone: 0, strangers: 0, other_props: 0, with_mods: 0, eased: 0, frames: None };
    for c in act.curves.iter().filter(|c| !c.muted && slot.is_none_or(|s| c.slot == s)) {
        let Some((name, rest)) = crate::blend_drv::split_bone_path(&c.path) else {
            b.non_bone += 1;
            continue;
        };
        let Some(i) = index.get(name.as_str()) else {
            b.strangers += 1;
            continue;
        };
        let prop = rest.strip_prefix('.').unwrap_or(rest);
        let (kind, width) = match prop {
            "location" => (0u8, 3),
            "rotation_quaternion" => (1, 4),
            "rotation_euler" => (2, 3),
            "rotation_axis_angle" => (3, 4),
            "scale" => (4, 3),
            _ => {
                match crate::blend_drv::bone_prop(a.chans[*i].as_ref(), *i, rest, c.index).filter(|p| *p != Prop::Other) {
                    Some(p) => b.extra.push((c, p)),
                    None => b.other_props += 1,
                }
                continue;
            }
        };
        if c.index < 0 || c.index >= width {
            continue;
        }
        b.per_bone[*i].push((c, kind * 4 + c.index as u8));
        b.used += 1;
        b.with_mods += (c.mods_bad > 0) as usize;
        b.eased += c.keys.iter().any(|k| k.ipo > 2) as usize;
        if let Some((s, e)) = c.range() {
            b.frames = Some(b.frames.map_or((s, e), |f| (f.0.min(s), f.1.max(e))));
        }
    }
    b
}

impl Bound<'_> {
    pub fn unkeyed(&self, a: &Arm) -> usize {
        self.per_bone.iter().zip(&a.chans).filter(|(c, ch)| c.is_empty() && ch.is_some()).count()
    }

    pub fn extra_vals(&self, frame: f32) -> HashMap<Prop, f32> {
        self.extra.iter().map(|(c, p)| (p.clone(), c.eval(frame))).collect()
    }

    pub fn vals(&self, base: &[Vals], frame: f32) -> Vec<Vals> {
        let mut out = base.to_vec();
        for (v, cs) in out.iter_mut().zip(&self.per_bone) {
            for (c, code) in cs {
                let (x, k) = (c.eval(frame), (*code % 4) as usize);
                match code / 4 {
                    0 => v.loc[k] = x,
                    1 => v.quat[k] = x,
                    2 => v.eul[k] = x,
                    3 if k == 0 => v.angle = x,
                    3 => v.axis[k - 1] = x,
                    _ => v.size[k] = x,
                }
            }
        }
        out
    }
}

pub fn bone_vals(act: &Act, slot: Option<i64>, bone: &str, frame: f32) -> Vals {
    let mut v = crate::blend_bpt::REST;
    for c in act.curves.iter().filter(|c| !c.muted && slot.is_none_or(|s| c.slot == s)) {
        let Some((name, rest)) = crate::blend_drv::split_bone_path(&c.path) else { continue };
        if name != bone || c.index < 0 {
            continue;
        }
        let (x, k) = (c.eval(frame), c.index as usize);
        match (rest.strip_prefix('.').unwrap_or(rest), k) {
            ("location", 0..=2) => v.loc[k] = x,
            ("rotation_quaternion", 0..=3) => v.quat[k] = x,
            ("rotation_euler", 0..=2) => v.eul[k] = x,
            ("rotation_axis_angle", 0) => v.angle = x,
            ("rotation_axis_angle", 1..=3) => v.axis[k - 1] = x,
            ("scale", 0..=2) => v.size[k] = x,
            _ => {}
        }
    }
    v
}

pub fn clip(a: &Arm, parents: &[i32], rig_name: &str, frames: &[Vec<M4>], times: &[f32], worlds: Option<&[M4]>) -> (Clip, usize) {
    let rest: Vec<Option<(V3, Q, V3)>> = locals(&a.bones.iter().map(|x| x.arm).collect::<Vec<_>>(), parents).iter().map(|l| trs(conj_f(l))).collect();
    let per: Vec<Vec<M4>> = frames.iter().map(|w| locals(w, parents)).collect();
    let mut out = Clip { rig: rig_name.to_string(), duration: times.last().copied().unwrap_or(0.0), ..Clip::default() };
    let mut sheared = 0usize;
    let emit = |out: &mut Clip, name: &str, r0: (V3, Q, V3), xs: &mut dyn Iterator<Item = Xf>| -> bool {
        let mut loose = false;
        let (mut ts, mut rs, mut ss) = (Vec::new(), Vec::new(), Vec::new());
        let (mut dt, mut dr, mut ds, mut prev) = (false, false, false, r0.1);
        for lx in xs {
            let (t, mut r, s) = trs(lx).unwrap_or_else(|| {
                loose = true;
                trs_loose(lx)
            });
            if r.iter().zip(&prev).map(|(a, b)| a * b).sum::<f32>() < 0.0 {
                r = r.map(|x| -x);
            }
            prev = r;
            dt |= dist(t, r0.0) > 1e-5;
            dr |= r.iter().zip(&r0.1).any(|(a, b)| (a - b).abs() > 1e-6);
            ds |= dist(s, r0.2) > 1e-5;
            ts.extend(t);
            rs.extend(r);
            ss.extend(s);
        }
        for (on, chan, vals) in [(dt, Chan::T, ts), (dr, Chan::R, rs), (ds, Chan::S, ss)] {
            if on {
                out.tracks.push(Track { bone: name.to_string(), chan, times: times.to_vec(), vals, step: false });
            }
        }
        loose
    };
    if let (Some(ws), Some(r0)) = (worlds, trs(world_cf(&a.world.unwrap_or(ID4)))) {
        if ws.iter().all(|w| trs(world_cf(w)).is_some()) {
            emit(&mut out, &root_name(a), r0, &mut ws.iter().map(world_cf));
        }
    }
    for (i, x) in a.bones.iter().enumerate() {
        let Some(r0) = rest[i] else { continue };
        sheared += emit(&mut out, &x.name, r0, &mut per.iter().map(|f| conj_f(&f[i]))) as usize;
    }
    (out, sheared)
}
