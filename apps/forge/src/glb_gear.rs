use crate::glb_scene::{Doc, PHYS, SHAPES, fx, put};
use crate::glb_out::Out;
use crate::stage::Stage;
use engine_api::{Value, json};
use engine_core_mesh::Xf;
use engine_core_mesh::v::*;

fn v3(v: &Value) -> V3 {
    [0, 1, 2].map(|k| v[k].as_f64().unwrap_or(0.0) as f32)
}

fn child(d: &mut Doc, of: usize, node: Value) -> usize {
    d.nodes.push(node);
    let on = d.nodes.len() - 1;
    match d.nodes[of]["children"].as_array_mut() {
        Some(c) => c.push(json!(on)),
        None => d.nodes[of]["children"] = json!([on]),
    }
    on
}

fn block(d: &mut Doc, of: usize, s: &Value, shapes: &mut Vec<Value>) -> (usize, Value) {
    let (lo, hi) = (v3(&s["lo"]), v3(&s["hi"]));
    let at = &s["at"];
    let mut node = json!({"name": "collider"});
    crate::glb_out::place(&mut node, Xf { x: v3(&at[0]), y: v3(&at[1]), z: v3(&at[2]), t: v3(&at[3]) }.mul(Xf::translate(mul(add(lo, hi), 0.5))));
    shapes.push(json!({"type": "box", "box": {"size": sub(hi, lo).map(|x| x.max(1e-4))}}));
    (child(d, of, node), json!({"shape": shapes.len() - 1}))
}

fn hull(d: &mut Doc, o: &mut Out, of: usize, points: &Value) -> (usize, Value) {
    let p: Vec<f32> = points.as_array().into_iter().flatten().flat_map(|p| fx(v3(p))).collect();
    let n = p.len() as u32 / 3;
    let idx: Vec<u32> = (1..n.max(3) - 1).flat_map(|i| [0, i, i + 1]).map(|i| i.min(n - 1)).collect();
    let (at, order) = (o.floats(&p, "VEC3", 3, true, Some(34962)), o.indices(&idx, n as usize));
    d.meshes.push(json!({"name": "hull", "primitives": [{"attributes": {"POSITION": at}, "indices": order, "mode": 4}]}));
    let mesh = d.meshes.len() - 1;
    (child(d, of, json!({"name": "collider"})), json!({"mesh": mesh, "convexHull": true}))
}

fn turned(v: &Value) -> V3 {
    let a = norm(v3(v));
    [a[0], -a[1], -a[2]]
}

type Places = std::collections::BTreeMap<String, usize>;

fn nodes(of: &Places, v: &Value) -> Value {
    let mut out: Vec<usize> = Vec::new();
    v.as_array().into_iter().flatten().filter_map(|x| of.get(x.as_str()?)).for_each(|i| if !out.contains(i) { out.push(*i) });
    json!(out)
}

fn pose(d: &Places, p: &Value) -> Value {
    let mut out = p.clone();
    out["nodes"] = nodes(d, &p["ids"]);
    for k in ["move", "pivot"] {
        out[k] = json!(fx(v3(&p[k])));
    }
    out["up"] = json!(turned(&p["up"]));
    out["lean"] = json!(p["lean"].as_array().into_iter().flatten().map(|l| json!([turned(&l[0]), l[1]])).collect::<Vec<_>>());
    if let Some(m) = out.as_object_mut() {
        m.remove("ids");
    }
    out
}

pub fn interact(d: &Places, gear: &Value) -> Value {
    let all = &gear["interact"];
    let wanted = all["joints"].as_array();
    let joints: Vec<Value> = gear["joints"].as_array().into_iter().flatten().filter(|j| wanted.is_some_and(|l| l.contains(&j["name"]))).map(|j| {
        let (slide, now) = (j["slide"].as_bool() == Some(true), j["now"].as_f64().unwrap_or(0.0));
        let ends = [0, 1].map(|k| ((j["range"][k].as_f64().unwrap_or(0.0) + now) * 1e6).round() / 1e6);
        let mut out = json!({"name": j["name"], "kind": if slide { "rail" } else { "hinge" }, "nodes": nodes(d, &j["ids"]), "at": fx(v3(&j["at"])), "axis": if slide { fx(norm(v3(&j["axis"]))) } else { turned(&j["axis"]) }, "range": ends, "value": now});
        for k in ["press", "lead", "endless"] {
            if !j[k].is_null() {
                out[k] = j[k].clone();
            }
        }
        out
    }).collect();
    let controls: Vec<Value> = all["controls"].as_array().into_iter().flatten().map(|c| json!({"name": c["name"], "nodes": nodes(d, &c["ids"]), "do": c["do"]})).collect();
    let states: Vec<Value> = all["states"].as_array().into_iter().flatten().map(|s| {
        let poses: serde_json::Map<String, Value> = s["poses"].as_object().into_iter().flatten().map(|(k, l)| (k.clone(), json!(l.as_array().into_iter().flatten().map(|p| pose(d, p)).collect::<Vec<_>>()))).collect();
        json!({"name": s["name"], "secs": s["secs"], "poses": poses})
    }).collect();
    json!({"version": all["version"], "joints": joints, "controls": controls, "states": states})
}

