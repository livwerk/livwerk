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
            put(format!("不求值的约束「{}」", con_name(*ty)), *n);
        }
        put("柔性骨的形状当目标、但算不了的(那根骨在别的骨架上 / 形状参数的驱动器没算成;按直的骨算)".into(), s.bbone_targets);
        put("骨架约束用双四元数(按线性算)".into(), s.dq_armature);
        put("取不到的目标(骨架外面读不了的物体 / 顶点组)".into(), s.missing);
        put("没算成的驱动器".into(), s.drivers_failed);
        put("要 Python 才能算的驱动器管着的骨".into(), s.python_bones);
        put("约束对着的别的骨架 / 物体那边有算不准的成分".into(), s.outside_doubt);
        put("依赖成环".into(), s.cycles);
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
        s += &format!(";{} 条曲线的骨不在这副骨架里、{} 条管的是用不上的属性(自定义形状、柔性骨 …)", bound.strangers, bound.other_props);
    }
    if bound.non_bone > 0 {
        s += &format!(";{} 条曲线管的不是骨{}", bound.non_bone, if moves { "(其中骨架物体自己的移动 / 旋转 / 缩放记进了骨架物体那一节的轨道)" } else { "" });
    }
    if bound.with_mods + bound.eased > 0 {
        s += &format!(";{} 条曲线带这里不认的修改器(噪声、包络 …)没算、{} 条有缓动型的键按直线算", bound.with_mods, bound.eased);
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
            notes.push(format!("烘好的姿势里片段 {cname} 的数组大小对不上,没用"));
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
        let note = format!("动作 {cname} → 片段:第 {} … {} 帧,用的是 Blender 逐帧烘好的姿势(约束 / IK / 驱动器的结果都在里面)", fr.first().copied().unwrap_or(0.0), fr.last().copied().unwrap_or(0.0));
        out.push(Job { name: cname.clone(), frames, worlds: moves.then_some(wm), times: fr.iter().map(|f| (f - fr[0]) / fps).collect(), note, f0: fr.first().copied().unwrap_or(0.0), assigned: false, morph: Vec::new() });
    }
    let missing = slot.iter().filter(|s| s.is_none()).count();
    if missing > 0 {
        notes.push(format!("骨架 {}:烘好的姿势里有 {missing} 根骨在这份文件的骨架里找不到(文件和烘的时候不是同一份?)", a.ob_name));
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
            notes.push(format!("骨架 {}:存档里的姿势矩阵是空的(这份存档没算过姿势),没有 .saved 片段", a.ob_name));
        } else {
            jobs.push(Job { name: "saved".into(), frames: vec![poses], worlds: None, times: vec![0.0], note: String::new(), f0: 0.0, assigned: false, morph: Vec::new() });
        }
        let from_bake = baked.and_then(|z| baked_jobs(a, z, &mut notes));
        let has_bake = from_bake.is_some();
        jobs.extend(from_bake.into_iter().flatten());
        if baked.is_some() && !has_bake {
            notes.push(format!("骨架 {}:烘好的姿势里没有它,动作照常由 livwerk 自己求值", a.ob_name));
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
                notes.push(format!("动作 {}:{n} 帧,超过 {MAX_FRAMES} 帧,没读", act.name));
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
            let mut note = format!("动作 {} → 片段 {rn}.{}:第 {f0} … {f1} 帧、{} 条曲线", act.name, act.name, probe.used);
            if unkeyed > 0 {
                note += &format!(";{unkeyed} 根骨在这个动作里没有键,按静止姿势放(它不是物体上挂着的动作)");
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
            notes.push(format!("骨架 {}:{} 根参与变形的柔性骨(B-Bone)按接缝拆成了 {} 个关节(名字 = 骨名#序号),顶点对它的权重按在骨上的位置分给相邻两个接缝 —— 同 Blender 的算法(弯的映射方式按直的算)", a.ob_name, segs.len(), extra_bones.len()));
            export = Arm { ob: a.ob, ob_name: a.ob_name.clone(), data_name: a.data_name.clone(), world: a.world, bones: a.bones.iter().cloned().chain(extra_bones).collect(), chans: (0..n).map(|_| None).collect(), action: None, drivers: 0, driven: vec![false; n], nla: 0, chan_order: Vec::new(), drv: Default::default() };
            &export
        };
        let sets: Vec<&[Vec<M4>]> = jobs.iter().map(|j| j.frames.as_slice()).collect();
        let (parents, moved, _) = blend_pose::export_parents(ea, &sets);
        out.rigs.push((rn.clone(), blend_pose::rig(ea, &parents, &mut notes)));
        if moved > 0 {
            notes.push(format!("骨架 {}:{moved} 根骨相对父骨带切变(父骨拉伸得不均匀、它又不照常继承缩放),每根骨一组平移旋转缩放表示不了:导出时改挂到骨架物体那一节上、记骨架坐标里的值,姿势不变", a.ob_name));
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
                let what = format!("{sheared} 根骨有的帧在骨架坐标里也带切变,表示不了,取了近似");
                note = if note.is_empty() { format!("片段 {rn}.{}:{what}", j.name) } else { format!("{note};{what}") };
            }
            if j.name == "saved" && c.tracks.is_empty() {
                notes.push(format!("骨架 {}:存档那一刻就是静止姿势,没有 .saved 片段", a.ob_name));
                continue;
            }
            if !note.is_empty() {
                notes.push(if j.name == "saved" { note } else { format!("{note}、{} 条轨道", c.tracks.len()) });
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
        out.notes.push(format!("约束对着的这些物体的摆放没算全:{}", odd.iter().cloned().collect::<Vec<_>>().join("、")));
    }
}

