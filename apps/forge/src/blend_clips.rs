use crate::blend::Blend;
use crate::blend_anim::Act;
use crate::blend_bpt::REST;
use crate::blend_mesh::M4;
use crate::blend_obj::Scene;
use crate::blend_pose::{self, Bound};
use crate::blend_rig::{Arm, con_name};
use crate::glb_in::Loaded;
use std::collections::BTreeMap;

const MAX_FRAMES: usize = 20_000;

struct Job {
    name: String,
    frames: Vec<Vec<M4>>,
    worlds: Option<Vec<M4>>,
    times: Vec<f32>,
    note: String,
    f0: f32,
    assigned: bool,
    morph: Vec<Cols>,
}

type Cols = (String, Vec<String>, Vec<Vec<f32>>);

fn cols_of<'a>(all: &'a mut Vec<Cols>, obj: &str) -> &'a mut Cols {
    let k = match all.iter().position(|c| c.0 == obj) {
        Some(k) => k,
        None => {
            all.push((obj.to_string(), Vec::new(), Vec::new()));
            all.len() - 1
        }
    };
    &mut all[k]
}

pub type MorphJob = (Option<String>, String, f32, crate::clip::MTrack);

#[derive(Default)]
struct Doubt {
    bad: Vec<bool>,
    why: BTreeMap<String, usize>,
}

impl Doubt {
    fn add(&mut self, sc: &Scene, k: usize) {
        let last = sc.last.borrow();
        let Some(rep) = last.get(&k) else { return };
        if self.bad.is_empty() {
            self.bad = vec![false; rep.bad.len()];
        }
        for (t, r) in self.bad.iter_mut().zip(&rep.bad) {
            *t |= *r;
        }
        let s = &rep.stats;
        let mut put = |name: String, n: usize| {
            if n > 0 {
                let e = self.why.entry(name).or_insert(0);
                *e = (*e).max(n);
            }
        };
        for (ty, n) in &s.unsupported {
            put(format!("constraint type “{}” is not evaluated", con_name(*ty)), *n);
        }
        put("a bendy bone shape as target that cannot be computed (the bone is in another armature, or a driver of its shape failed); treated as straight".into(), s.bbone_targets);
        put("armature constraint with dual quaternions (computed linearly)".into(), s.dq_armature);
        put("missing target (an unreadable object or vertex group outside the armature)".into(), s.missing);
        put("a driver that failed".into(), s.drivers_failed);
        put("a bone driven by a driver that needs Python".into(), s.python_bones);
        put("a constraint target in another armature or object that is inexact itself".into(), s.outside_doubt);
        put("a dependency loop".into(), s.cycles);
    }

    fn deform_hit(&self, a: &Arm) -> usize {
        (0..a.bones.len().min(self.bad.len())).filter(|i| self.bad[*i] && a.bones[*i].deform()).count()
    }
}

fn pick_slot(a: &Arm, act: &Act) -> Option<i64> {
    if let Some((_, s)) = a.action.filter(|x| x.0 == act.addr) {
        return Some(s).filter(|_| act.layered);
    }
    if !act.layered || act.slots.len() < 2 {
        return None;
    }
    act.slots.iter().map(|s| (blend_pose::bind(a, act, Some(s.0)).used, s.0)).max_by_key(|x| x.0).map(|x| x.1)
}

fn curve_note(bound: &Bound, moves: bool) -> String {
    let mut s = String::new();
    if bound.strangers + bound.other_props > 0 {
        s += &format!("; {} curves name bones this armature lacks, {} drive properties that are not used (custom shapes, bendy bones …)", bound.strangers, bound.other_props);
    }
    if bound.non_bone > 0 {
        s += &format!("; {} curves do not drive bones{}", bound.non_bone, if moves { " (the location, rotation and scale of the armature object itself went to the track of its node)" } else { "" });
    }
    if bound.with_mods + bound.eased > 0 {
        s += &format!("; {} curves have modifiers that are not supported (noise, envelope …) and were ignored, {} have easing keys treated as linear", bound.with_mods, bound.eased);
    }
    s
}

