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

pub fn gears(d: &mut Doc, o: &mut Out, st: &Stage, warn: &mut Vec<String>) {
    if st.gear.is_null() {
        return;
    }
    let mut shapes: Vec<Value> = d.top[SHAPES]["shapes"].as_array().cloned().unwrap_or_default();
    for s in st.gear["solids"].as_array().into_iter().flatten() {
        let id = s["id"].as_str().unwrap_or_default();
        let (Some(&node), Some(ob)) = (d.of.get(id), st.objs.peek(id)) else { continue };
        if s["lo"].is_array() || s["points"].is_array() {
            let (on, geometry) = if s["points"].is_array() { hull(d, o, node, &s["points"]) } else { block(d, node, s, &mut shapes) };
            d.nodes[on]["extensions"][PHYS]["collider"] = json!({"geometry": geometry});
            continue;
        }
        if ob.inst.len() > 1 || st.phys.contains_key(id) {
            continue;
        }
        let (geometry, on) = d.geometry(ob, node, s["shape"].as_str().unwrap_or("hull"), &mut shapes);
        d.nodes[on]["extensions"][PHYS]["collider"] = json!({"geometry": geometry});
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
        } else {
            json!([{"angularAxes": [0], "min": lo.to_radians(), "max": hi.to_radians()}, {"angularAxes": [1, 2], "min": 0.0, "max": 0.0}, {"linearAxes": [0, 1, 2], "min": 0.0, "max": 0.0}])
        };
        joints.push(json!({"limits": limits}));
        d.nodes[main]["extensions"][PHYS]["motion"] = json!({});
        d.nodes[b]["extensions"][PHYS]["joint"] = json!({"connectedNode": a, "joint": joints.len() - 1, "enableCollision": false});
    }
    d.used.insert(PHYS);
    if d.top[PHYS].is_null() {
        d.top[PHYS] = json!({});
    }
    if !joints.is_empty() {
        d.top[PHYS]["physicsJoints"] = json!(joints);
    }
    if !shapes.is_empty() {
        d.top[SHAPES] = json!({"shapes": shapes});
        d.used.insert(SHAPES);
    }
}