fn rig_notes(a: &Arm, solve: bool, doubt: &Doubt, sc: &Scene, k: usize, notes: &mut Vec<String>) {
    let deform = a.bones.iter().filter(|x| x.deform()).count();
    let ncon: usize = a.chans.iter().flatten().map(|c| c.cons.iter().filter(|c| c.on()).count()).sum();
    let fk = a.fk_ok();
    let by_keys_bad = a.bones.iter().zip(&fk).filter(|(x, ok)| x.deform() && !**ok).count();
    if solve && (ncon > 0 || !a.drv.list.is_empty()) {
        let mut s = format!("骨架 {}:动作片段里约束 / IK / 驱动器照 Blender 的算法求了值({ncon} 条开着的约束、{} 棵 IK 树、{} 个驱动器)", a.ob_name, sc.plans[k].trees.len(), a.drv.list.len());
        let hit = doubt.deform_hit(a);
        if hit > 0 || !doubt.why.is_empty() {
            s += &format!(";{deform} 根参与变形的骨里 {hit} 根(自己或它依赖的骨)有算不准的成分:{}", doubt.why.iter().map(|(w, n)| format!("{w} × {n}")).collect::<Vec<_>>().join("、"));
        }
        if a.drv.python > 0 {
            s += &format!(";{} 个驱动器的表达式要 Python 才能算,没求值(它们管的属性用存档里的值)", a.drv.python);
        }
        notes.push(s);
    } else if by_keys_bad > 0 {
        notes.push(format!("骨架 {}:{deform} 根参与变形的骨里 {by_keys_bad} 根(或它们的上级)靠约束 / IK / 驱动器动 —— 这次没求值(constraints: false),动作片段放出来这些骨不对;.saved 是存档里存着的那一刻的姿势(Blender 存档时算好的,约束的结果在里面)", a.ob_name));
    }
    if a.nla > 0 {
        notes.push(format!("骨架 {}:有 {} 条 NLA 轨道(几段动作排在时间线上混着放),这里不混:每个动作各出各的片段", a.ob_name, a.nla));
    }
}