fn baked_jobs(a: &Arm, z: &Baked, notes: &mut Vec<String>) -> Option<Vec<Job>> {
    let r = z.get("rigs")?.strs()?.iter().position(|n| *n == a.ob_name)?;
    let names = z.get(&format!("bones/{r}"))?.strs()?;
    let clips = z.get(&format!("clips/{r}"))?.strs()?;
    let fps = z.get("fps").and_then(|x| x.f32s()).and_then(|v| v.first().copied()).filter(|f| *f > 0.0).unwrap_or(24.0);
    let slot: Vec<Option<usize>> = names.iter().map(|n| a.bones.iter().position(|x| &x.name == n)).collect();
    let mats = |arr: &crate::npz::Arr, n: usize| -> Option<Vec<M4>> {
        let d = arr.f32s()?;
        (d.len() == n * 16).then(|| d.chunks_exact(16).map(|s| [0, 1, 2, 3].map(|c| [0, 1, 2, 3].map(|row| s[row * 4 + c]))).collect())
    };
    let mut out = Vec::new();
    for (c, cname) in clips.iter().enumerate() {
        let (Some(p), Some(w), Some(fr)) = (z.get(&format!("pose/{r}/{c}")), z.get(&format!("world/{r}/{c}")), z.get(&format!("frames/{r}/{c}")).and_then(|x| x.f32s())) else { continue };
        let nf = fr.len();
        let (Some(pm), Some(wm)) = (mats(p, nf * names.len()), mats(w, nf)) else {
            notes.push(format!("Baked pose {cname} has arrays of the wrong size and was not used"));
            continue;
        };
        let frames: Vec<Vec<M4>> = (0..nf).map(|f| {
            let mut pose: Vec<M4> = a.bones.iter().map(|x| x.arm).collect();
            for (n, s) in slot.iter().enumerate() {
                if let Some(i) = s {
                    pose[*i] = pm[f * names.len() + n];
                }
            }
            pose
        }).collect();
        let moves = wm.windows(2).any(|x| x[0].iter().flatten().zip(x[1].iter().flatten()).any(|(u, v)| (u - v).abs() > 1e-6));
        let note = format!("Action {cname} → clip: frames {} … {}, using the poses Blender baked frame by frame (constraints, IK and drivers included)", fr.first().copied().unwrap_or(0.0), fr.last().copied().unwrap_or(0.0));
        out.push(Job { name: cname.clone(), frames, worlds: moves.then_some(wm), times: fr.iter().map(|f| (f - fr[0]) / fps).collect(), note, f0: fr.first().copied().unwrap_or(0.0), assigned: false, morph: Vec::new() });
    }
    let missing = slot.iter().filter(|s| s.is_none()).count();
    if missing > 0 {
        notes.push(format!("Armature {}: {missing} baked bones are not in this file (was it baked from another version?)", a.ob_name));
    }
    Some(out)
}

pub type Baked = BTreeMap<String, crate::npz::Arr>;

