use crate::args;
use crate::clip::{Clip, MTrack};
use crate::glb_out::Out;
use crate::glb_scene::Doc;
use crate::q::{self, Q};
use crate::reel_cast::Cast;
use crate::reel_skin::Rows;
use crate::stage::Stage;
use engine_api::{ApiError, Value, json};
use engine_core_mesh::chan::Morph;
use engine_core_mesh::v::*;
use std::collections::{BTreeMap, BTreeSet};

const MOVES: usize = 24;
const ROOM: usize = 1_500_000;
const POINTER: &str = "KHR_animation_pointer";

fn keep_all(st: &Stage) -> Vec<String> {
    st.objs.keys().cloned().collect()
}

pub fn busy(st: &Stage) -> BTreeSet<String> {
    let a = &st.act;
    ["tracks", "plays", "paints", "draws"].iter().flat_map(|k| a[*k].as_array().into_iter().flatten()).flat_map(|x| args::strs(x, "ids")).chain(st.motions.keys().filter(|_| !a.is_null()).cloned()).collect()
}

fn span(st: &Stage) -> (f32, usize) {
    let (secs, fps) = (args::f(&st.act, "secs", 1.0).max(1e-3), args::f(&st.act, "fps", 30.0));
    (secs, ((secs * fps).round() as usize).clamp(1, 20_000))
}

pub fn dress(st: &Stage, warn: &mut Vec<String>) -> Result<Option<Stage>, ApiError> {
    if st.act.is_null() {
        return Ok(None);
    }
    let mut out = st.clone();
    for (k, x) in st.act["paints"].as_array().into_iter().flatten().enumerate() {
        let rows = Rows::read(x);
        let peak = rows.set.get("glow").map(|l| l.iter().flatten().fold(0f32, |a, b| a.max(*b)));
        for id in args::strs(x, "ids") {
            let Ok(ob) = out.obj_mut(&id) else { continue };
            let names: Vec<String> = ob.mesh.mats.iter().map(|n| format!("{n}~{k}")).collect();
            let was = std::mem::replace(&mut ob.mesh.mats, names.clone());
            for (old, new) in was.iter().zip(names) {
                let mut m = st.mat(old);
                if let Some(p) = peak {
                    let _ = m.set("surf.emit_rgb", &[p; 3]);
                }
                out.mats.insert(new.clone(), m);
                if let Some(t) = st.tiles.get(old) {
                    out.tiles.insert(new, *t);
                }
            }
        }
    }
    for h in st.act["held"].as_array().into_iter().flatten() {
        if let (Some(id), Some(rig), Some(bone)) = (h[0].as_str(), h[1].as_str(), h[2].as_str()) && let Ok(o) = out.obj_mut(id) {
            o.follow = Some((rig.into(), bone.into()));
        }
    }
    let cast = Cast::of(st, &st.act, keep_all(st), false)?;
    let (secs, _) = span(st);
    let soft: Vec<String> = cast.flowing().into_iter().filter(|i| st.objs.contains_key(i)).collect();
    let many: usize = soft.iter().map(|i| st.objs[i].mesh.nv()).sum();
    if many == 0 {
        return Ok(Some(out));
    }
    let n = (ROOM / many).clamp(0, MOVES);
    if n < 4 {
        warn.push(format!("{} change shape over time but have {many} vertices, too many for a GLB animation. They stay as first posed; the film shows them moving", soft.join(", ")));
        return Ok(Some(out));
    }
    for k in 1..=n {
        let now = cast.shapes(secs * k as f32 / n as f32)?;
        for id in &soft {
            let Some((pos, _)) = now.get(id) else { continue };
            let o = out.obj_mut(id)?;
            let back = o.xf.inverse().unwrap_or(Xf::ID);
            let dpos = o.mesh.pos.iter().zip(pos).map(|(a, b)| sub(back.point(*b), *a)).collect();
            o.mesh.morphs.push(Morph { name: format!("t{k}"), dpos, dnrm: Vec::new(), weight: 0.0 });
            let i = o.mesh.morphs.len() - 1;
            let d = crate::morph::normal_delta(&o.mesh, i);
            o.mesh.morphs[i].dnrm = d;
        }
    }
    out.act["flow"] = json!({"ids": soft, "n": n});
    Ok(Some(out))
}

pub fn lamps(st: &Stage) -> Vec<[f32; 13]> {
    st.act["lamps"].as_array().into_iter().flatten().map(|r| core::array::from_fn(|k| r[k].as_f64().unwrap_or(0.0) as f32)).collect()
}

#[derive(Default)]
struct Anim {
    samplers: Vec<Value>,
    channels: Vec<Value>,
}

fn thin(times: &[f32], vals: &[Vec<f32>], tol: f32) -> Vec<usize> {
    let mut keep = vec![0, times.len() - 1];
    let mut todo = vec![(0, times.len() - 1)];
    while let Some((a, b)) = todo.pop() {
        let mut far = (tol, 0);
        for i in a + 1..b {
            let k = (times[i] - times[a]) / (times[b] - times[a]).max(1e-9);
            let d = vals[i].iter().zip(vals[a].iter().zip(&vals[b])).map(|(v, (x, y))| (v - (x + (y - x) * k)).abs()).fold(0f32, f32::max);
            if d > far.0 { far = (d, i) }
        }
        if far.1 > 0 {
            keep.push(far.1);
            todo.extend([(a, far.1), (far.1, b)]);
        }
    }
    keep.sort_unstable();
    keep.dedup();
    keep
}

