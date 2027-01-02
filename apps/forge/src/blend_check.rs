use crate::blend::Blend;
use crate::blend_mesh::M4;
use crate::blend_obj::Scene;
use crate::blend_rig::{Arm, con_name};
use engine_api::{ApiError, Value, json};
use std::collections::BTreeMap;

fn truth_of(z: &BTreeMap<String, crate::npz::Arr>, a: &Arm) -> Option<Vec<Vec<M4>>> {
    let arr = z.get(&format!("pose/{}", a.ob_name))?;
    let d = arr.f32s()?;
    let (nf, nb) = (*arr.shape.first()?, *arr.shape.get(1)?);
    if arr.shape.len() != 4 || nb != a.chan_order.len() || d.len() != nf * nb * 16 {
        return None;
    }
    let mut out = Vec::with_capacity(nf);
    for f in 0..nf {
        let mut frame: Vec<M4> = a.bones.iter().map(|x| x.arm).collect();
        for (n, &bone) in a.chan_order.iter().enumerate() {
            let s = &d[(f * nb + n) * 16..(f * nb + n) * 16 + 16];
            let mut m = [[0f32; 4]; 4];
            for c in 0..4 {
                for r in 0..4 {
                    m[c][r] = s[r * 4 + c];
                }
            }
            frame[bone] = m;
        }
        out.push(frame);
    }
    Some(out)
}

fn group(a: &Arm, sc: &Scene, k: usize, i: usize) -> String {
    let plan = &sc.plans[k];
    let mut names: Vec<&str> = a.chans[i].iter().flat_map(|c| c.cons.iter().filter(|c| c.on() && !c.is_ik()).map(|c| con_name(c.ty))).collect();
    names.sort();
    names.dedup();
    let mut s = names.join(" + ");
    if !plan.member[i].is_empty() {
        s = if s.is_empty() { "IK chain".into() } else { format!("IK chain + {s}") };
    }
    if plan.spline[i] {
        s = if s.is_empty() { "spline IK chain".into() } else { format!("Spline IK chain + {s}") };
    }
    if s.is_empty() { "no constraints".into() } else { s }
}