pub fn build<'a>(b: &'a Blend, id: &str, arms: &'a [Arm], acts: &'a [Act], used: &[bool], fps: f32, solve: bool, baked: Option<&Baked>, morph: &[MorphJob], kd: &'a [crate::blend_keys::KeyDrv], out: &mut Loaded) {
    for (_, act, _, t) in morph {
        let duration = t.times.last().copied().unwrap_or(0.0);
        out.clips.push((format!("{}.{act}", t.obj), crate::clip::Clip { rig: String::new(), duration, tracks: Vec::new(), morph: vec![t.clone()] }));
    }
    let sc = Scene::new(b, arms, acts);
    for k in 0..arms.len() {
        sc.set_guests(k, kd.iter().filter(|d| d.rig == k).map(|d| &d.drv).collect());
    }
    for k in (0..arms.len()).filter(|k| used[*k]) {
        let guests: Vec<&crate::blend_keys::KeyDrv> = kd.iter().filter(|d| d.rig == k).collect();
        let (a, rn) = (&arms[k], format!("{id}.{}", arms[k].ob_name));
        let mut notes = Vec::new();
        let mut jobs: Vec<Job> = Vec::new();
        let mut doubt = Doubt::default();
        let poses: Vec<M4> = a.chans.iter().zip(&a.bones).map(|(c, x)| c.as_ref().map_or(x.arm, |c| c.pose)).collect();
        if poses.iter().any(|m| !m.iter().flatten().all(|v| v.is_finite()) || m[3][3] == 0.0) {
            notes.push(format!("Armature {}: the file stores no pose matrices, so there is no .saved clip", a.ob_name));
        } else {
            jobs.push(Job { name: "saved".into(), frames: vec![poses], worlds: None, times: vec![0.0], note: String::new(), f0: 0.0, assigned: false, morph: Vec::new() });
        }
        let from_bake = baked.and_then(|z| baked_jobs(a, z, &mut notes));
        let has_bake = from_bake.is_some();
        jobs.extend(from_bake.into_iter().flatten());
        if baked.is_some() && !has_bake {
            notes.push(format!("Armature {}: not among the baked poses. livwerk evaluates its actions itself", a.ob_name));
        }
        for act in acts.iter().filter(|_| !has_bake) {
            let assigned = a.action.is_some_and(|x| x.0 == act.addr);
            let slot = pick_slot(a, act);
            let probe = blend_pose::bind(a, act, slot);
            if probe.used == 0 {
                continue;
            }
            if !assigned && arms.iter().enumerate().any(|(j, o)| j != k && blend_pose::bind(o, act, pick_slot(o, act)).used > probe.used) {
                continue;
            }
            let Some((s, e)) = probe.frames else { continue };
            let (f0, f1) = (s.floor(), e.ceil());
            let n = (f1 - f0) as usize + 1;
            if n > MAX_FRAMES {
                notes.push(format!("Action {}: {n} frames, more than {MAX_FRAMES}. Not read", act.name));
                continue;
            }
            let base = if assigned { blend_pose::stored(a) } else { vec![REST; a.bones.len()] };
            let unkeyed = if assigned { 0 } else { probe.unkeyed(a) };
            let (mut frames, mut worlds) = (Vec::with_capacity(n), Vec::with_capacity(n));
            let mut driven: Vec<Vec<Option<f32>>> = Vec::new();
            if solve {
                sc.set_action(k, Some((act, slot)), base);
                for i in 0..n {
                    sc.set_frame(f0 + i as f32);
                    let mut pose = sc.pose(k).as_ref().clone();
                    pose.extend(sc.bbone_extra(k));
                    frames.push(pose);
                    worlds.push(sc.arm_world(k));
                    doubt.add(&sc, k);
                    if !guests.is_empty() {
                        driven.push(sc.guest_vals(k).unwrap_or_default());
                    }
                }
                sc.reset_action(k);
            } else {
                frames.extend((0..n).map(|i| blend_pose::pose(a, &probe.vals(&base, f0 + i as f32))));
            }
            let moves = worlds.windows(2).any(|w| w[0].iter().flatten().zip(w[1].iter().flatten()).any(|(x, y)| (x - y).abs() > 1e-6));
            let mut note = format!("Action {} → clip {rn}.{}: frames {f0} … {f1}, {} curves", act.name, act.name, probe.used);
            if unkeyed > 0 {
                note += &format!("; {unkeyed} bones have no keys in this action and stay at rest (it is not the action assigned to the object)");
            }
            note += &curve_note(&probe, moves);
            let mut tracks: Vec<Cols> = Vec::new();
            if driven.len() == n {
                for (gi, g) in guests.iter().enumerate() {
                    let c = cols_of(&mut tracks, &g.obj);
                    c.1.push(g.key.clone());
                    c.2.push(driven.iter().map(|row| row.get(gi).copied().flatten().unwrap_or(g.stored).clamp(g.range.0, g.range.1)).collect());
                }
            }
            jobs.push(Job { name: act.name.clone(), frames, worlds: moves.then_some(worlds), times: (0..n).map(|i| i as f32 / fps).collect(), note, f0, assigned, morph: tracks });
        }
        let (extra_bones, segs) = crate::blend_bbskin::plan(a);
        let export;
        let ea: &Arm = if segs.is_empty() {
            a
        } else {
            let n = a.bones.len() + extra_bones.len();
            for j in jobs.iter_mut() {
                for f in j.frames.iter_mut().filter(|f| f.len() == a.bones.len()) {
                    let extra = crate::blend_bbskin::extra_static(a, &segs, f);
                    f.extend(extra);
                }
            }
            notes.push(format!("Armature {}: {} deforming bendy bones were split at their seams into {} joints (named bone#index). Vertex weights go to the two nearest seams, as in Blender (curved mapping is treated as straight)", a.ob_name, segs.len(), extra_bones.len()));
            export = Arm { ob: a.ob, ob_name: a.ob_name.clone(), data_name: a.data_name.clone(), world: a.world, bones: a.bones.iter().cloned().chain(extra_bones).collect(), chans: (0..n).map(|_| None).collect(), action: None, drivers: 0, driven: vec![false; n], nla: 0, chan_order: Vec::new(), drv: Default::default() };
            &export
        };
        let sets: Vec<&[Vec<M4>]> = jobs.iter().map(|j| j.frames.as_slice()).collect();
        let (parents, moved, _) = blend_pose::export_parents(ea, &sets);
        out.rigs.push((rn.clone(), blend_pose::rig(ea, &parents, &mut notes)));
        if moved > 0 {
            notes.push(format!("Armature {}: {moved} bones are sheared against their parent (the parent stretches unevenly and they do not inherit scale the usual way), which one set of translation, rotation and scale cannot hold. They are exported under the armature node in armature space; the pose is unchanged", a.ob_name));
        }
        for j in jobs {
            let (mut c, sheared) = blend_pose::clip(ea, &parents, &rn, &j.frames, &j.times, j.worlds.as_deref());
            let mut cols = j.morph;
            if j.assigned {
                for (_, _, f0, t) in morph.iter().filter(|m| m.0.as_deref() == Some(rn.as_str())) {
                    let rows: Vec<Vec<f32>> = j.times.iter().map(|x| t.at(x - (f0 - j.f0) / fps)).collect();
                    let c = cols_of(&mut cols, &t.obj);
                    for (k, name) in t.names.iter().enumerate().filter(|(_, n)| !c.1.contains(n)).collect::<Vec<_>>() {
                        c.1.push(name.clone());
                        c.2.push(rows.iter().map(|r| r[k]).collect());
                    }
                }
            }
            for (obj, names, cs) in cols {
                let vals = (0..j.times.len()).flat_map(|f| cs.iter().map(move |col| col[f])).collect();
                c.morph.push(crate::clip::MTrack { obj, names, times: j.times.clone(), vals, step: false });
            }
            let mut note = j.note;
            if sheared > 0 {
                let what = format!("{sheared} bones are sheared in armature space too on some frames. Those are approximated");
                note = if note.is_empty() { format!("Clip {rn}.{}: {what}", j.name) } else { format!("{note};{what}") };
            }
            if j.name == "saved" && c.tracks.is_empty() {
                notes.push(format!("Armature {}: the saved state is the rest pose, so there is no .saved clip", a.ob_name));
                continue;
            }
            if !note.is_empty() {
                notes.push(if j.name == "saved" { note } else { format!("{note}, {} tracks", c.tracks.len()) });
            }
            out.clips.push((format!("{rn}.{}", j.name), c));
        }
        if !has_bake {
            rig_notes(a, solve, &doubt, &sc, k, &mut notes);
        }
        out.notes.append(&mut notes);
    }
    let odd = sc.odd.borrow();
    if !odd.is_empty() {
        out.notes.push(format!("The placement of these constraint targets is incomplete: {}", odd.iter().cloned().collect::<Vec<_>>().join("、")));
    }
}