impl Anim {
    fn put(&mut self, o: &mut Out, times: &[f32], vals: &[Vec<f32>], rest: &[f32], tol: f32, target: Value) {
        if vals.iter().all(|v| v.iter().zip(rest).all(|(a, b)| (a - b).abs() <= tol * 0.5)) {
            return;
        }
        let keep = thin(times, vals, tol);
        let (t, v): (Vec<f32>, Vec<f32>) = (keep.iter().map(|k| times[*k]).collect(), keep.iter().flat_map(|k| vals[*k].clone()).collect());
        let n = rest.len();
        let (input, output) = (o.floats(&t, "SCALAR", 1, true, None), o.floats(&v, ["SCALAR", "VEC2", "VEC3", "VEC4"][n - 1], n, false, None));
        self.samplers.push(json!({"input": input, "output": output, "interpolation": "LINEAR"}));
        self.channels.push(json!({"sampler": self.samplers.len() - 1, "target": target}));
    }

    fn place(&mut self, o: &mut Out, times: &[f32], rows: &[(V3, Q, V3)], rest: (V3, Q, V3), node: usize) {
        let mut was = rest.1;
        let turns: Vec<Vec<f32>> = rows.iter().map(|r| {
            let s = if (0..4).map(|k| r.1[k] * was[k]).sum::<f32>() < 0.0 { -1.0 } else { 1.0 };
            was = r.1.map(|x| x * s);
            vec![was[0], -was[1], -was[2], was[3]]
        }).collect();
        let on = |path: &str| json!({"node": node, "path": path});
        self.put(o, times, &rows.iter().map(|r| vec![-r.0[0], r.0[1], r.0[2]]).collect::<Vec<_>>(), &[-rest.0[0], rest.0[1], rest.0[2]], 5e-5, on("translation"));
        self.put(o, times, &turns, &[rest.1[0], -rest.1[1], -rest.1[2], rest.1[3]], 2e-4, on("rotation"));
        self.put(o, times, &rows.iter().map(|r| r.2.to_vec()).collect::<Vec<_>>(), &rest.2, 2e-4, on("scale"));
    }

    fn point(&mut self, o: &mut Out, rows: &Rows, k: &str, scale: f32, rest: &[f32], to: String) -> Option<Vec<f32>> {
        let l = rows.set.get(k).filter(|l| !l.is_empty())?;
        let vals: Vec<Vec<f32>> = l.iter().map(|v| v.iter().map(|x| x / scale).chain(rest.iter().skip(v.len()).copied()).collect()).collect();
        let times: Vec<f32> = (0..vals.len()).map(|i| rows.from + i as f32 / rows.fps).collect();
        self.put(o, &times, &vals, &vec![f32::NAN; rest.len()], 1e-3, json!({"path": "pointer", "extensions": {POINTER: {"pointer": to}}}));
        Some(vals[0].clone())
    }
}

fn split(m: Xf, was: (V3, Q, V3)) -> (V3, Q, V3) {
    q::decompose(m).unwrap_or_else(|| {
        let s = [len(m.x), len(m.y), len(m.z)];
        if s.iter().any(|k| *k < 1e-9) { (was.0, was.1, [0.0; 3]) } else { (m.t, crate::ik::rot_of(m), s) }
    })
}

pub struct Rigged<'a> {
    pub base: &'a BTreeMap<&'a str, usize>,
    pub mats: &'a BTreeMap<String, usize>,
    pub materials: &'a mut Vec<Value>,
    pub first: usize,
}

