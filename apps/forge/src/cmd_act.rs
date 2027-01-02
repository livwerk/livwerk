use crate::args;
use crate::clip::{Chan, Clip, Track};
use crate::mixer::Mixer;
use crate::q;
use crate::rig::Rig;
use crate::stage::{Stage, stage};
use engine_api::{ApiError, Registry, Value, json};
use engine_core_mesh::v::*;
use std::collections::BTreeSet;

fn named(st: &Stage, name: &str, ids: &[String]) -> Result<String, ApiError> {
    if st.clips.contains_key(name) {
        return Ok(name.to_string());
    }
    let own: Vec<&String> = st.clips.keys().filter(|k| k.strip_suffix(name).is_some_and(|h| h.ends_with('.') && ids.iter().any(|i| h.starts_with(i.as_str())))).collect();
    let any: Vec<&String> = st.clips.keys().filter(|k| k.strip_suffix(name).is_some_and(|h| h.ends_with('.'))).collect();
    match (own.as_slice(), any.as_slice()) {
        ([one], _) | ([], [one]) => Ok(one.to_string()),
        _ => {
            let have: Vec<&str> = st.clips.keys().filter(|k| !k.starts_with('_')).take(30).map(|s| s.as_str()).collect();
            let list = if have.is_empty() { "there are no clips yet".to_string() } else { format!("available: {}", have.join(", ")) };
            Err(ApiError::not_found(format!("No clip named {name}; {list}")).hint("Make one with livwerk.clip.make, clip.wave or clip.gait, or import a model that has animations"))
        }
    }
}

fn bones(rig: &Rig) -> Value {
    let rest = rig.rest_world();
    json!(rig.bones.iter().zip(&rest).map(|(b, w)| json!({"name": b.name, "role": crate::retarget::canon(&b.name), "in": if b.parent >= 0 { json!(rig.bones[b.parent as usize].name) } else { Value::Null }, "head": w.t, "tail": b.tail})).collect::<Vec<_>>())
}

fn held(st: &Stage, a: &Value) -> Result<Clip, ApiError> {
    let name = args::s(a, "rig", "");
    let rig = st.rig(name)?;
    let rest = rig.rest_world();
    let mut clip = Clip { rig: name.to_string(), ..Clip::default() };
    for (bone, v) in a["bones"].as_object().into_iter().flatten() {
        let b = rig.find(bone).ok_or_else(|| ApiError::not_found(format!("No bone named {bone}")))?;
        let own = &rig.bones[b];
        let up = if own.parent >= 0 { rest[own.parent as usize] } else { Xf::ID };
        let back = up.inverse().unwrap_or(Xf::ID);
        let way = norm_or(sub(own.tail, rest[b].t), Y);
        let mut put = |chan: Chan, vals: Vec<f32>| clip.tracks.push(Track { bone: bone.clone(), chan, times: vec![0.0], vals, step: false });
        if v["turn"].is_array() || v["spin"].is_number() || v["aim"].is_array() || v["about"].is_array() {
            let mut r = q::axis_angle(way, args::f(v, "spin", 0.0));
            if v["aim"].is_array() {
                r = q::mul(crate::ik::arc(way, args::v3(v, "aim", way)?), r);
            }
            if v["about"].is_array() {
                r = q::mul(q::axis_angle(args::v3(v, "about", Y)?, args::f(v, "deg", 0.0)), r);
            }
            for k in v["turn"].as_array().into_iter().flatten() {
                let to = args::v3(k, "to", Y)?;
                let axis = cross(way, to);
                if len(axis) < 1e-3 {
                    return Err(ApiError::bad_args(format!("{bone} already points {}, so it cannot swing that way", args::s(k, "word", "there"))).hint("Swing it sideways to its own direction, or use spin to turn it about itself"));
                }
                r = q::mul(q::axis_angle(axis, args::f(k, "deg", 0.0)), r);
            }
            let p = crate::ik::rot_of(up);
            put(Chan::R, q::normalize(q::mul(crate::ik::conj(p), q::mul(r, q::mul(p, own.r)))).to_vec());
        }
        if v["shift"].is_array() {
            put(Chan::T, add(own.t, back.dir(args::v3(v, "shift", [0.0; 3])?)).to_vec());
        }
        if !v["grow"].is_null() {
            let g = args::v3(v, "grow", [1.0; 3])?;
            put(Chan::S, vec![own.s[0] * g[0], own.s[1] * g[1], own.s[2] * g[2]]);
        }
    }
    Ok(clip)
}