pub fn gears(d: &mut Doc, o: &mut Out, st: &Stage, warn: &mut Vec<String>) {
    if st.gear.is_null() {
        return;
    }
    if !st.gear["interact"].is_null() {
        d.top["interact"] = interact(d.of, &st.gear);
    }
    if ["solids", "joints"].iter().all(|k| st.gear[*k].as_array().is_none_or(Vec::is_empty)) {
        return;
    }
    let mut mats: Vec<Value> = d.top[PHYS]["physicsMaterials"].as_array().cloned().unwrap_or_default();
    let mut shapes: Vec<Value> = d.top[SHAPES]["shapes"].as_array().cloned().unwrap_or_default();
    for s in st.gear["solids"].as_array().into_iter().flatten() {
        let id = s["id"].as_str().unwrap_or_default();
        let (Some(&node), Some(ob)) = (d.of.get(id), st.objs.peek(id)) else { continue };
        let rub = s["phys"].is_object().then(|| {
            let (f, b) = (&s["phys"]["friction"], &s["phys"]["bounce"]);
            let m = json!({"staticFriction": f, "dynamicFriction": f, "restitution": b});
            mats.iter().position(|x| *x == m).unwrap_or_else(|| { mats.push(m); mats.len() - 1 })
        });
        let body = |geometry: Value| rub.map_or_else(|| json!({"geometry": geometry}), |m| json!({"geometry": geometry, "physicsMaterial": m}));
        if s["lo"].is_array() || s["points"].is_array() {
            let (on, geometry) = if s["points"].is_array() { hull(d, o, node, &s["points"]) } else { block(d, node, s, &mut shapes) };
            d.nodes[on]["extensions"][PHYS]["collider"] = body(geometry);
            continue;
        }
        if ob.inst.len() > 1 || st.phys.contains_key(id) {
            continue;
        }
        let (geometry, on) = d.geometry(ob, node, s["shape"].as_str().unwrap_or("hull"), &mut shapes);
        d.nodes[on]["extensions"][PHYS]["collider"] = body(geometry);
    }
    let mut joints = Vec::new();
    for j in st.gear["joints"].as_array().into_iter().flatten() {
        let ids: Vec<usize> = j["ids"].as_array().into_iter().flatten().filter_map(|x| d.of.get(x.as_str()?).copied()).collect();
        let (Some((&main, more)), Some(&base)) = (ids.split_first(), j["with"].as_str().and_then(|b| d.of.get(b))) else {
            let why = if j["with"].is_null() { "it is not attached to another piece. Place it first, e.g. .against(body.front)" } else { "its mesh was merged with other pieces" };
            warn.push(format!("{}: hinge or rail left out, {why}", j["of"].as_str().unwrap_or("?")));
            continue;
        };
        for k in more {
            if let Some(at) = d.roots.iter().position(|r| r == k) {
                d.roots.remove(at);
                match d.nodes[main]["children"].as_array_mut() {
                    Some(c) => c.push(json!(k)),
                    None => d.nodes[main]["children"] = json!([k]),
                }
            }
        }
        let axis = norm(v3(&j["axis"]));
        let side = perp(axis);
        let up = cross(axis, side);
        let frame = Xf { x: mul(fx(axis), -1.0), y: fx(side), z: fx(up), t: fx(v3(&j["at"])) };
        let mut pivot = json!({"name": "axis"});
        put(&mut pivot, frame);
        let (a, b) = (child(d, main, pivot.clone()), child(d, base, pivot));
        let (lo, hi) = (j["range"][0].as_f64().unwrap_or(0.0), j["range"][1].as_f64().unwrap_or(0.0));
        let slide = j["slide"].as_bool() == Some(true);
        let limits = if slide {
            json!([{"linearAxes": [0], "min": -hi, "max": -lo}, {"linearAxes": [1, 2], "min": 0.0, "max": 0.0}, {"angularAxes": [0, 1, 2], "min": 0.0, "max": 0.0}])
        } else if j["endless"] == true {
            json!([{"angularAxes": [1, 2], "min": 0.0, "max": 0.0}, {"linearAxes": [0, 1, 2], "min": 0.0, "max": 0.0}])
        } else {
            json!([{"angularAxes": [0], "min": lo.to_radians(), "max": hi.to_radians()}, {"angularAxes": [1, 2], "min": 0.0, "max": 0.0}, {"linearAxes": [0, 1, 2], "min": 0.0, "max": 0.0}])
        };
        joints.push(json!({"limits": limits}));
        d.nodes[main]["extensions"][PHYS]["motion"] = if j["mass"].is_number() { json!({"mass": j["mass"]}) } else { json!({}) };
        d.nodes[b]["extensions"][PHYS]["joint"] = json!({"connectedNode": a, "joint": joints.len() - 1, "enableCollision": false});
    }
    d.used.insert(PHYS);
    if d.top[PHYS].is_null() {
        d.top[PHYS] = json!({});
    }
    if !mats.is_empty() {
        d.top[PHYS]["physicsMaterials"] = json!(mats);
    }
    if !joints.is_empty() {
        d.top[PHYS]["physicsJoints"] = json!(joints);
    }
    if !shapes.is_empty() {
        d.top[SHAPES] = json!({"shapes": shapes});
        d.used.insert(SHAPES);
    }
}