pub fn solve(b: &Blend, a: &Value) -> Result<Value, ApiError> {
    let arms = crate::blend_rig::armatures(b)?;
    let acts = crate::blend_anim::actions(b)?;
    let name = crate::args::s(a, "armature", "");
    let k = arms.iter().position(|x| x.ob_name == name).ok_or_else(|| ApiError::not_found(format!("No armature object {name}")).with("armatures", arms.iter().map(|x| x.ob_name.clone()).collect::<Vec<_>>()))?;
    let arm = &arms[k];
    let sc = Scene::new(b, &arms, &acts);
    let an = crate::args::s(a, "action", "");
    if !an.is_empty() {
        let act = acts.iter().find(|c| c.name == an).ok_or_else(|| ApiError::not_found(format!("No action {an}")))?;
        let slot = arm.action.filter(|x| x.0 == act.addr && act.layered).map(|x| x.1);
        sc.set_action(k, Some((act, slot)), crate::blend_pose::stored(arm));
    }
    let frames = crate::args::floats(a, "frames");
    let tp = crate::args::s(a, "truth", "");
    let mut truth: Vec<Option<Vec<Vec<M4>>>> = arms.iter().map(|_| None).collect();
    let tframes = if a["truth_frames"].is_null() { frames.clone() } else { crate::args::floats(a, "truth_frames") };
    if !tp.is_empty() {
        let path = crate::args::path(a, "truth")?;
        let bytes = std::fs::read(&path).map_err(|e| crate::cmd_io::io_err("read file", &path, e))?;
        let z = crate::npz::read(&bytes).map_err(|e| ApiError::new("bad_file", e))?;
        for (j, x) in arms.iter().enumerate() {
            truth[j] = truth_of(&z, x);
        }
        if truth[k].is_none() {
            return Err(ApiError::new("bad_file", format!("The reference has no pose/{name}, or the number of bones differs")));
        }
    }
    let n = arm.bones.len();
    let (mut err, mut taint) = (vec![0f32; n], vec![false; n]);
    let mut stats = crate::blend_solve::Stats::default();
    let want_poses = crate::args::b(a, "poses", false);
    let ob_names = crate::args::strs(a, "objects");
    let mut out_frames = Vec::new();
    let mut compared = 0usize;
    let free = crate::args::b(a, "free", false);
    let trace: Vec<usize> = crate::args::strs(a, "trace").iter().filter_map(|t| arm.bones.iter().position(|x| &x.name == t)).collect();
    let mut traced: Vec<Vec<f32>> = trace.iter().map(|_| Vec::new()).collect();
    for f in &frames {
        sc.set_frame(*f);
        let ti = tframes.iter().position(|t| (t - f).abs() < 1e-4);
        {
            let mut pins = sc.pins.borrow_mut();
            pins.clear();
            let others = crate::args::b(a, "pin_others", false);
            if let Some(ti) = ti.filter(|_| !free || others) {
                for (j, t) in truth.iter().enumerate().filter(|(j, _)| !(others && *j == k)) {
                    if let Some(fr) = t.as_ref().and_then(|t| t.get(ti)) {
                        pins.insert(j, fr.clone());
                    }
                }
            }
        }
        let pose = sc.pose(k);
        if let Some(rep) = sc.last.borrow().get(&k) {
            if let Some(tr) = ti.and_then(|ti| truth[k].as_ref().and_then(|t| t.get(ti))) {
                compared += 1;
                for i in 0..n {
                    let e = if free { pose[i].iter().flatten().zip(tr[i].iter().flatten()).map(|(x, y)| (x - y).abs()).fold(0.0, f32::max) } else { rep.err[i] };
                    err[i] = err[i].max(e);
                    if let Some(t) = trace.iter().position(|x| *x == i) {
                        traced[t].push(e);
                    }
                }
            }
            for i in 0..n {
                taint[i] |= rep.taint[i];
            }
            stats = rep.stats.clone();
        }
        let mut fr = json!({"frame": f});
        if want_poses {
            fr["pose"] = json!(pose.iter().map(|m| m.iter().flatten().copied().collect::<Vec<f32>>()).collect::<Vec<_>>());
        }
        if !ob_names.is_empty() {
            let mut om = serde_json::Map::new();
            for k2 in b.blocks.iter().filter(|x| &x.code == b"OB\0\0") {
                let nm = crate::cmd_blend::id_name(&b.view(k2, 0)?)?;
                if ob_names.contains(&nm) {
                    om.insert(nm, json!(sc.world(k2.old).map(|m| m.iter().flatten().copied().collect::<Vec<f32>>())));
                }
            }
            fr["objects"] = Value::Object(om);
        }
        if want_poses || !ob_names.is_empty() {
            out_frames.push(fr);
        }
    }
    let mut groups: BTreeMap<String, (usize, usize, usize, f32, String)> = BTreeMap::new();
    let (mut bad3, mut bad4, mut bad3_deform, mut deform) = (0usize, 0usize, 0usize, 0usize);
    for i in 0..n {
        let g = groups.entry(group(arm, &sc, k, i)).or_insert((0, 0, 0, 0.0, String::new()));
        g.0 += 1;
        g.1 += (err[i] > 1e-3) as usize;
        g.2 += (err[i] > 1e-4) as usize;
        if err[i] > g.3 {
            (g.3, g.4) = (err[i], arm.bones[i].name.clone());
        }
        bad3 += (err[i] > 1e-3) as usize;
        bad4 += (err[i] > 1e-4) as usize;
        deform += arm.bones[i].deform() as usize;
        bad3_deform += (arm.bones[i].deform() && err[i] > 1e-3) as usize;
    }
    let mut worst: Vec<usize> = (0..n).filter(|i| err[*i] > 1e-4).collect();
    worst.sort_by(|x, y| err[*y].total_cmp(&err[*x]));
    Ok(json!({
        "armature": arm.ob_name, "bones": arm.bones.iter().map(|x| x.name.clone()).collect::<Vec<_>>(),
        "pose_order": arm.chan_order.iter().map(|i| arm.bones[*i].name.clone()).collect::<Vec<_>>(), "frames": frames.len(), "compared_frames": compared,
        "deform_bones": deform, "off_1e3": bad3, "off_1e4": bad4, "off_1e3_deform": bad3_deform, "err": err,
        "tainted": taint.iter().filter(|t| **t).count(),
        "groups": groups.iter().map(|(g, v)| json!({"group": g, "bones": v.0, "off_1e3": v.1, "off_1e4": v.2, "worst": v.3, "worst_bone": v.4})).collect::<Vec<_>>(),
        "worst": worst.iter().take(40).map(|i| json!({"bone": arm.bones[*i].name, "err": err[*i], "group": group(arm, &sc, k, *i), "tainted": taint[*i]})).collect::<Vec<_>>(),
        "unsupported": stats.unsupported.iter().map(|(t, c)| (con_name(*t).to_string(), *c)).collect::<BTreeMap<_, _>>(),
        "missing_targets": stats.missing, "cycles": stats.cycles, "ik_unsolved": stats.ik_unsolved, "bbone_targets": stats.bbone_targets, "dq_armature": stats.dq_armature,
        "drivers": arm.drv.list.len(), "drivers_python": arm.drv.python, "drivers_failed": stats.drivers_failed,
        "ik_trees": sc.plans[k].trees.iter().map(|t| json!({"root": arm.bones[t.root].name, "bones": t.chans.len(), "targets": t.targets.len(), "iterations": t.iterations, "stretch": t.stretch})).collect::<Vec<_>>(),
        "odd_objects": sc.odd.borrow().iter().cloned().collect::<Vec<_>>(),
        "out": out_frames,
        "trace": trace.iter().zip(&traced).map(|(i, t)| json!({"bone": arm.bones[*i].name, "err": t})).collect::<Vec<_>>(),
    }))
}