pub fn register(reg: &mut Registry) {
    reg.command("clip.find", "Rig, bones, face shapes and clip of a character", |ctx, a| {
        let st = stage(ctx);
        let ids = args::strs(a, "ids");
        let rigs: BTreeSet<String> = ids.iter().filter_map(|i| st.objs.get(i)).filter_map(|o| o.rig.clone().or(o.follow.as_ref().map(|f| f.0.clone()))).collect();
        let rig = a["rig"].as_str().map(str::to_string).or_else(|| rigs.iter().next().cloned());
        let faces: BTreeSet<&str> = ids.iter().filter_map(|i| st.objs.get(i)).flat_map(|o| o.mesh.morphs.iter().map(|m| m.name.as_str())).collect();
        let mut out = json!({"rig": rig, "rigs": rigs, "faces": faces, "bones": match &rig { Some(r) => bones(st.rig(r)?), None => json!([]) }});
        if let Some(n) = a["name"].as_str() {
            let id = named(st, n, &ids)?;
            let c = st.clip(&id)?;
            let (b, f): (BTreeSet<&str>, BTreeSet<&str>) = (c.tracks.iter().map(|t| t.bone.as_str()).collect(), c.morph.iter().flat_map(|t| t.names.iter().map(String::as_str)).collect());
            out["clip"] = json!({"id": id, "rig": c.rig, "secs": c.duration, "bones": b, "faces": f});
        }
        Ok(out)
    }).open().inner().readonly();

    reg.command("clip.hold", "One pose as a clip", |ctx, a| {
        let st = stage(ctx);
        let clip = held(st, a)?;
        st.clips.insert(args::s(a, "id", "").to_string(), clip);
        Ok(Value::Null)
    }).open().inner();

    reg.command("clip.wear", "Put a loaded rig on a placed copy of its model", |ctx, a| {
        let st = stage(ctx);
        let (id, into) = (args::s(a, "id", ""), args::s(a, "into", "").to_string());
        let mut rig = st.rig(args::s(a, "rig", ""))?.clone();
        let x = args::place(a)?;
        for b in &mut rig.bones {
            b.tail = x.point(b.tail);
            if b.parent < 0 {
                (b.t, b.r, b.s) = q::decompose(x.mul(q::compose(b.t, b.r, b.s))).ok_or_else(|| ApiError::bad_args("A character with bones can only be scaled by one number and not mirrored"))?;
            }
        }
        st.rigs.insert(into.clone(), rig);
        st.obj_mut(id)?.rig = Some(into);
        Ok(Value::Null)
    }).open().inner();

    reg.command("clip.shift", "A clip of a loaded rig, moved to where the model was placed", |ctx, a| {
        let st = stage(ctx);
        let (into, x) = (args::s(a, "rig", "").to_string(), args::place(a)?);
        let rig = st.rig(&into)?;
        let mut clip = st.clip(args::s(a, "from", ""))?.clone();
        let (_, r, s) = q::decompose(x).ok_or_else(|| ApiError::bad_args("A character with bones can only be scaled by one number and not mirrored"))?;
        for t in clip.tracks.iter_mut().filter(|t| rig.find(&t.bone).is_some_and(|b| rig.bones[b].parent < 0)) {
            match t.chan {
                Chan::T => t.vals.chunks_exact_mut(3).for_each(|v| v.copy_from_slice(&x.point([v[0], v[1], v[2]]))),
                Chan::R => t.vals.chunks_exact_mut(4).for_each(|v| v.copy_from_slice(&q::mul(r, [v[0], v[1], v[2], v[3]]))),
                Chan::S => t.vals.chunks_exact_mut(3).for_each(|v| (0..3).for_each(|k| v[k] *= s[k])),
            }
        }
        clip.rig = into;
        st.clips.insert(args::s(a, "id", "").to_string(), clip);
        Ok(Value::Null)
    }).open().inner();

    reg.command("clip.seat", "How places on bending surfaces move at given moments, relative to rest", |ctx, a| {
        let st = ctx.get::<Stage>();
        let mix = Mixer::new(st, &a["plays"])?;
        let spots = a["spots"].as_array().into_iter().flatten().map(|s| {
            let id = args::s(s, "id", "").to_string();
            let near = crate::ride::patch(st, &id, args::v3(s, "at", [0.0; 3])?)?;
            let small = Stage { rigs: st.rigs.clone(), objs: [(id.clone(), near.obj.clone())].into_iter().collect(), ..Stage::default() };
            let rest: Vec<V3> = near.obj.mesh.pos.iter().map(|p| near.obj.xf.point(*p)).collect();
            let back = near.seat(&rest).inverse().unwrap_or(Xf::ID);
            Ok((id, near, small, back))
        }).collect::<Result<Vec<_>, ApiError>>()?;
        let times = args::floats(a, "times");
        let rows = crate::par::rows(times.len() as u32, &|k| {
            let t = times[k as usize];
            let (poses, faces) = (mix.poses(st, t)?, mix.face(st, t)?);
            Ok(spots.iter().map(|(id, near, small, back)| {
                let soft = st.motions.get(id).and_then(|m| m.shape(t)).map(|p| near.from.iter().map(|k| p[*k as usize]).collect());
                let pos = soft.or_else(|| crate::morph::posed_with(small, core::slice::from_ref(id), &poses, &faces).remove(id).map(|p| p.0));
                let x = pos.map_or(Xf::ID, |p: Vec<V3>| near.seat(&p).mul(*back));
                [x.x, x.y, x.z, x.t].concat()
            }).collect::<Vec<_>>())
        }).into_iter().collect::<Result<Vec<_>, ApiError>>()?;
        Ok(json!({"at": rows}))
    }).open().inner().readonly();

    reg.command("clip.bones", "Where bones are at given moments, relative to rest", |ctx, a| {
        let st = ctx.get::<Stage>();
        let mix = Mixer::new(st, &a["plays"])?;
        let name = args::s(a, "rig", "");
        let rig = st.rig(name)?;
        let who: Vec<usize> = args::strs(a, "bones").iter().filter_map(|b| rig.find(b)).collect();
        let times = args::floats(a, "times");
        let rows = crate::par::rows(times.len() as u32, &|k| {
            let m = rig.skin_mats(&mix.pose(st, name, times[k as usize])?);
            Ok(who.iter().map(|b| [m[*b].x, m[*b].y, m[*b].z, m[*b].t].concat()).collect::<Vec<_>>())
        }).into_iter().collect::<Result<Vec<_>, ApiError>>()?;
        Ok(json!({"at": rows}))
    }).open().inner().readonly();
}