pub fn write(st: &Stage, d: &mut Doc, o: &mut Out, r: &mut Rigged, ids: &[String]) -> Result<Option<Value>, ApiError> {
    if st.act.is_null() {
        return Ok(None);
    }
    let cast = Cast::of(st, &st.act, keep_all(st), false)?;
    let (secs, n) = span(st);
    let times: Vec<f32> = (0..=n).map(|k| secs * k as f32 / n as f32).collect();
    let all: Vec<Vec<Xf>> = crate::par::rows(times.len() as u32, &|k| cast.at(times[k as usize]));
    let who: BTreeMap<&String, usize> = cast.ids.iter().enumerate().map(|(i, n)| (n, i)).collect();
    let mut up: BTreeMap<usize, usize> = BTreeMap::new();
    for (i, n) in d.nodes.iter().enumerate() {
        n["children"].as_array().into_iter().flatten().filter_map(Value::as_u64).for_each(|c| drop(up.insert(c as usize, i)));
    }
    let own: BTreeMap<usize, usize> = ids.iter().filter(|i| st.objs[*i].rig.is_none() && st.objs[*i].follow.is_none()).filter_map(|i| Some((*d.of.get(i)?, *who.get(i)?))).collect();
    let home = |i: usize| { let ob = &st.objs[&cast.ids[i]]; if ob.inst.len() > 1 { Xf::ID } else { ob.places()[0] } };
    let mut a = Anim::default();
    for (&node, &i) in &own {
        let above = up.get(&node).and_then(|p| own.get(p)).copied();
        if all.iter().all(|x| x[i] == Xf::ID && above.is_none_or(|p| x[p] == Xf::ID)) {
            continue;
        }
        let Some(rest) = q::decompose(home(i)) else { continue };
        let mut was = rest;
        let rows: Vec<_> = all.iter().map(|x| { was = split(above.map_or(Xf::ID, |p| x[p].inverse().unwrap_or(Xf::ID)).mul(x[i]).mul(home(i)), was); was }).collect();
        a.place(o, &times, &rows, rest, node);
    }
    for (name, base) in r.base {
        let rig = st.rig(name)?;
        let lead = cast.ids.iter().position(|i| st.objs[i].rig.as_deref() == Some(*name));
        let poses = times.iter().map(|t| cast.pose(name, *t)).collect::<Result<Vec<_>, _>>()?;
        for (b, bone) in rig.bones.iter().enumerate() {
            let rest = (bone.t, bone.r, bone.s);
            let mut was = rest;
            let rows: Vec<_> = poses.iter().zip(&all).map(|(p, x)| {
                was = match lead.filter(|_| bone.parent < 0) { Some(i) if x[i] != Xf::ID => split(x[i].mul(q::compose(p[b].0, p[b].1, p[b].2)), was), _ => p[b] };
                was
            }).collect();
            a.place(o, &times, &rows, rest, base + b);
        }
    }
    let mut face: BTreeMap<String, MTrack> = BTreeMap::new();
    for t in &times {
        for (obj, l) in cast.faces(*t)? {
            let e = face.entry(obj.clone()).or_insert_with(|| MTrack { obj, names: l.iter().map(|x| x.0.clone()).collect(), times: Vec::new(), vals: Vec::new(), step: false });
            e.times.push(*t);
            e.vals.extend(e.names.iter().map(|n| l.iter().find(|x| x.0 == *n).map_or(0.0, |x| x.1)).collect::<Vec<_>>());
        }
    }
    let flow = &st.act["flow"];
    let k = flow["n"].as_u64().unwrap_or(0) as usize;
    for obj in args::strs(flow, "ids") {
        face.insert(obj.clone(), MTrack { obj, names: (1..=k).map(|i| format!("t{i}")).collect(), times: (0..=k).map(|i| secs * i as f32 / k as f32).collect(), vals: (0..=k).flat_map(|i| (1..=k).map(move |j| (i == j) as u32 as f32)).collect(), step: false });
    }
    let clip = Clip { morph: face.into_values().collect(), ..Clip::default() };
    crate::glb_chan::write_weight_channels(o, st, &clip, d.of, &mut a.samplers, &mut a.channels);
    let plain = a.channels.len();
    for (i, x) in st.act["paints"].as_array().into_iter().flatten().enumerate() {
        let rows = Rows::read(x);
        for (_, m) in r.mats.iter().filter(|(n, _)| n.ends_with(&format!("~{i}"))) {
            let j = &mut r.materials[*m];
            let peak = rows.set.get("glow").map_or(1.0, |l| l.iter().flatten().fold(1e-6f32, |a, b| a.max(*b)));
            let alpha = j["pbrMetallicRoughness"]["baseColorFactor"][3].as_f64().unwrap_or(1.0) as f32;
            for (key, scale, rest, at) in [("color", 1.0, vec![1.0, 1.0, 1.0, alpha], "pbrMetallicRoughness/baseColorFactor"), ("rough", 1.0, vec![1.0], "pbrMetallicRoughness/roughnessFactor"), ("metal", 1.0, vec![1.0], "pbrMetallicRoughness/metallicFactor"), ("glow", peak, vec![0.0; 3], "emissiveFactor")] {
                if let Some(v) = a.point(o, &rows, key, scale, &rest, format!("/materials/{m}/{at}")) {
                    let to = match at.split_once('/') { Some((p, k)) => &mut j[p][k], None => &mut j[at] };
                    *to = if v.len() == 1 { json!(v[0]) } else { json!(v) };
                }
            }
        }
    }
    let bulbs = lamps(st);
    for x in st.act["lights"].as_array().into_iter().flatten() {
        let Some(k) = x["slot"].as_u64().map(|k| k as usize) else { continue };
        let (rows, i) = (Rows::read(x), r.first + k);
        let full = bulbs[k][6] * core::f32::consts::PI;
        a.point(o, &rows, "power", 1.0 / full.max(1e-9), &[full], format!("/extensions/KHR_lights_punctual/lights/{i}/intensity"));
        a.point(o, &rows, "color", 1.0, &[1.0; 3], format!("/extensions/KHR_lights_punctual/lights/{i}/color"));
    }
    if a.channels.len() > plain {
        d.used.insert(POINTER);
    }
    Ok((!a.channels.is_empty()).then(|| json!({"name": "timeline", "samplers": a.samplers, "channels": a.channels})))
}
