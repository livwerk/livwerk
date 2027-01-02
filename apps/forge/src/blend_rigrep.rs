use crate::blend::{Blend, View};
use crate::blend_anim::{self, Act};
use crate::blend_rig::{self, Arm, bone_path, con_name, is_xform};
use crate::blend_skin;
use crate::cmd_blend::id_name;
use engine_api::{ApiError, Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub fn timing(b: &Blend) -> Result<(f32, i64, i64, i64), ApiError> {
    let glob = b.blocks.iter().find(|k| &k.code == b"GLOB").map(|k| b.view(k, 0)).transpose()?;
    let cur = glob.as_ref().filter(|g| g.has("curscene")).and_then(|g| g.ptr("curscene").ok()).filter(|p| *p != 0);
    let scene: Option<View> = match cur.and_then(|p| b.view_as(p, "Scene").ok().flatten()) {
        Some(s) => Some(s),
        None => b.blocks.iter().find(|k| &k.code == b"SC\0\0").map(|k| b.view(k, 0)).transpose()?,
    };
    let Some(sc) = scene else { return Ok((24.0, 1, 1, 1)) };
    let r = sc.sub("r")?;
    let base = r.f32("frs_sec_base").unwrap_or(1.0);
    let fps = r.int("frs_sec")? as f32 / if base > 0.0 { base } else { 1.0 };
    Ok((if fps > 0.0 { fps } else { 24.0 }, r.int("sfra")?, r.int("efra")?, r.int("cfra")?))
}

fn tally<T: Ord>(xs: impl Iterator<Item = T>) -> BTreeMap<T, usize> {
    let mut t = BTreeMap::new();
    for x in xs {
        *t.entry(x).or_insert(0) += 1;
    }
    t
}

fn arm_json(a: &Arm, acts: &[Act], users: &[String]) -> Value {
    let (solved, fk) = (a.solved(), a.fk_ok());
    let deform: Vec<usize> = (0..a.bones.len()).filter(|i| a.bones[*i].deform()).collect();
    let cons = tally(a.chans.iter().flatten().flat_map(|c| c.cons.iter().filter(|x| x.on()).map(|x| con_name(x.ty))));
    let rot = tally(a.chans.iter().flatten().map(|c| match c.rotmode { 0 => "quaternion", -1 => "axis angle", _ => "Euler" }));
    let scale_modes = tally(a.bones.iter().filter(|x| x.inherit_scale != 0).map(|x| x.inherit_scale));
    json!({
        "object": a.ob_name, "data": a.data_name, "bones": a.bones.len(), "deform_bones": deform.len(),
        "roots": a.bones.iter().filter(|x| x.parent < 0).count(), "connected": a.bones.iter().filter(|x| x.connected()).count(),
        "pose_channels": a.chans.iter().flatten().count(),
        "with_constraints": a.chans.iter().flatten().filter(|c| c.cons.iter().any(|x| x.on())).count(), "constraints": cons,
        "drivers": a.drivers, "driven_bones": a.driven.iter().filter(|x| **x).count(), "nla_tracks": a.nla,
        "solved_bones": solved.iter().filter(|x| **x).count(),
        "fk_ok_bones": fk.iter().filter(|x| **x).count(), "fk_ok_deform_bones": deform.iter().filter(|i| fk[**i]).count(),
        "bbone": a.bones.iter().filter(|x| x.segments > 1).count(),
        "no_inherit_rotation": a.bones.iter().filter(|x| x.flag & blend_rig::BONE_HINGE != 0).count(),
        "no_local_location": a.bones.iter().filter(|x| x.flag & blend_rig::BONE_NO_LOCAL_LOCATION != 0).count(),
        "inherit_scale_modes": scale_modes.into_iter().map(|(k, n)| (match k { 1 => "fix shear", 2 => "average", 3 => "none", 4 => "none (legacy)", 5 => "aligned", _ => "other" }.to_string(), n)).collect::<BTreeMap<_, _>>(),
        "rotation_modes": rot,
        "world": a.world.is_some(),
        "action": a.action.and_then(|(addr, slot)| acts.iter().find(|x| x.addr == addr).map(|x| json!({"name": x.name, "slot": slot}))),
        "skins": users,
    })
}

fn act_json(a: &Act, arms: &[Arm]) -> Value {
    let mut by_prop: BTreeMap<String, usize> = BTreeMap::new();
    let mut bones: BTreeSet<String> = BTreeSet::new();
    let (mut interp, mut lo, mut hi) = ([0usize; 4], f32::MAX, f32::MIN);
    for c in &a.curves {
        let kind = match bone_path(&c.path) {
            Some((name, prop)) => {
                bones.insert(name);
                if is_xform(prop) { format!("bone.{prop}") } else { "another bone property".to_string() }
            }
            None if matches!(c.path.as_str(), "location" | "rotation_euler" | "rotation_quaternion" | "scale") => format!("object.{}", c.path),
            None => "other".to_string(),
        };
        *by_prop.entry(kind).or_insert(0) += 1;
        for k in &c.keys {
            interp[(k.ipo.clamp(0, 3)) as usize] += 1;
        }
        if let Some((s, e)) = c.range() {
            (lo, hi) = (lo.min(s), hi.max(e));
        }
    }
    let assigned: Vec<&str> = arms.iter().filter(|r| r.action.is_some_and(|x| x.0 == a.addr)).map(|r| r.ob_name.as_str()).collect();
    let guess = arms.iter().map(|r| (r.bones.iter().filter(|x| bones.contains(&x.name)).count(), r.ob_name.as_str())).filter(|x| x.0 > 0).max();
    json!({
        "name": a.name, "layered": a.layered, "layers": a.layers, "strips": a.strips, "slots": a.slots.iter().map(|s| json!({"handle": s.0, "name": s.1})).collect::<Vec<_>>(),
        "curves": a.curves.len(), "by_property": by_prop, "bones": bones.len(),
        "frames": if lo <= hi { json!([lo, hi]) } else { Value::Null },
        "keys": {"stepped": interp[0], "linear": interp[1], "Bezier": interp[2], "easing (treated as linear)": interp[3]},
        "sampled_curves": a.curves.iter().filter(|c| !c.samples.is_empty()).count(),
        "curves_with_modifiers": a.curves.iter().filter(|c| c.mods > 0).count(), "muted_curves": a.curves.iter().filter(|c| c.muted).count(),
        "assigned_to": assigned, "matches": guess.map(|g| json!({"armature": g.1, "bones": g.0})),
    })
}

pub fn report(b: &Blend) -> Result<Value, ApiError> {
    let arms = blend_rig::armatures(b)?;
    let acts = blend_anim::actions(b)?;
    let (fps, sfra, efra, cfra) = timing(b)?;
    let mut skins = Vec::new();
    let mut users: BTreeMap<u64, Vec<String>> = BTreeMap::new();
    for k in b.blocks.iter().filter(|k| &k.code == b"OB\0\0") {
        let ob = b.view(k, 0)?;
        let data = ob.ptr("data")?;
        if b.block_at(data).map(|d| &d.code[..2]) != Some(b"ME") {
            continue;
        }
        let Some(am) = blend_skin::arm_mod(&ob)? else { continue };
        let Some(me) = b.view_as(data, "Mesh")? else { continue };
        let name = id_name(&ob)?;
        users.entry(am.target).or_default().push(name.clone());
        let arm = arms.iter().find(|a| a.ob == am.target);
        let groups = blend_skin::groups(&ob, &me)?;
        let bone_of: Vec<Option<u16>> = groups.iter().map(|g| arm.and_then(|a| a.bones.iter().position(|x| x.deform() && &x.name == g)).map(|i| (i + 1) as u16)).collect();
        let dv = blend_skin::dverts(&me)?;
        let st = dv.as_ref().map(|d| {
            let (per, stray) = blend_skin::resolve(d, &bone_of);
            let mut st = blend_skin::Stats { stray_groups: stray, ..blend_skin::Stats::default() };
            per.into_iter().for_each(|hit| {
                blend_skin::cap(hit, &mut st);
            });
            st
        });
        skins.push(json!({
            "object": name, "armature": arm.map(|a| a.ob_name.clone()), "groups": groups.len(), "groups_on_deform_bones": bone_of.iter().flatten().count(),
            "verts": st.as_ref().map(|s| s.verts), "unbound_verts": st.as_ref().map(|s| s.unbound), "max_influences": st.as_ref().map(|s| s.max_influences),
            "over4_verts": st.as_ref().map(|s| s.over4), "lost_weight_max": st.as_ref().map(|s| s.lost_max), "stray_groups": st.as_ref().map(|s| s.stray_groups),
            "has_weights": dv.is_some(), "modifiers_before": am.before, "modifiers_after": am.after, "armature_modifiers": am.count,
            "by_groups": am.deformflag & 1 != 0, "by_envelopes": am.deformflag & 2 != 0, "preserve_volume": am.deformflag & 4 != 0, "mask_group": am.mask,
            "shape_keys": me.has("key") && me.ptr("key")? != 0,
        }));
    }
    let arms_json: Vec<Value> = arms.iter().map(|a| arm_json(a, &acts, users.get(&a.ob).map_or(&[][..], |v| v.as_slice()))).collect();
    Ok(json!({
        "version": b.version, "fps": fps, "frames": {"start": sfra, "end": efra, "saved_at": cfra},
        "armatures": arms_json, "skins": skins, "actions": acts.iter().map(|a| act_json(a, &arms)).collect::<Vec<_>>(),
    }))
}

pub fn curves(b: &Blend, a: &Value) -> Result<Value, ApiError> {
    let name = crate::args::s(a, "action", "");
    let frames = crate::args::floats(a, "frames");
    let acts = blend_anim::actions(b)?;
    let act = acts.iter().find(|x| x.name == name).ok_or_else(|| ApiError::not_found(format!("No action {name}")).with("actions", acts.iter().map(|x| x.name.clone()).collect::<Vec<_>>()))?;
    let list: Vec<Value> = act
        .curves
        .iter()
        .map(|c| json!({"path": c.path, "index": c.index, "slot": c.slot, "keys": c.keys.len(), "samples": c.samples.len(), "extend": c.extend, "modifiers": c.mods, "values": frames.iter().map(|f| c.eval(*f)).collect::<Vec<_>>()}))
        .collect();
    Ok(json!({"action": act.name, "layered": act.layered, "curves": list}))
}

pub fn poses(b: &Blend, a: &Value) -> Result<Value, ApiError> {
    let arms = blend_rig::armatures(b)?;
    let name = crate::args::s(a, "armature", "");
    let arm = arms.iter().find(|x| x.ob_name == name).ok_or_else(|| ApiError::not_found(format!("No armature object {name}")).with("armatures", arms.iter().map(|x| x.ob_name.clone()).collect::<Vec<_>>()))?;
    let acts = blend_anim::actions(b)?;
    let an = crate::args::s(a, "action", "");
    let act = if an.is_empty() {
        arm.action.and_then(|x| acts.iter().find(|c| c.addr == x.0))
    } else {
        Some(acts.iter().find(|c| c.name == an).ok_or_else(|| ApiError::not_found(format!("No action {an}")))?)
    };
    let slot = match (act, arm.action) {
        (Some(c), Some((addr, s))) if c.addr == addr && c.layered => Some(s),
        _ => None,
    };
    let base = crate::blend_pose::stored(arm);
    let bound = act.map(|c| crate::blend_pose::bind(arm, c, slot));
    let frames: Vec<Value> = crate::args::floats(a, "frames")
        .iter()
        .map(|f| {
            let vals = bound.as_ref().map_or_else(|| base.clone(), |bd| bd.vals(&base, *f));
            let p = crate::blend_pose::pose(arm, &vals);
            json!({"frame": f, "pose": p.iter().map(|m| m.iter().flatten().copied().collect::<Vec<f32>>()).collect::<Vec<_>>()})
        })
        .collect();
    Ok(json!({"armature": arm.ob_name, "action": act.map(|c| c.name.clone()), "bones": arm.bones.iter().map(|x| x.name.clone()).collect::<Vec<_>>(), "frames": frames}))
}