fn rig_notes(a: &Arm, solve: bool, doubt: &Doubt, sc: &Scene, k: usize, notes: &mut Vec<String>) {
    let deform = a.bones.iter().filter(|x| x.deform()).count();
    let ncon: usize = a.chans.iter().flatten().map(|c| c.cons.iter().filter(|c| c.on()).count()).sum();
    let fk = a.fk_ok();
    let by_keys_bad = a.bones.iter().zip(&fk).filter(|(x, ok)| x.deform() && !**ok).count();
    if solve && (ncon > 0 || !a.drv.list.is_empty()) {
        let mut s = format!("Armature {}: constraints, IK and drivers were evaluated as in Blender ({ncon} active constraints, {} IK trees, {} drivers)", a.ob_name, sc.plans[k].trees.len(), a.drv.list.len());
        let hit = doubt.deform_hit(a);
        if hit > 0 || !doubt.why.is_empty() {
            s += &format!("; of {deform} deforming bones, {hit} (or bones they depend on) have inexact parts: {}", doubt.why.iter().map(|(w, n)| format!("{w} × {n}")).collect::<Vec<_>>().join("、"));
        }
        if a.drv.python > 0 {
            s += &format!("; {} drivers need Python and were not evaluated (their properties keep the saved values)", a.drv.python);
        }
        notes.push(s);
    } else if by_keys_bad > 0 {
        notes.push(format!("Armature {}: of {deform} deforming bones, {by_keys_bad} (or their parents) move by constraints, IK or drivers, which were not evaluated (constraints: false). These bones are wrong in the clips; .saved holds the pose Blender stored in the file, constraints included", a.ob_name));
    }
    if a.nla > 0 {
        notes.push(format!("Armature {} has {} NLA tracks (actions blended on a timeline). They are not blended here: each action gives its own clip", a.ob_name, a.nla));
    }
}
